<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { ArrowLeft, BellRing, Check, ChevronDown, ChevronRight, CircleCheck, Clock3, Copy, File, FileArchive, Files, FileVideo,
  Folder, FolderOpen, HardDrive, Info, ListFilter, Play, RefreshCw, RotateCcw, ScanSearch, ShieldCheck, SlidersHorizontal, Square, X } from 'lucide-vue-next'
import { deferredDetails, formatCount, largeFiles, scopes as baseline, type Entry } from './samples'
import { useMonitor, type Schedule } from './monitor'
import MonitorSettings from './MonitorSettings.vue'
import DiskReport from './DiskReport.vue'
import './disk.css'

const props = defineProps<{ visible:boolean }>()
const emit = defineEmits<{ copy:[value:string], background:[active:boolean], notice:[label:string], notify:[text:string] }>()
const selected = ref(0)
const monitors = { D:useMonitor('D'), C:useMonitor('C') }
const monitor = computed(() => monitors[baseline[selected.value].drive.id])
const status = computed(() => monitor.value.state)
const rule = computed(() => status.value.rule)
const editing = ref(false)
const reporting = ref(false)
const reportButton = ref<HTMLButtonElement>()
const simulateButton = ref<HTMLButtonElement>()
const settingsButton = ref<HTMLButtonElement>()
const running = computed(() => ['creating','analyzing'].includes(status.value.phase))
const scopes = computed(() => baseline.map(item => {
  const { phase, sample, scannedAt } = monitors[item.drive.id].state
  if (phase === 'idle') return item
  const drive = { ...item.drive, used:sample.used }
  if (item.drive.root !== item.root || !scannedAt) return { ...item, drive }
  drive.root = sample.root
  return { ...item, drive, root:sample.root, count:sample.root.files! }
}))
const scope = computed(() => scopes.value[selected.value])
const drive = computed(() => scope.value.drive)
const usage = computed(() => Math.round(drive.value.used / drive.value.total * 100))
const completed = ref(['昨天 20:24', '', ''])
function scanTime(i:number) {
  const item = scopes.value[i]
  return (item.root===item.drive.root && monitors[item.drive.id].state.scannedAt) || completed.value[i]
}
const last = computed(() => scanTime(selected.value))
const stopped = ref('')
const scanning = ref(false)
const dirScanning = ref(false)
const background = ref(false)
const tick = ref(0)
const includeFree = ref(true)
const hoveredKey = ref('')
const scanButton = ref<HTMLButtonElement>()
const body = ref<HTMLElement>()
const trail = ref<{ entry:Entry, offset:number, index:number }[]>([])
const current = computed(() => trail.value.at(-1)?.entry ?? scope.value.root)
const path = computed(() => scope.value.path + trail.value.map(t => t.entry.name + '\\').join(''))
const isDriveRoot = computed(() => trail.value.length === 0 && scope.value.root === scope.value.drive.root)
const files = ref(false)
const minimum = ref(1)
const modal = ref<HTMLDialogElement>()
const overlay = ref<'scope'|'info'|'locate'>('scope')
const location = ref('')
/** 按需补扫后的目录缓存，模拟仅补扫当前查看的深层目录 */
const resolvedDirs = ref<Record<string, Entry[]>>({})

const palette = [
  '#E69F00', '#3B82F6', '#10B981', '#EC4899',
  '#8B5CF6', '#F97316', '#14B8A6', '#E11D48'
]
const otherColor = '#9CA3AF'
const freeColor = '#CBD5E1'

const currentChildren = computed<Entry[]>(() => {
  if (current.value.children?.length) return current.value.children
  return resolvedDirs.value[current.value.name] ?? []
})
const needsDirScan = computed(() =>
  !files.value && current.value.kind === 'folder' && current.value.deferred && !resolvedDirs.value[current.value.name]
)
const rows = computed(() => files.value
  ? largeFiles(current.value, path.value).filter(e => e.size >= minimum.value)
  : currentChildren.value)

