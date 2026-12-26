<script setup lang="ts">
import { inject, computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { invoke as nativeInvoke, isTauri } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { open } from '@tauri-apps/plugin-dialog'
import { ArrowLeft, ChevronDown, ChevronRight, CircleHelp, Copy, File, Folder, FolderOpen, HardDrive, RefreshCw, ScanSearch, SlidersHorizontal, Sparkles, Square, X } from 'lucide-vue-next'
import MonitorSettings from './MonitorSettings.vue'
import Report from './Report.vue'
import { nameOf, size, stamp, type Schedule, type Volume, type Activity, type Detail, type DiskPreview } from './types'
import { arcPath, palette, MAX_SLICES, freeColor, otherColor } from './chart'
import './disk.css'

const preview=inject<DiskPreview | null>('diskPreview',null)
const invoke=preview?.invoke ?? nativeInvoke
const props=defineProps<{ visible:boolean }>()
const emit=defineEmits<{ notify:[message:string], copy:[value:string], locate:[path:string] }>()
const volumes=ref<Volume[]>([])
const data=shallowRef<Detail>()
const drive=computed(()=>data.value?.drive)
const rule=computed(()=>data.value?.rule)
const scan=computed(()=>data.value?.scan)
const usage=computed(()=>drive.value ? Math.floor(1000*drive.value.used/drive.value.total)/10 : 0)
const free=computed(()=>drive.value ? drive.value.total-drive.value.used : 0)
const activity=ref<Activity|null>(null)
const saving=ref(false)
const pending=ref(false)
const blocked=computed(()=>!!activity.value || pending.value || saving.value)
const background=ref(false)
const manual=ref(false)
const editing=ref(false)
const reporting=ref(false)
const error=ref('')
const note=ref('')
const picker=ref<HTMLDialogElement>()
const info=ref<HTMLDialogElement>()
const body=ref<HTMLDivElement>()
const reportButton=ref<HTMLButtonElement>()
const scopeButton=ref<HTMLButtonElement>()
const files=ref(false)
const minimum=ref(1)
const includeFree=ref(true)
const hovered=ref('')
const trail=ref<{path:string,offset:number,index:number}[]>([])
const path=computed(()=>trail.value.at(-1)?.path ?? data.value?.path ?? '')
const prefix=computed(()=>path.value.endsWith('\\') ? path.value : path.value+'\\')
const dirs=computed(()=>scan.value?.dirs.filter(([,p])=>p.startsWith(prefix.value) && !p.slice(prefix.value.length).includes('\\')) ?? [])
const rows=computed(()=>files.value ? scan.value?.files.filter(([n,p])=>p.startsWith(prefix.value) && n>=minimum.value*1e9) ?? [] : dirs.value)
const total=computed(()=>!trail.value.length ? scan.value?.size ?? 0 : scan.value?.dirs.find(([,p])=>p===path.value)?.[0] ?? 0)
const fullDrive=computed(()=>path.value===drive.value?.root)
const chartTotal=computed(()=>total.value+(fullDrive.value && includeFree.value ? free.value : 0))
const slices=computed(()=>{
  const visible=dirs.value.slice(0,MAX_SLICES)
  const parts=visible.map(([bytes,p],i)=>({bytes, label:nameOf(p), color:palette[i], path:p}))
  const other=total.value-visible.reduce((n,[v])=>n+v,0)
  if(other>0)parts.push({bytes:other,label:'文件和其他目录',color:otherColor,path:''})
  if(fullDrive.value && includeFree.value && free.value)parts.push({bytes:free.value,label:'可用空间',color:freeColor,path:''})
  let angle=0
  return parts.map(part=>{
    const from=angle
    angle+=Math.PI*2*part.bytes/(chartTotal.value||1)
    return {...part,d:arcPath(from,angle)}
  })
})
const selectedSlice=computed(()=>slices.value.find(s=>hovered.value && (s.path||s.label)===hovered.value))
function clearView(){
  files.value=false
  trail.value=[]
  hovered.value=''
  minimum.value=1
  body.value?.scrollTo(0,0)
}
function descend(p:string,index:number){
  if(!p)return
  if(files.value){emit('locate',p);return}
  trail.value.push({path:p,index,offset:body.value?.scrollTop??0})
  hovered.value=''
  nextTick(()=>{body.value?.scrollTo(0,0);document.getElementById('disk-up')?.focus()})
}
function back(){
  if(reporting.value){
    reporting.value=false
    nextTick(()=>reportButton.value?.focus())
    return
  }
  const last=trail.value.pop()
  if(!last)return
  files.value=false
  hovered.value=''
  nextTick(()=>{
    body.value?.scrollTo(0,last.offset)
    document.getElementById('disk-row-'+last.index)?.focus({preventScroll:true})
  })
}
function escape(e:KeyboardEvent){
  if(e.key==='Escape' && props.visible && !e.isComposing && !(e.target instanceof HTMLSelectElement)
    && !e.defaultPrevented && !document.querySelector('dialog[open],.overlay,.current-panel[aria-expanded=true]'))back()
}
let version=0
async function refresh(target=data.value?.path,reset=false){
  const token=++version
  pending.value=true
  error.value=''
  try{
    if(!target){
      volumes.value=await invoke<Volume[]>('disk_volumes')
      target=volumes.value[0]?.root
      if(!target)throw Error('没有可访问的固定磁盘。')
    }
    const next=await invoke<Detail>('disk_detail',{path:target})
    if(token!==version)return
    if(reset || data.value?.path!==next.path || data.value?.scan?.at!==next.scan?.at){
      clearView()
      reporting.value=false
    }
    data.value=next
    activity.value=next.activity
  }catch(e){ if(token===version)error.value=String(e) }
  finally{ if(token===version)pending.value=false }
}
async function choose(p:string){
  picker.value?.close()
  note.value=''
  await refresh(p,true)
  scopeButton.value?.focus()
}
async function chooseFolder(){
  picker.value?.close()
  if(preview)return emit('notify','请在安装版选择本地目录')
  try{
    const folder=await open({directory:true,multiple:false,title:'选择本地扫描目录'})
    if(folder)await choose(folder)
  }catch(e){error.value=String(e)}
}
async function selectVolume(){
  try{volumes.value=await invoke<Volume[]>('disk_volumes');picker.value?.showModal()}
  catch(e){error.value=String(e)}
}
async function persist(rule:Schedule){
  await invoke('disk_settings',{path:drive.value!.root,rule})
  await refresh()
  emit('notify','监控设置已保存')
}
async function start(analyze:boolean,target=data.value?.path){
  if(blocked.value || !target)return
  saving.value=true
  error.value=note.value=''
  background.value=false
  manual.value=true
  try{
    await invoke('disk_start',{path:target,analyze})
    await refresh(target,true)
    if(!props.visible && !background.value && manual.value && activity.value?.phase==='scan')await stop()
  }catch(e){error.value=String(e);manual.value=false}
  finally{saving.value=false}
}
async function stop(){
  try { await invoke('disk_stop') } catch(e){error.value=String(e)}
}
const unlisten:UnlistenFn[]=[]
let disposed=false
onMounted(async()=>{
  window.addEventListener('keydown',escape)
  if(preview){
    preview.onActivity=value=>{activity.value=value}
    await refresh()
    return
  }
  if(!isTauri()){error.value='请使用安装版扫描磁盘，或打开离线交互预览。';return}
  try{
    const listeners=await Promise.all([
      listen<Activity>('disk-progress',({payload})=>{activity.value=payload}),
      listen<{path:string,message:string,ok:boolean}>('disk-done',({payload})=>{
        activity.value=null
        background.value=manual.value=false
        if(payload.path===data.value?.path){
          note.value=payload.message
          if(props.visible)emit('notify',payload.message)
        }
        if(props.visible)void refresh()
      }),
      listen<string>('disk-checked',({payload})=>{if(props.visible && payload===drive.value?.root)void refresh()}),
      listen<string>('disk-error',({payload})=>{error.value=payload})
    ])
    if(disposed){listeners.forEach(fn=>fn());return}
    unlisten.push(...listeners)
    await refresh()
  } catch(e){error.value=String(e)}
})
function leave(){
  if(manual.value && !background.value && activity.value?.phase==='scan' && !activity.value.scheduled)void stop()
}
watch(()=>props.visible,v=>{
  if(!v)leave()
  else if(isTauri() && !saving.value)void refresh()
})
onBeforeUnmount(()=>{
  if(preview)preview.onActivity=undefined
  disposed=true
  version++
  leave()
  unlisten.forEach(fn=>fn())
  window.removeEventListener('keydown',escape)
})
</script>

<template>
  <section class="pane disk live-disk" role="tabpanel" aria-labelledby="tab-disk">
    <Report v-if="reporting && data?.report" :report="data.report" :path="data.report_path || data.path" @back="back"
      @notify="emit('notify',$event)" @locate="emit('locate',$event)" @copy="emit('copy',$event)"/>
    <template v-if="drive && rule && data">
      <div v-show="!reporting" class="widget-toolbar">
        <div class="paper progress capacity">
          <div>
            <button ref="scopeButton" class="drive" aria-label="选择扫描范围" aria-haspopup="dialog" :disabled="blocked" @click="selectVolume">
              <HardDrive :size="16"/>{{ drive.root[0] }} 盘<ChevronDown :size="15"/>
            </button>
            <div class="free"><strong>{{ size(free) }}</strong>可用</div>
            <span>已用 {{ size(drive.used) }}，共 {{ size(drive.total) }}<span class="small-usage"> · {{ usage }}%</span></span>
          </div>
          <div class="ring" :style="{ '--task-ratio':usage/100 }"><b>{{ usage }}%<small>已用</small></b></div>
        </div>
        <div class="monitor-strip" :class="{alarm:data.alert}">
          <button class="monitor-open" aria-label="监控设置" aria-haspopup="dialog" @click="editing=true">
            <SlidersHorizontal :size="16"/>
            <span>
              <b>{{ data.alert?'磁盘占用报警':'监控设置' }}<ChevronRight :size="13"/><em v-if="rule.enabled">{{ rule.auto?'Codex 自动分析':'仅报警' }}</em></b>
              <small v-if="rule.enabled">每天 {{ rule.morning }}、{{ rule.afternoon }} · {{ rule.threshold }}% 报警</small>
              <small v-else>定时监控已关闭</small>
            </span>
          </button>
          <button v-if="data.report" ref="reportButton" class="demo-trigger" @click="reporting=true">{{ data.report_path && data.report_path!==data.path ? '上次报告' : '查看报告' }}</button>
          <button class="icon-btn" aria-label="统计说明" @click="info?.showModal()"><CircleHelp :size="16"/></button>
        </div>
        <div v-if="!activity" class="scan-line">
          <span class="last">
            <span v-if="!fullDrive" class="scope-name" :title="path">{{ nameOf(path) }}</span>
            <span v-else>{{ scan?'上次扫描':'尚未扫描' }}</span>
            <small v-if="scan">{{ stamp(scan.at) }}</small>
          </span>
          <button class="secondary-btn" :disabled="blocked" @click="start(false,path)">
            <RefreshCw v-if="scan" :size="14"/><ScanSearch v-else :size="14"/>{{ trail.length?'扫描此目录':scan?'重新扫描':'开始扫描' }}
          </button>
          <button class="btn-primary" :disabled="blocked" title="立即扫描当前范围，向 Codex 发送标准路径模板、命令和用量，会使用模型额度" @click="start(true,path)">
            <Sparkles :size="15"/>扫描并分析
          </button>
        </div>
        <div v-else class="scan-line">
          <span role="status" class="last">{{ activity.phase==='scan'?'正在扫描':'Codex 正在分析' }} · {{ activity.count.toLocaleString() }} 个文件</span>
          <button class="secondary-btn" @click="stop"><Square :size="14"/>停止{{ activity.phase==='scan'?'扫描':'分析' }}</button>
        </div>
        <template v-if="!activity && scan">
          <div class="views">
            <button :aria-pressed="!files" @click="files=false"><Folder :size="15"/>目录占用</button>
            <button :aria-pressed="files" @click="files=true"><File :size="15"/>大文件</button>
          </div>
          <div class="crumb">
            <button v-if="trail.length" id="disk-up" class="icon-btn" aria-label="返回上一级" @click="back"><ArrowLeft :size="16"/></button>
            <button class="path" :title="path" @click="emit('locate',path)">
              <span class="truncate"><bdi dir="ltr">{{ path }}</bdi></span><FolderOpen :size="15"/>
            </button>
            <button class="icon-btn" aria-label="复制路径" @click="emit('copy',path)"><Copy :size="14"/></button>
            <label v-if="files" class="threshold"><select v-model.number="minimum" aria-label="最小文件大小">
              <option v-for="n in [1,5,10]" :key="n" :value="n">≥ {{ n }} GB</option>
            </select></label>
            <span v-else>已统计 {{ size(total) }}</span>
          </div>
        </template>
      </div>
      <div v-show="!reporting" class="widget-body" ref="body">
        <div v-if="error" role="alert" class="form-error">{{ error }} <button class="link-btn" @click="refresh()">重试</button></div>
        <div v-if="activity" class="scan-state">
          <div class="pulse" role="progressbar" aria-label="任务进行中"></div>
          <h2>{{ activity.phase==='scan'?'统计目录大小':'已完成扫描，正在生成报告' }}</h2>
          <code>{{ activity.path }}</code>
          <label v-if="activity.phase==='scan' && manual && !activity.scheduled"><input type="checkbox" v-model="background">仅本次允许后台完成</label>
          <p>{{ activity.phase==='scan' && manual && !activity.scheduled && !background?'离开页面将停止本次扫描。':'切换页签或收起小贴士后继续。' }}</p>
        </div>
        <template v-else>
          <div v-if="note" class="disk-note" role="status">{{ note }}</div>
          <div v-if="!scan" class="scan-state">
            <ScanSearch :size="30"/>
            <h2>哪些目录最占空间？</h2>
            <code>{{ data.path }}</code>
            <p>扫描只读取文件大小等信息。首次扫描建立基线，后续可对比近 7 天的变化。</p>
            <p v-if="preview">当前为离线演示，所有数据均为模拟，不会调用 Codex。</p>
            <p v-else>「扫描并分析」会向 Codex 发送标准路径模板、命令和用量，使用模型额度。不会自动删除文件。</p>
          </div>
          <template v-else>
            <div v-if="!files && slices.length" class="chart-card">
              <div class="chart-head">
                <span class="chart-hint">{{ selectedSlice ? selectedSlice.label+' · '+size(selectedSlice.bytes) : '点扇区或目录查看下一级' }}</span>
                <label v-if="fullDrive" class="free-toggle"><input type="checkbox" v-model="includeFree">含可用</label>
              </div>
              <div class="donut-wrap" @mouseleave="hovered=''">
                <svg class="donut-svg" viewBox="-100 -100 200 200" role="img" aria-label="空间占用">
                  <path v-for="(s,i) in slices" :key="i" :d="s.d" :fill="s.color" class="donut-slice"
                    :class="{'is-static':!s.path,'is-active':hovered===(s.path||s.label),'is-dimmed':hovered && hovered!==(s.path||s.label)}"
                    @mouseenter="hovered=s.path||s.label" @click="descend(s.path,i)"/>
                </svg>
                <button class="donut-center" :disabled="!trail.length" @click="back">
                  <strong>{{ size(selectedSlice?.bytes ?? chartTotal) }}</strong>
                  <span>{{ selectedSlice?.label || (trail.length?'返回上一级':fullDrive && includeFree?'已统计+可用':'已统计') }}</span>
                </button>
              </div>
            </div>
            <div class="entries" @mouseleave="hovered=''">
              <button class="disk-row" v-for="([n,p],i) in rows.slice(0,100)" :id="'disk-row-'+i" :key="p" :title="p"
                :class="{'is-active':hovered===p}" :style="{'--slice-color':palette[i]??otherColor}"
                @mouseenter="hovered=p" @focus="hovered=p" @blur="hovered=''" @click="descend(p,i)">
                <span class="swatch" :style="{background:files?'var(--fill)':'var(--slice-color)'}"></span>
                <span class="name">{{ nameOf(p) }}</span><b>{{ size(n) }}</b>
                <component :is="files?FolderOpen:ChevronRight" :size="15"/>
                <span v-if="files" class="parent truncate"><bdi dir="ltr">{{ p }}</bdi></span>
                <template v-else>
                  <span class="bar"><i :style="{width:n/(chartTotal||1)*100+'%'}"></i></span>
                  <small>{{ (n/(chartTotal||1)*100).toFixed(1) }}%</small>
                </template>
              </button>
            </div>
            <span v-if="!rows.length" class="empty-state">{{ files?'已保留的大文件中没有匹配项。':'当前快照没有下级目录明细。' }}</span>
            <button class="skipped" @click="info?.showModal()">已扫描 {{ scan.count.toLocaleString() }} 个文件 · 跳过 {{ scan.skipped }} 项<ChevronRight :size="13"/></button>
          </template>
        </template>
      </div>
      <dialog ref="picker" class="panel-menu" aria-label="选择扫描范围">
        <header class="drawer-header"><h2>选择扫描范围</h2><button class="icon-btn" aria-label="关闭" @click="picker?.close()"><X :size="16"/></button></header>
        <button v-for="v in volumes" :key="v.root" class="panel-option" :aria-pressed="data.path===v.root" @click="choose(v.root)">
          <HardDrive :size="16"/><span>{{ v.root[0] }} 盘</span><small>可用 {{ size(v.total-v.used) }}</small>
        </button>
        <button class="panel-option" @click="chooseFolder"><FolderOpen :size="16"/>选择本地文件夹</button>
        <p>手动扫描使用所选范围，定时监控始终检查整盘。</p>
      </dialog>
      <dialog ref="info" class="panel-menu" aria-label="统计说明">
        <header class="drawer-header"><h2>统计说明</h2><button class="icon-btn" aria-label="关闭" @click="info?.close()"><X :size="16"/></button></header>
        <p>容量按系统可用空间计算。目录按文件逻辑大小估算，压缩、稀疏文件、硬链接和无权访问的项目会影响结果。跳过重解析点和云端占位文件。</p>
        <p>每次扫描保留最大的 4096 个目录和最多 100 个 ≥ 1 GB 的文件，列表最多显示 100 项。目录明细不足时可单独扫描。</p>
        <p>「扫描并分析」会创建只读 Codex 会话，发送标准缓存路径模板、对应清理命令和用量变化。完整路径和自定义名称保留在本机。首次或无可比快照时仅分析当前大小。</p>
        <p v-if="data.checked">最近定时检查 {{ stamp(data.checked) }}</p>
      </dialog>
      <MonitorSettings v-if="editing" live :drive="drive.root[0]" :rule="rule" :persist="persist" @close="editing=false"/>
    </template>
    <div v-else class="widget-body">
      <p v-if="error" class="form-error" role="alert">{{ error }} <button v-if="isTauri()" class="link-btn" @click="refresh()">重试</button></p>
      <p v-else>正在查询本机容量…</p>
    </div>
  </section>
</template>
