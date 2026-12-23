<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { ArrowLeft, Check, ChevronDown, ChevronRight, Clock3, Copy, File, FileArchive, Files, FileVideo,
  Folder, FolderOpen, HardDrive, Info, ListFilter, RefreshCw, ScanSearch, ShieldCheck, Square, X } from 'lucide-vue-next'
import { largeFiles, scopes, type Entry } from './samples'
import './disk.css'

const props = defineProps<{ visible:boolean }>()
const emit = defineEmits<{ copy:[value:string], background:[active:boolean] }>()
const selected = ref(0)
const scope = computed(() => scopes[selected.value])
const drive = computed(() => scope.value.drive)
const usage = computed(() => Math.round(drive.value.used / drive.value.total * 100))
const completed = ref(['昨天 20:24', '', ''])
const last = computed(() => completed.value[selected.value])
const stopped = ref('')
const scanning = ref(false)
const background = ref(false)
const tick = ref(0)
const scanButton = ref<HTMLButtonElement>()
const body = ref<HTMLElement>()
const trail = ref<{ entry:Entry, offset:number, index:number }[]>([])
const current = computed(() => trail.value.at(-1)?.entry ?? scope.value.root)
const path = computed(() => scope.value.path + trail.value.map(t => t.entry.name + '\\').join(''))
const files = ref(false)
const minimum = ref(1)
const rows = computed(() => files.value
  ? largeFiles(current.value, path.value).filter(e => e.size >= minimum.value)
  : current.value.children ?? [])
const currentSize = computed(() => current.value.size.toFixed(1) + ' GB')
const modal = ref<HTMLDialogElement>()
const overlay = ref<'scope'|'info'|'locate'>('scope')
const location = ref('')

function show(view: typeof overlay.value, target = '') {
  overlay.value = view
  location.value = target
  nextTick(() => modal.value?.showModal())
}
function resetView() {
  trail.value = []
  files.value = false
  minimum.value = 1
  body.value?.scrollTo(0, 0)
}
function choose(i:number) {
  modal.value?.close()
  if (selected.value === i) return
  selected.value = i
  stopped.value = ''
  resetView()
  nextTick(() => scanButton.value?.focus())
}
function open(entry:Entry, index:number) {
  if (entry.kind === 'file') {
    show('locate', files.value ? entry.name : path.value + entry.name)
  } else if (entry.kind === 'folder') {
    trail.value.push({ entry, index, offset:body.value?.scrollTop ?? 0 })
    nextTick(() => { body.value?.scrollTo(0, 0); document.getElementById('up')?.focus() })
  }
}
function back() {
  const parent = trail.value.pop()
  if (!parent) return
  files.value = false
  nextTick(() => {
    body.value?.scrollTo(0, parent.offset)
    document.getElementById('entry-' + parent.index)?.focus({ preventScroll:true })
  })
}
function onEscape(e:KeyboardEvent) {
  if (e.key !== 'Escape' || !props.visible || document.querySelector('dialog[open]') ||
    e.isComposing || e.target instanceof HTMLSelectElement || scanning.value) return
  back()
}
function fileIcon(name:string) {
  if (/\.(mov|mp4)$/i.test(name)) return FileVideo
  if (/\.(zip|7z)$/i.test(name)) return FileArchive
  return File
}
function percent(size:number) {
  return size / current.value.size * 100
}

// 演示时钟只在手动开始后存在。已用比例来自容量卡，与扫描进度无关。
let timer = 0
const steps = 48
const scanned = computed(() => Math.floor(scope.value.count * tick.value / steps).toLocaleString('zh-CN'))
const cursor = computed(() => {
  const dirs = scope.value.root.children!.filter(e => e.kind === 'folder')
  return scope.value.path + (dirs[Math.floor(dirs.length * tick.value / steps)]?.name ?? '')
})
function start() {
  if (scanning.value) return
  stopped.value = ''
  tick.value = 0
  scanning.value = true
  scanButton.value?.focus()
  body.value?.scrollTo(0, 0)
  timer = window.setInterval(() => {
    if (++tick.value >= steps) finish()
  }, 250)
}
function finish(reason = '') {
  clearInterval(timer)
  scanning.value = false
  background.value = false
  stopped.value = reason
  if (!reason) {
    completed.value[selected.value] = '今天 ' + new Date().toTimeString().slice(0,5)
    resetView()
  }
}
function leave() {
  if (scanning.value && !background.value) finish('离开页面，扫描已停止')
}
function visibility() { if (document.hidden) leave() }
watch(() => props.visible, visible => { if (!visible) leave() })
watch(background, enabled => emit('background', enabled))
watch([files, minimum], () => body.value?.scrollTo(0,0))
onMounted(() => {
  document.addEventListener('visibilitychange', visibility)
  window.addEventListener('keydown', onEscape)
})
onBeforeUnmount(() => {
  clearInterval(timer)
  document.removeEventListener('visibilitychange', visibility)
  window.removeEventListener('keydown', onEscape)
})
</script>