const currentSize = computed(() => current.value.size.toFixed(1) + ' GB')
const freeSize = computed(() => Math.max(0, drive.value.total - drive.value.used))

interface Slice {
  key: string
  label: string
  size: number
  ratio: number
  color: string
  d: string
  entry?: Entry
  entryIndex?: number
  interactive: boolean
}

const MAX_SLICES = 8
const R_OUT = 90
const R_IN = 52

function arcPath(startAngle: number, endAngle: number): string {
  const sweep = endAngle - startAngle
  if (sweep >= Math.PI * 2 - 0.0005) {
    // 整圆用两段半圆弧绘制，避免 SVG 起终点重合
    return [
      `M 0 ${-R_OUT}`,
      `A ${R_OUT} ${R_OUT} 0 1 1 0 ${R_OUT}`,
      `A ${R_OUT} ${R_OUT} 0 1 1 0 ${-R_OUT}`,
      `M 0 ${-R_IN}`,
      `A ${R_IN} ${R_IN} 0 1 0 0 ${R_IN}`,
      `A ${R_IN} ${R_IN} 0 1 0 0 ${-R_IN}`,
      'Z'
    ].join(' ')
  }
  const x1 = Math.sin(startAngle) * R_OUT
  const y1 = -Math.cos(startAngle) * R_OUT
  const x2 = Math.sin(endAngle) * R_OUT
  const y2 = -Math.cos(endAngle) * R_OUT
  const x3 = Math.sin(endAngle) * R_IN
  const y3 = -Math.cos(endAngle) * R_IN
  const x4 = Math.sin(startAngle) * R_IN
  const y4 = -Math.cos(startAngle) * R_IN
  const large = sweep > Math.PI ? 1 : 0
  return `M ${x1.toFixed(2)} ${y1.toFixed(2)} A ${R_OUT} ${R_OUT} 0 ${large} 1 ${x2.toFixed(2)} ${y2.toFixed(2)} L ${x3.toFixed(2)} ${y3.toFixed(2)} A ${R_IN} ${R_IN} 0 ${large} 0 ${x4.toFixed(2)} ${y4.toFixed(2)} Z`
}

const colorByName = computed<Record<string, string>>(() => {
  const map: Record<string, string> = {}
  currentChildren.value.forEach((entry, i) => {
    map[entry.name] = i < MAX_SLICES ? palette[i % palette.length] : otherColor
  })
  return map
})

const chartTotal = computed(() =>
  isDriveRoot.value && includeFree.value ? current.value.size + freeSize.value : current.value.size
)

const slices = computed<Slice[]>(() => {
  const items = currentChildren.value
  const total = chartTotal.value || 1
  const raw: { key:string, label:string, size:number, color:string, entry?:Entry, entryIndex?:number, interactive:boolean }[] = []

  const shown = items.slice(0, MAX_SLICES)
  shown.forEach((entry, i) => {
    raw.push({
      key: entry.name,
      label: entry.name,
      size: entry.size,
      color: palette[i % palette.length],
      entry,
      entryIndex: i,
      interactive: entry.kind !== 'group'
    })
  })
  if (items.length > MAX_SLICES) {
    const rest = items.slice(MAX_SLICES)
    const restSize = rest.reduce((s, e) => s + e.size, 0)
    raw.push({
      key: '__other__',
      label: `其他 (${rest.length} 项)`,
      size: restSize,
      color: otherColor,
      interactive: false
    })
  }
  if (isDriveRoot.value && includeFree.value && freeSize.value > 0) {
    raw.push({
      key: '__free__',
      label: '可用空间',
      size: freeSize.value,
      color: freeColor,
      interactive: false
    })
  }

  let angle = 0
  return raw.map(item => {
    const ratio = item.size / total
    const next = angle + ratio * Math.PI * 2
    const slice: Slice = { ...item, ratio, d: arcPath(angle, next) }
    angle = next
    return slice
  })
})

