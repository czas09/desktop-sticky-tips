<script setup lang="ts">
import { computed, ref, onMounted } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { ArrowLeft, ChevronDown, Copy, FolderOpen, MessagesSquare, ShieldCheck } from 'lucide-vue-next'
import { nameOf, size, stamp, type Report } from './types'

const props=defineProps<{ report:Report, path:string }>()
const groups=computed(()=>{
  const actions=props.report.actions ?? []
  return [
    {title:'缓存清理命令 · PowerShell',items:actions.filter(a=>a.command && !a.protected)},
    {title:'手动检查',items:actions.filter(a=>!a.command && !a.protected)},
    {title:'请勿直接删除',items:actions.filter(a=>a.protected)}
  ].filter(group=>group.items.length)
})
const reply=computed(()=>props.report.text.split(/\r?\n/).filter(line=>line.trim()).map(line=>line.replace(/^\s*[-*•]\s+/,'')))

const emit = defineEmits<{ back:[], notify:[message:string], locate:[path:string], copy:[text:string] }>()
const back = ref<HTMLButtonElement>()
onMounted(() => back.value?.focus())
async function open(thread:string) {
  try { await invoke('disk_thread',{thread}) }
  catch (e) { emit('notify',String(e)) }
}
</script>

<template>
  <div class="widget-toolbar report-top">
    <button ref="back" class="icon-btn" aria-label="返回磁盘占用" @click="emit('back')"><ArrowLeft :size="17"/></button>
    <h2>分析报告</h2>
    <button v-if="report.thread" class="link-btn" @click="open(report.thread)"><MessagesSquare :size="15"/>打开 Codex 会话</button>
  </div>
  <div class="widget-body report-page">
    <div class="paper report-summary">
      <b>{{ report.manual?'手动分析':'自动分析' }} · {{ stamp(report.at) }} · 整盘已用 {{ report.percent }}%</b>
      <div class="report-path"><bdi dir="ltr">{{ path }}</bdi></div>
      <div>{{ report.base ? '对比 '+stamp(report.base)+' 的扫描结果' : '暂无可比快照，仅列当前大小' }}</div>
    </div>
    <p v-if="report.error" class="form-error">{{ report.error }}</p>
    <p v-if="!groups.length" class="report-empty">{{ report.actions==null ? '原快照已过期，重新扫描并分析可生成清理清单。' : '当前快照中没有识别到可清理项目。可选择具体目录重新分析。' }}</p>
    <section class="cleanup" v-for="group in groups" :key="group.title">
      <h3 class="section-title">{{ group.title }}</h3>
      <ul>
        <li v-for="a in group.items" :key="a.path">
          <div class="item-head"><b>{{ a.title }}</b><strong>{{ size(a.size) }}</strong></div>
          <span v-if="a.before!==null && a.before!==a.size" class="delta">
            {{ a.size>a.before?'增加':'减少' }} {{ size(Math.abs(a.size-a.before)) }}
          </span>
          <code v-if="a.command" class="command" dir="ltr">{{ a.command }}</code>
          <code class="local-path" dir="ltr">{{ a.path }}</code>
          <p>{{ a.note }}</p>
          <div class="item-actions">
            <button v-if="a.command" class="link-btn" @click="emit('copy',a.command)"><Copy :size="13"/>复制命令</button>
            <button class="link-btn" @click="emit('locate',a.path)"><FolderOpen :size="14"/>定位</button>
            <button class="link-btn" @click="emit('copy',a.path)">复制路径</button>
          </div>
        </li>
      </ul>
    </section>
    <small><ShieldCheck :size="14"/>大小为扫描时占用。命令仅可复制，请核对后自行执行。</small>
    <details v-if="reply.length" class="entries">
      <summary><span>{{ report.legacy?'旧版 Codex 回复':'Codex 回复' }}</span><ChevronDown :size="15"/></summary>
      <ul class="model-reply"><li v-for="(line,i) in reply" :key="i">{{ line }}</li></ul>
    </details>
    <details class="entries rankings" :open="!groups.length">
      <summary><span>{{ report.base?'目录变化 · 增长优先':'大目录' }}</span><ChevronDown :size="15"/></summary>
      <details v-for="(row,i) in report.rows" :key="row.path" :open="i===0">
        <summary>
          <b>[{{ i+1 }}]</b><span>{{ nameOf(row.path) }}</span>
          <strong v-if="row.before!==null">{{ row.size>row.before?'+':'' }}{{ size(row.size-row.before) }}</strong>
          <strong v-else>{{ size(row.size) }}</strong>
          <ChevronDown :size="15"/>
        </summary>
        <div class="report-item">
          <div>{{ row.kind }} · {{ row.before===null?'无可比记录':size(row.before) }} → {{ size(row.size) }}</div>
          <code>{{ row.path }}</code>
          <div>
            <button class="link-btn" @click="emit('locate',row.path)"><FolderOpen :size="14"/>定位</button>
            <button class="link-btn" @click="emit('copy',row.path)">复制路径</button>
          </div>
        </div>
      </details>
      <p v-if="!report.rows.length">没有可比较的子目录。</p>
    </details>
    <button v-if="report.thread" class="link-btn" @click="emit('copy',report.thread)">复制会话 ID</button>
  </div>
</template>

<style>
.disk .report-top { flex-direction:row; align-items:center; gap:6px; margin-bottom:5px }
.disk .report-top h2 { margin:0 auto 0 0; font-size:16px }
.disk .report-top .link-btn,.disk .report-page .link-btn,.disk .report-page small { display:inline-flex; align-items:center; gap:5px }
.disk .report-page {
  user-select:text;
  .paper { font-size:12px }
  .report-path { font-size:15px; font-weight:600; margin:5px 0; overflow-wrap:anywhere }
  .cleanup,.entries,.report-summary { flex:none; min-width:0 }
  .cleanup ul,.model-reply { margin:0; padding:0 12px 0 27px; font-size:13px; background:var(--paper-card); border-radius:10px }
  .cleanup li,.model-reply li { padding:10px 0; line-height:1.55; overflow-wrap:anywhere }
  .cleanup li::marker { color:var(--accent-primary) }
  li+li { border-top:1px solid var(--border-subtle) }
  .cleanup .section-title { margin:2px 0 6px }
  .item-head { display:flex; justify-content:space-between; gap:6px }
  .item-head strong { white-space:nowrap }
  .command,.local-path { display:block; margin-top:5px; font-size:12px; white-space:pre-wrap; unicode-bidi:isolate }
  .command { background:var(--well); color:var(--ink); padding:7px 8px; border-radius:6px }
  .delta { font-size:12px; color:var(--sub) }
  .item-actions { display:flex; gap:14px; flex-wrap:wrap }
  .item-actions .link-btn { min-height:28px; font-size:12px }
  .report-item { padding:10px 12px; background:var(--paper-card); border-radius:10px }
  p { white-space:pre-wrap; overflow-wrap:anywhere; margin:6px 0; font-size:13px; line-height:1.7 }
  summary { cursor:pointer; padding:11px; display:flex; align-items:center; gap:6px; font-size:13px }
  summary:hover { background:var(--surface-pill) }
  summary span { flex:1; overflow-wrap:anywhere }
  summary strong { white-space:nowrap }
  details+details { border-top:1px solid var(--border-subtle) }
  details[open]>summary svg { transform:rotate(180deg) }
  .report-item { display:grid; gap:5px; padding-top:0; font-size:12px }
  .report-item .link-btn { margin-right:15px }
  small { color:var(--sub) }
}
</style>