<template>
  <section class="pane disk" role="tabpanel" aria-labelledby="tab-disk">
    <div class="widget-toolbar">
      <div class="paper progress capacity">
        <div>
          <button class="drive" aria-label="选择扫描范围" aria-haspopup="dialog" :disabled="scanning" @click="show('scope')">
            <HardDrive :size="16"/>{{ drive.label }}<ChevronDown :size="15"/>
          </button>
          <div class="free"><strong>{{ (drive.total-drive.used).toFixed(1) }}</strong> GB 可用</div>
          <span>已用 {{ drive.used }} GB，共 {{ drive.total }} GB</span>
        </div>
        <div class="ring" :style="{ '--task-ratio': usage/100 }"><b>{{ usage }}%<small>已用</small></b></div>
      </div>
      <div class="scan-line">
        <div class="last" role="status">
          <span v-if="scanning">正在扫描 {{ scope.path }}</span>
          <span v-else-if="stopped">{{ stopped }}</span>
          <span v-else-if="scope.root!==scope.drive.root">扫描范围 {{ scope.path }}</span>
          <span v-else-if="last"><Clock3 :size="14"/>上次扫描 · {{ last }}</span>
          <span v-else>尚未扫描 {{ scope.path }}</span>
          <small v-if="!scanning && last && (stopped || scope.root!==scope.drive.root)">上次结果 · {{ last }}</small>
        </div>
        <button ref="scanButton" :class="scanning?'secondary-btn':'btn-primary'" @click="scanning ? finish('扫描已停止') : start()">
          <template v-if="scanning"><Square :size="14"/>停止扫描</template>
          <template v-else-if="last"><RefreshCw :size="14"/>{{ trail.length ? '重扫 '+scope.path[0]+' 盘' : '重新扫描' }}</template>
          <template v-else><ScanSearch :size="16"/>开始扫描</template>
        </button>
      </div>
      <template v-if="!scanning && last">
        <div class="views" role="group" aria-label="查看方式">
          <button :aria-pressed="!files" @click="files=false"><Folder :size="15"/>目录占用</button>
          <button :aria-pressed="files" @click="files=true"><File :size="15"/>大文件</button>
        </div>
        <div class="crumb">
          <button v-if="trail.length" id="up" class="icon-btn" aria-label="返回上一级" title="返回上一级 (Esc)" @click="back"><ArrowLeft :size="16"/></button>
          <button class="path" :title="'查看位置 '+path" :aria-label="'查看位置 '+path" @click="show('locate',path)">
            <span class="truncate"><bdi dir="ltr">{{ path }}</bdi></span><FolderOpen :size="15"/>
          </button>
          <label v-if="files" class="threshold"><ListFilter :size="14"/>
            <select v-model.number="minimum" aria-label="最小文件大小">
              <option v-for="n in [1,5,10]" :key="n" :value="n">≥ {{ n }} GB</option>
            </select>
          </label>
          <span v-else>已统计 {{ currentSize }}</span>
          <button class="icon-btn" title="统计说明" aria-label="统计说明" @click="show('info')"><Info :size="15"/></button>
        </div>
      </template>
    </div>

    <div ref="body" class="widget-body">
      <div v-if="scanning" class="scan-state">
        <div class="pulse" role="progressbar" aria-label="正在扫描"></div>
        <h2>已扫描 {{ scanned }} 个文件</h2>
        <code>{{ cursor }}</code>
        <label><input v-model="background" type="checkbox">仅本次允许后台完成</label>
        <p>{{ background ? '切换页签或隐藏后会继续，完成后自动停止。' : '切换页签或隐藏窗口会停止本次扫描。' }}</p>
      </div>
      <div v-else-if="!last" class="scan-state">
        <ScanSearch :size="30"/>
        <h2>哪些文件最占空间？</h2>
        <p>点「开始扫描」查看 {{ scope.path }} 下的目录和大文件。只统计大小，不读取文件内容。</p>
      </div>
      <template v-else>
        <div v-if="rows.length" class="entries">
          <component :is="entry.kind==='group'?'div':'button'" v-for="(entry,i) in rows"
            :id="'entry-'+i" :key="entry.name" class="disk-row" :title="entry.name" @click="open(entry,i)">
            <component :is="entry.kind==='folder'?Folder:entry.kind==='group'?Files:fileIcon(entry.name)" class="glyph" :size="18"/>
            <span class="name">{{ entry.name.split('\\').at(-1) }}</span>
            <b>{{ entry.size.toFixed(1) }} GB</b>
            <ChevronRight v-if="entry.kind==='folder'" :size="15"/>
            <FolderOpen v-if="entry.kind==='file'" :size="15"/>
            <span v-if="files" class="parent truncate"><bdi dir="ltr">{{ entry.name.slice(0,entry.name.lastIndexOf('\\')+1) }}</bdi></span>
            <template v-else>
              <span class="bar"><i :style="{ width:percent(entry.size)+'%' }"></i></span>
              <small>{{ percent(entry.size).toFixed(1) }}%</small>
            </template>
          </component>
        </div>
        <div v-else class="empty-state">
          此目录没有 ≥ {{ minimum }} GB 的文件。
          <button v-if="minimum>1" class="link-btn" @click="minimum=1">改为 ≥ 1 GB</button>
          <button v-else class="link-btn" @click="files=false">查看目录</button>
        </div>
        <button v-if="scope.skipped" class="skipped" @click="show('info')">本次扫描跳过 {{ scope.skipped }} 个目录<ChevronRight :size="13"/></button>
      </template>
    </div>
    <footer class="widget-footer">
      <ShieldCheck :size="14"/>{{ scanning ? '只统计文件大小，不修改文件' : '仅手动扫描 · 不持续监控磁盘' }}
    </footer>

    <dialog ref="modal" class="panel-menu" aria-labelledby="disk-title">
      <header class="drawer-header">
        <h2 id="disk-title">{{ { scope:'选择扫描范围', info:'统计说明', locate:'文件位置' }[overlay] }}</h2>
        <button class="icon-btn" aria-label="关闭" @click="modal?.close()"><X :size="16"/></button>
      </header>
      <template v-if="overlay==='scope'">
        <button v-for="(item,i) in scopes" :key="item.path" class="panel-option" :aria-pressed="selected===i" @click="choose(i)">
          <component :is="item.root===item.drive.root ? HardDrive : Folder" :size="17"/>
          <span>{{ item.root===item.drive.root ? item.drive.label : '仅扫描 '+item.path }}</span>
          <small>{{ completed[i]?'有结果':'未扫描' }}</small>
          <Check v-if="selected===i" :size="15"/>
        </button>
        <p>切换范围不会自动开始扫描。</p>
      </template>
      <template v-else-if="overlay==='info'">
        <p>{{ scope.path }} 共统计 {{ scope.count.toLocaleString('zh-CN') }} 个文件，合计 {{ scope.root.size.toFixed(1) }} GB。条形和百分比表示各项占当前目录的比例。</p>
        <p v-if="scope.skipped">跳过了 {{ scope.skipped }} 个无权访问或指向其他位置的目录。</p>
        <p>容量卡显示系统报告的整盘用量。列表按文件大小估算，受权限、硬链接和压缩等影响，合计可能不同，也不代表可释放空间。</p>
        <p>大文件只列出当前目录及其子目录中最大的 100 个文件，最小 1 GB。</p>
      </template>
      <template v-else>
        <code>{{ location }}</code>
        <p>正式版将在资源管理器中定位。原型只展示示例路径。</p>
        <button class="btn-primary" @click="modal?.close(); emit('copy', location)"><Copy :size="14"/>复制路径</button>
      </template>
    </dialog>
  </section>
</template>