const activeSlice = computed(() => slices.value.find(s => s.key === hoveredKey.value))

function show(view: typeof overlay.value, target = '') {
  overlay.value = view
  location.value = target
  nextTick(() => modal.value?.showModal())
}
function resetView() {
  trail.value = []
  files.value = false
  minimum.value = 1
  hoveredKey.value = ''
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
    hoveredKey.value = ''
    trail.value.push({ entry, index, offset: body.value?.scrollTop ?? 0 })
    nextTick(() => { body.value?.scrollTo(0, 0); document.getElementById('up')?.focus() })
  }
}
function onSliceClick(slice: Slice) {
  if (slice.entry && slice.entryIndex !== undefined) open(slice.entry, slice.entryIndex)
}
function back() {
  const parent = trail.value.pop()
  if (!parent) return
  files.value = false
  hoveredKey.value = ''
  nextTick(() => {
    body.value?.scrollTo(0, parent.offset)
    document.getElementById('entry-' + parent.index)?.focus({ preventScroll: true })
  })
}
function onEscape(e:KeyboardEvent) {
  if (e.key !== 'Escape' || !props.visible || document.querySelector('dialog[open]') ||
    e.isComposing || e.target instanceof HTMLSelectElement) return
  if (reporting.value) return closeReport()
  if (scanning.value) return
  back()
}

function resetDemo() {
  monitor.value.reset()
  stopped.value = ''
  resetView()
  nextTick(() => simulateButton.value?.focus())
}
function saveRule(next: Schedule) {
  if (Object.keys(next).some(key => next[key as keyof Schedule] !== rule.value[key as keyof Schedule])) {
    if (status.value.phase !== 'idle') resetDemo()
    status.value.rule = next
    nextTick(() => settingsButton.value?.focus())
  }
  emit('notify', drive.value.id + ' 盘监控设置已保存')
}
function simulate() {
  if (scanning.value || dirScanning.value) return
  monitor.value.simulate()
  stopped.value = ''
  resetView()
  nextTick(() => settingsButton.value?.focus())
}
function openReport() {
  status.value.unread = false
  reporting.value = true
}
function closeReport() {
  reporting.value = false
  nextTick(() => reportButton.value?.focus())
}
watch(() => status.value.phase, (phase, previous) => {
  if (previous === 'analyzing' && phase === 'ready' && props.visible) emit('notify', drive.value.id + ' 盘 Codex 分析完成')
})
watch(() => running.value ? 'Codex 分析中' : status.value.unread ? '磁盘分析报告已生成' : '',
  label => emit('notice', label))
function fileIcon(name:string) {
  if (/\.(mov|mp4)$/i.test(name)) return FileVideo
  if (/\.(zip|7z)$/i.test(name)) return FileArchive
  return File
}
function percent(size:number) {
  const base = isDriveRoot.value && includeFree.value && !files.value ? chartTotal.value : current.value.size
  return size / (base || 1) * 100
}
function rowMeta(entry: Entry): string {
  const parts: string[] = []
  if (entry.files && entry.kind !== 'file') parts.push(formatCount(entry.files) + ' 文件')
  if (entry.updated) parts.push(entry.updated)
  return parts.join(' · ')
}

// 手动扫描的进度与模拟定时检查相互独立。
let timer = 0
let dirTimer = 0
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
  hoveredKey.value = ''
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
    const time = '今天 ' + new Date().toTimeString().slice(0, 5)
    if (scope.value.root===drive.value.root && status.value.phase!=='idle') status.value.scannedAt = time
    else completed.value[selected.value] = time
    resetView()
  }
}
function scanCurrentDir() {
  if (dirScanning.value) return
  const target = current.value.name
  dirScanning.value = true
  dirTimer = window.setTimeout(() => {
    resolvedDirs.value = {
      ...resolvedDirs.value,
      [target]: deferredDetails[target] ?? [
        { name: '缓存文件', size: +(current.value.size * 0.65).toFixed(1), kind: 'group', files: 120 },
        { name: '其他文件', size: +(current.value.size * 0.35).toFixed(1), kind: 'group', files: 45 }
      ]
    }
    dirScanning.value = false
  }, 900)
}
function leave() {
  if (scanning.value && !background.value) finish('离开页面，扫描已停止')
  if (dirScanning.value) { clearTimeout(dirTimer); dirScanning.value = false }
}
function visibility() { if (document.hidden) leave() }
watch(() => props.visible, visible => { if (!visible) leave() })
watch(background, enabled => emit('background', enabled))
watch([files, minimum], () => { hoveredKey.value = ''; body.value?.scrollTo(0, 0) })
onMounted(() => {
  document.addEventListener('visibilitychange', visibility)
  window.addEventListener('keydown', onEscape)
})
onBeforeUnmount(() => {
  clearInterval(timer)
  clearTimeout(dirTimer)
  document.removeEventListener('visibilitychange', visibility)
  window.removeEventListener('keydown', onEscape)
})
</script>

<template>
  <section class="pane disk" role="tabpanel" aria-labelledby="tab-disk">
    <DiskReport v-if="reporting && status.session" :sample="status.sample" :rule="rule" :session="status.session" @back="closeReport"/>
    <div v-show="!reporting" class="widget-toolbar">
      <div class="paper progress capacity">
        <div>
          <button class="drive" aria-label="选择扫描范围" aria-haspopup="dialog" :disabled="scanning || running || dirScanning" @click="show('scope')">
            <HardDrive :size="16"/>{{ drive.label }}<ChevronDown :size="15"/>
          </button>
          <div class="free"><strong>{{ freeSize.toFixed(1) }}</strong> GB 可用</div>
          <span>已用 {{ drive.used.toFixed(1) }} GB，共 {{ drive.total }} GB</span>
        </div>
        <div class="ring" :style="{ '--task-ratio': usage/100 }"><b>{{ usage }}%<small>已用</small></b></div>
      </div>
      <div class="monitor-strip" :class="{ alarm:status.phase!=='idle' && status.phase!=='normal' }">
        <button ref="settingsButton" class="monitor-open" aria-label="监控设置" aria-haspopup="dialog" title="监控设置"
          :disabled="scanning || dirScanning" @click="editing=true">
          <SlidersHorizontal :size="16"/>
          <span role="status">
            <template v-if="status.phase==='idle'">
              <b>监控设置<ChevronRight :size="13"/><em v-if="rule.enabled">{{ rule.auto ? 'Codex 自动分析' : '仅报警' }}</em></b>
              <small v-if="rule.enabled">每天 {{ rule.morning }}、{{ rule.afternoon }} · {{ rule.threshold }}% 报警</small>
              <small v-else>{{ drive.id }} 盘监控已关闭</small>
            </template>
            <template v-else>
              <b v-if="status.phase==='normal'"><CircleCheck :size="14"/>未达到 {{ rule.threshold }}% 阈值</b>
              <b v-else-if="status.phase==='alert'"><BellRing :size="14"/>已报警 · 未启用自动分析</b>
              <b v-else-if="status.phase==='creating'"><BellRing :size="14"/>已报警 · 正在创建 Codex 会话</b>
              <b v-else-if="status.phase==='analyzing'">会话已创建 · 正在分析近 7 天增长</b>
              <b v-else><CircleCheck :size="14"/>Codex 分析完成</b>
              <small>{{ rule.afternoon }} · {{ drive.id }} 盘已用 {{ usage }}% · 阈值 {{ rule.threshold }}%</small>
            </template>
          </span>
        </button>
        <button v-if="status.phase==='idle' && rule.enabled" ref="simulateButton" class="demo-trigger"
          :title="'模拟今天 '+rule.afternoon+' 容量检查，已用 '+status.sample.percent+'%'" :disabled="scanning || dirScanning" @click="simulate">
          <Play :size="13"/>{{ status.sample.percent >= rule.threshold ? '模拟超限' : '模拟 '+status.sample.percent+'%' }}
        </button>
        <button v-if="status.phase==='ready'" ref="reportButton" class="demo-trigger" :disabled="scanning || dirScanning" @click="openReport">查看报告</button>
        <button v-if="status.phase!=='idle'" class="icon-btn" aria-label="重置演示" title="重置演示，保留监控设置"
          :disabled="scanning || dirScanning" @click="resetDemo"><RotateCcw :size="15"/></button>
        <div v-if="running" class="pulse" role="progressbar" aria-label="Codex 自动分析中"></div>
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
        <button ref="scanButton" :disabled="running || dirScanning" :class="scanning?'secondary-btn':'btn-primary'" @click="scanning ? finish('扫描已停止') : start()">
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

    <div v-show="!reporting" ref="body" class="widget-body">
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
      <div v-else-if="needsDirScan" class="scan-state">
        <template v-if="dirScanning">
          <div class="pulse" role="progressbar" aria-label="正在扫描当前目录"></div>
          <h2>正在扫描 {{ current.name }}…</h2>
          <code>{{ path }}</code>
        </template>
        <template v-else>
          <ScanSearch :size="28"/>
          <h2>未保留下级明细</h2>
          <p>全盘扫描为节省内存仅缓存了有限层级。{{ current.name }} 约 {{ currentSize }}（{{ formatCount(current.files) }} 个文件），点击可单独补扫。</p>
          <button class="btn-primary" @click="scanCurrentDir"><ScanSearch :size="15"/>扫描此目录</button>
        </template>
      </div>
      <template v-else>
        <!-- 可交互扇形/环形图（仅目录视图） -->
        <div v-if="!files && slices.length" class="chart-card">
          <div class="chart-head">
            <span class="chart-hint" role="status">
              <template v-if="activeSlice">
                <strong>{{ activeSlice.label }}</strong> · {{ activeSlice.size.toFixed(1) }} GB ({{ (activeSlice.ratio * 100).toFixed(1) }}%)
              </template>
              <template v-else>悬停联动，点击扇区或列表下钻</template>
            </span>
            <label v-if="isDriveRoot" class="free-toggle">
              <input v-model="includeFree" type="checkbox">含可用
            </label>
          </div>
          <div class="donut-wrap" @mouseleave="hoveredKey=''">
            <svg class="donut-svg" viewBox="-100 -100 200 200" role="img" :aria-label="current.name + ' 空间占用扇形图'">
              <path v-for="slice in slices" :key="slice.key" :d="slice.d" :fill="slice.color"
                class="donut-slice"
                :class="{
                  'is-static': !slice.interactive,
                  'is-active': hoveredKey === slice.key,
                  'is-dimmed': hoveredKey && hoveredKey !== slice.key
                }"
                @mouseenter="hoveredKey = slice.key"
                @click="onSliceClick(slice)">
                <title>{{ slice.label }}：{{ slice.size.toFixed(1) }} GB ({{ (slice.ratio * 100).toFixed(1) }}%)</title>
              </path>
            </svg>
            <button class="donut-center" :disabled="!trail.length" :aria-label="trail.length ? '返回上一级' : '当前目录汇总'" @click="back">
              <strong>{{ activeSlice ? activeSlice.size.toFixed(1) + ' G' : chartTotal.toFixed(0) + ' G' }}</strong>
              <span>{{ activeSlice ? activeSlice.label : (isDriveRoot && includeFree ? '已统计+可用' : current.name) }}</span>
              <small v-if="trail.length && !activeSlice"><ArrowLeft :size="10"/>返回上级</small>
            </button>
          </div>
        </div>

        <div v-if="rows.length" class="entries" @mouseleave="hoveredKey=''">
          <component :is="entry.kind==='group'?'div':'button'" v-for="(entry,i) in rows"
            :id="'entry-'+i" :key="entry.name" class="disk-row"
            :class="{
              'is-active': !files && hoveredKey === entry.name,
              'is-dimmed': !files && hoveredKey && hoveredKey !== entry.name
            }"
            :style="!files ? { '--slice-color': colorByName[entry.name] } : undefined"
            :title="entry.name"
            @mouseenter="!files && (hoveredKey = entry.name)"
            @focus="!files && (hoveredKey = entry.name)"
            @blur="!files && (hoveredKey = '')"
            @click="open(entry,i)">
            <span v-if="!files" class="swatch" :style="{ background: colorByName[entry.name] }"></span>
            <component :is="entry.kind==='folder'?Folder:entry.kind==='group'?Files:fileIcon(entry.name)" v-else class="glyph" :size="18"/>
            <span class="name-line">
              <span class="name">{{ entry.name.split('\\').at(-1) }}</span>
              <span v-if="entry.tag" class="tag">{{ entry.tag }}</span>
            </span>
            <b>{{ entry.size.toFixed(1) }} GB</b>
            <ChevronRight v-if="entry.kind==='folder'" :size="15"/>
            <FolderOpen v-if="entry.kind==='file'" :size="15"/>
            <span v-if="files" class="parent truncate"><bdi dir="ltr">{{ entry.name.slice(0,entry.name.lastIndexOf('\\')+1) }}</bdi></span>
            <template v-else>
              <span class="meta-line">
                <span class="bar"><i :style="{ width:percent(entry.size)+'%' }"></i></span>
                <span v-if="rowMeta(entry)" class="meta-text">{{ rowMeta(entry) }}</span>
              </span>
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
    <footer v-show="!reporting" class="widget-footer">
      <ShieldCheck :size="14"/>模拟数据 · 不访问磁盘或调用 Codex
    </footer>

    <MonitorSettings v-if="editing" :drive="drive.id" :rule="rule" :simulated="status.phase!=='idle'"
      @close="editing=false" @save="saveRule"/>
    <dialog ref="modal" class="panel-menu" aria-labelledby="disk-title">
      <header class="drawer-header">
        <h2 id="disk-title">{{ { scope:'选择扫描范围', info:'统计说明', locate:'文件位置' }[overlay] }}</h2>
        <button class="icon-btn" aria-label="关闭" @click="modal?.close()"><X :size="16"/></button>
      </header>
      <template v-if="overlay==='scope'">
        <button v-for="(item,i) in scopes" :key="item.path" class="panel-option" :aria-pressed="selected===i" @click="choose(i)">
          <component :is="item.root===item.drive.root ? HardDrive : Folder" :size="17"/>
          <span>{{ item.root===item.drive.root ? item.drive.label : '仅扫描 '+item.path }}</span>
          <small>{{ scanTime(i)?'有结果':'未扫描' }}</small>
          <Check v-if="selected===i" :size="15"/>
        </button>
        <p>切换范围不会自动开始扫描。</p>
      </template>
      <template v-else-if="overlay==='info'">
        <p>{{ scope.path }} 共统计 {{ scope.count.toLocaleString('zh-CN') }} 个文件，合计 {{ scope.root.size.toFixed(1) }} GB。条形和百分比表示各项占当前目录的比例。</p>
        <p v-if="scope.skipped">跳过了 {{ scope.skipped }} 个无权访问或指向其他位置的目录。</p>
        <p>容量卡显示系统报告的整盘用量。列表按文件大小估算，受权限、硬链接和压缩等影响，合计可能不同，也不代表可释放空间。</p>
        <p>深层目录默认不保留全部明细，下钻时可点击「扫描此目录」按需补扫。大文件只列出当前目录及其子目录中最大的 100 个文件，最小 1 GB。</p>
      </template>
      <template v-else>
        <code>{{ location }}</code>
        <p>正式版将在资源管理器中定位。原型只展示示例路径。</p>
        <button class="btn-primary" @click="modal?.close(); emit('copy', location)"><Copy :size="14"/>复制路径</button>
      </template>
    </dialog>
  </section>
</template>
