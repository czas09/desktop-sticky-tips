<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { ArrowLeft, Check, ChevronDown, ChevronRight, CircleHelp,
  Clock3, Cpu, RefreshCw, SquareTerminal, Triangle, X } from 'lucide-vue-next'
import UsageMark from './UsageMark.vue'
import { estimate, kinds, money, number, useUsage, dateLabel, time, label, type Preview, type Row, type Sum } from './usage'
import { desktopMode } from './native'

const props = defineProps<{ visible: boolean, preview?: Preview, scene?: string }>()
const emit = defineEmits<{ recover: [] }>()
const periods = [{ n: 1, name: '今天' }, { n: 7, name: '近 7 天' }, { n: 30, name: '近 30 天' }, { n: 0, name: '全部' }]
const period = ref(periods[0])
const by = ref<'来源' | '模型'>('来源')
const filter = ref('')
const sort = ref('最近使用')
const tokenChoice = ref<boolean>()
const short = matchMedia('(max-height: 600px)')
const shortWindow = ref(short.matches)
const showTokens = computed(() => tokenChoice.value ?? !shortWindow.value)
function resize() { shortWindow.value = short.matches }
const selected = ref('')
const list = ref<HTMLElement>()
const backButton = ref<HTMLButtonElement>()
const help = ref<HTMLDialogElement>()
const query = computed(() => ({
  period: ({ 1: 'Today', 7: 'Week', 30: 'Month' } as Record<number,string>)[period.value.n] ?? 'All',
  sort: sort.value === '最近使用' ? 'Recent' : sort.value === '费用最高' ? 'Cost' : 'Tokens',
  source: by.value === '来源' && filter.value || undefined,
  model: by.value === '模型' && filter.value || undefined
}))
const { snapshot, detail: current, loading, refreshing, refreshed, progress, error, refresh: scan, load, clear } = useUsage(props, query, selected)
const rebuild = ref(false)
const refreshButton = ref<HTMLButtonElement>()
const updated = computed(() => {
  if (props.preview) return '模拟数据 · 上次刷新 ' + demoTime.value
  const at = snapshot.value?.status?.as_of
  return at ? '上次刷新 ' + new Date(at).toLocaleDateString('zh-CN') + ' ' + time(at) : '—'
})
const demoTime = ref('16:00')
const confirming = ref(false)
const clearing = ref(false)
const cleared = ref(false)
const empty: Sum = { count: 0, missing: 0, tokens: 0, counts: [0,0,0,0], cost: 0, hit: null }
const summary = computed(() => snapshot.value?.summary ?? empty)
const sessions = computed(() => snapshot.value?.sessions ?? [])
const detail = computed(() => current.value && { ...current.value.row, calls: current.value.calls })
const status = computed(() => snapshot.value?.status)
const sources = ['Codex', 'Codex 归档', 'Antigravity', 'Insiders', 'Antigravity CLI']
const failed = computed(() => sources.filter((_,i) => status.value?.failed[i]).join('、'))
const caution = computed(() => {
  const parts: string[] = []
  if (status.value?.pending) parts.push(`${status.value.pending} 笔重复候选待核对`)
  if (status.value?.invalid) parts.push(`${status.value.invalid} 条记录异常`)
  return parts.length ? parts.join('，') + '。未确认用量未计入。' : ''
})
const emptyTitle = computed(() => {
  if (props.preview) return '暂无本机会话'
  if (failed.value || error.value) return '部分来源暂不可用'
  if (!desktopMode) return '请在桌面版检查本机用量'
  if (loading.value || refreshing.value) return '正在检查本机会话…'
  if (status.value?.unsupported) return '当前格式未提供用量'
  return status.value?.found.some(Boolean) ? '所选时段没有调用' : '未发现本机会话目录'
})
let origin: HTMLButtonElement | null = null
let filterOrigin: HTMLButtonElement | null = null
let offset = 0

const groups = computed(() => {
  const map = by.value === '来源' ? snapshot.value?.sources : snapshot.value?.models
  return Object.entries(map ?? {}).map(([name, sum]) => ({
    name, sum, share: summary.value.cost ? Math.round(sum.cost * 1000 / summary.value.cost) / 10 : 0
  })).sort((a,b) => b.sum.cost - a.sum.cost)
})
function resetList() {
  filter.value = ''
  selected.value = ''
  if (list.value) list.value.scrollTop = 0
}
watch(period, resetList)
watch(() => props.scene, (scene, old) => {
  if (scene === 'normal' && old === 'failed') return
  refreshing.value = false
  refreshed.value = false
  demoTime.value = '16:00'
  resetList()
})
async function pickGroup(name: string, event: MouseEvent) {
  const trigger = event.currentTarget as HTMLButtonElement
  filterOrigin = trigger
  filter.value = filter.value === name ? '' : name
  await nextTick()
  if (loading.value) await new Promise<void>(resolve => {
    const stop = watch(loading, busy => { if (!busy) { stop(); resolve() } }, { flush: 'post' })
  })
  const first = list.value?.querySelector<HTMLButtonElement>('.session')
  if (filter.value && first && first.getBoundingClientRect().bottom > list.value!.getBoundingClientRect().bottom) {
    const clear = list.value!.querySelector<HTMLButtonElement>('.remove-filter')!
    clear.scrollIntoView({ block: 'start' })
    clear.focus({ preventScroll: true })
  }
}
async function clearFilter() {
  filter.value = ''
  await nextTick()
  filterOrigin?.focus({ preventScroll: true })
  filterOrigin?.scrollIntoView({ block: 'nearest' })
}
function inspect(row: Row, e: MouseEvent) {
  origin = e.currentTarget as HTMLButtonElement
  offset = list.value!.scrollTop
  selected.value = row.id
}
watch(() => detail.value?.id, id => {
  if (id && props.visible) nextTick(() => backButton.value?.focus({ preventScroll: true }))
})
async function back() {
  selected.value = ''
  await nextTick()
  if (list.value) list.value.scrollTop = offset
  origin?.focus({ preventScroll: true })
  origin?.scrollIntoView({ block: 'nearest' })
}
function escape(e: KeyboardEvent) {
  if (!props.visible || e.isComposing || e.defaultPrevented || e.key !== 'Escape' ||
      document.querySelector('dialog[open],.overlay,.opacity-popover,.tab-menu:not([style*="display: none"])')) return
  if (detail.value) void back()
}
async function refresh() {
  if (refreshing.value || clearing.value) return
  const first = !snapshot.value
  cleared.value = false
  await scan(rebuild.value)
  if (error.value) return
  rebuild.value = false
  if (props.scene === 'failed') emit('recover')
  if (props.preview && !first) demoTime.value = time(Date.now())
  await nextTick()
  if (first && props.visible && document.activeElement === document.body) refreshButton.value?.focus()
}
async function clearIndex() {
  if (clearing.value) return
  clearing.value = true
  try {
    await clear()
    help.value?.close()
    cleared.value = true
    resetList()
    rebuild.value = false
  } catch {
    error.value = '清除未完成，请重试。'
    help.value?.close()
  } finally { clearing.value = false }
}
onMounted(() => {
  window.addEventListener('keydown', escape)
  short.addEventListener('change', resize)
})
onBeforeUnmount(() => {
  window.removeEventListener('keydown', escape)
  short.removeEventListener('change', resize)
})
</script>

<template>
  <section v-show="visible" class="pane usage-panel" aria-label="会话用量">
    <div v-if="!snapshot" class="widget-body start">
      <div class="empty-state">
        <UsageMark :size="30"/>
        <strong role="status">{{ refreshing ? progress || '正在读取用量…' : cleared ? '已清除本机索引' : '尚未读取用量' }}</strong>
        <span v-if="error" role="alert">{{ error }}</span>
        <span v-else>{{ preview ? '点击刷新查看模拟数据。' : desktopMode ? '仅在点击刷新时读取本机模型用量。' : '请在桌面版查看本机用量。' }}</span>
        <button v-if="desktopMode || preview" class="btn-primary" :aria-disabled="refreshing" @click="refresh">
          <RefreshCw :size="15" :class="{ spinning: refreshing }"/>{{ refreshing ? '刷新中…' : rebuild ? '刷新并重建索引' : '刷新用量' }}
        </button>
        <button class="link-btn" @click="help?.showModal()">计价说明</button>
      </div>
    </div>
    <template v-else>
    <div v-show="!detail" class="widget-toolbar">
      <div class="paper bill" role="status">
        <div>
          <b>{{ period.name }} · {{ summary.missing ? '已估算部分' : 'API 费用估算' }}</b>
          <strong>{{ estimate(summary, false) }}</strong>
          <span>{{ number(summary.tokens) }} Token · {{ number(summary.count) }} 次调用</span>
        </div>
        <div class="hit">
          <div class="ring" aria-hidden="true" :style="{ '--task-ratio': (summary.hit ?? 0) / 100 }"></div>
          <span>缓存命中</span>
          <b>{{ summary.hit == null ? '—' : summary.hit + '%' }}</b>
        </div>
      </div>
      <div class="periods" role="group" aria-label="统计时段">
        <button v-for="p in periods" :key="p.n" class="filter-pill" :class="{ 'is-active': period.n === p.n }"
          :aria-pressed="period.n === p.n" @click="period = p">{{ p.name }}</button>
        <button class="icon-btn help" aria-label="计价说明" title="计价说明" aria-haspopup="dialog" @click="help?.showModal()"><CircleHelp :size="16"/></button>
        <button ref="refreshButton" class="icon-btn" :title="rebuild ? '刷新并重建索引' : '刷新用量'" :aria-label="rebuild ? '刷新并重建索引' : '刷新用量'" :aria-disabled="refreshing" @click="refresh">
          <Check v-if="refreshed" :size="16"/><RefreshCw v-else :size="16" :class="{ spinning: refreshing }"/>
        </button>
      </div>
    </div>
    <div ref="list" v-show="!detail" class="widget-body">
      <small class="updated" role="status"><Clock3 :size="13"/>{{ refreshing ? progress || '正在刷新…' : (rebuild ? '下次刷新将重建索引' : updated) }}</small>
      <div v-if="scene === 'failed' || failed || error" class="notice" role="alert">
        <span>{{ error || (failed || 'Antigravity') + ' 读取失败，保留上次结果。' }}</span>
        <button class="link-btn" :disabled="refreshing" @click="refresh">{{ refreshing ? '刷新中' : '刷新' }}</button>
      </div>
      <p v-if="caution" class="notice" role="status">{{ caution }}</p>
      <p v-if="status?.unsupported && summary.count" class="notice">部分 CLI 记录的当前格式未提供用量。</p>
      <div v-if="!summary.count" class="empty-state" role="status">
        <UsageMark :size="30"/>
        <strong>{{ emptyTitle }}</strong>
        <span v-if="!refreshing">在 Codex 或 Antigravity 完成一次会话后刷新。</span>
        <button v-if="(preview || desktopMode) && !failed && !error" class="secondary-btn" :disabled="refreshing" @click="refresh">{{ refreshing ? '刷新中…' : '刷新' }}</button>
      </div>
      <template v-else>
        <p v-if="summary.missing" role="status" class="notice">{{ summary.missing }} 次调用未定价，仅计入 Token。占比按已估金额计算。{{ summary.unknown ? '普通输入含未拆分缓存。' : '' }}</p>
        <div class="heading">
          <h2 class="section-title">费用分布</h2><small class="hint">点行筛选会话</small>
          <div class="mode" role="group" aria-label="费用分组">
            <button v-for="key in (['来源','模型'] as const)" :key="key" :aria-pressed="by === key"
              @click="by = key; filter = ''">{{ key }}</button>
          </div>
        </div>
        <div class="sheet" role="group" aria-label="筛选会话">
          <button v-for="group in groups" :key="group.name" class="row distribution"
            :aria-pressed="filter === group.name" :title="'筛选会话 · ' + group.name"
            @click="pickGroup(group.name, $event)">
            <component :is="filter === group.name ? Check : by === '模型' ? Cpu : group.name === 'Codex' ? SquareTerminal : Triangle" :size="17"/>
            <span class="stack">
              <span class="row-label">{{ group.name }}</span>
              <span class="track"><span :style="{width: group.share+'%'}"></span></span>
            </span>
            <small>{{ group.sum.missing === group.sum.count ? '未定价' : group.share+'%' }}</small>
            <strong>{{ estimate(group.sum) }}</strong>
          </button>
        </div>
        <button class="token-trigger section-title" :aria-expanded="showTokens" aria-controls="token-detail" @click="tokenChoice = !showTokens">
          Token 构成<ChevronDown :size="14" :class="{ flipped: showTokens }"/>
        </button>
        <div id="token-detail" v-show="showTokens" class="sheet stats" :class="{ large: summary.counts.some(n => n >= 10000000) }">
          <div v-for="(name,i) in kinds" :key="name"><small>{{ name }}</small><strong>{{ number(summary.counts[i]) }}</strong></div>
        </div>
        <div class="heading">
          <h2 class="section-title">会话 · {{ snapshot?.count }}</h2>
          <select class="sort-trigger" v-model="sort" aria-label="会话排序">
            <option>最近使用</option><option>费用最高</option><option>Token 最多</option>
          </select>
        </div>
        <button v-if="filter" class="remove-filter filter-pill is-active" :aria-label="'清除筛选 ' + filter" @click="clearFilter">
          {{ filter }} · {{ by === '模型' ? '仅列该模型的调用' : '仅筛选会话' }}<X :size="13"/>
        </button>
        <p v-if="!sessions.length && filter" class="notice">没有匹配会话，请清除筛选。</p>
        <div class="sheet" aria-label="会话列表">
          <button class="row session" v-for="s in sessions" :key="s.id" @click="inspect(s, $event)">
            <span class="stack">
              <span class="row-label">{{ label(s) }}</span>
              <small>{{ dateLabel(s, status?.as_of) === '今天' ? s.time ?? time(s.at) : dateLabel(s, status?.as_of) }} · {{ s.models.length > 1 ? s.models.length + ' 个模型' : s.models[0] }}</small>
            </span>
            <span class="stack right"><strong>{{ s.sum.missing === s.sum.count ? '未定价' : estimate(s.sum) }}</strong>
              <small>{{ number(s.sum.tokens) }} Token</small>
            </span>
            <ChevronRight :size="15"/>
          </button>
        </div>
        <button v-if="snapshot?.next != null" class="link-btn" :disabled="loading" @click="load(true)">更多会话</button>
      </template>
    </div>

    <template v-if="detail">
      <div class="widget-toolbar">
        <div class="heading">
          <button class="back" ref="backButton" @click="back"><ArrowLeft :size="16"/>返回</button>
          <h2>{{ label(detail) }}</h2>
          <button class="icon-btn" aria-label="计价说明" title="计价说明" aria-haspopup="dialog" @click="help?.showModal()"><CircleHelp :size="16"/></button>
        </div>
      </div>
      <div class="widget-body detail">
        <div v-if="failed || error" class="notice" role="alert">
          <span>{{ error || failed + ' 读取失败，保留上次结果。' }}</span>
          <button class="link-btn" :disabled="refreshing" @click="refresh">刷新</button>
        </div>
        <div class="paper bill">
          <div>
            <b>{{ dateLabel(detail, status?.as_of) }} {{ detail.time ?? time(detail.at) }} · {{ by === '模型' && filter ? '所选模型' : '会话' }}估算</b>
            <strong>{{ estimate(detail.sum) }}</strong>
            <span>{{ number(detail.sum.tokens) }} Token · {{ detail.sum.count }} 次调用</span>
          </div>
        </div>
        <div class="heading"><h2 class="section-title">按调用核对</h2><small>单价为美元 / 百万 Token</small></div>
        <article class="sheet" v-for="(c,k) in detail.calls" :key="k">
          <header class="call-head"><strong>{{ c.model }}</strong><strong>{{ c.cost === null ? '未定价' : money(c.cost) }}</strong></header>
          <small v-if="c.at" class="rate">{{ new Date(c.at).toLocaleString('zh-CN') }} · {{ c.basis }}
            <span v-if="c.priced_as && c.priced_as !== c.model"> · 按 {{ c.priced_as }}</span>
            <span v-if="c.reasoning"> · 含推理 {{ number(c.reasoning) }}</span>
          </small>
          <p v-if="c.cost === null" class="missing">{{ c.unknown ? '缓存拆分不完整，输入含未拆分部分' : '没有匹配的模型或分项价格' }}，以下用量未计入金额。</p>
          <small v-if="c.cost != null" class="rate">{{ c.priced_as === 'deepseek-flash' ? '峰时价' : c.above ? '长上下文' : '标准价' }} · 输入共 {{ number(c.counts[0]+c.counts[1]+c.counts[2]) }} Token
            <span v-if="c.above">，超过 {{ number(c.above) }}，整次采用长上下文费率</span>
            <span v-if="c.counts[2]"> · 按短时缓存写入估算</span>
          </small>
          <table>
            <thead><tr><th>项目</th><th>Token</th><th>单价</th><th>金额</th></tr></thead>
            <tbody>
              <tr v-for="(name,i) in kinds" :key="name">
                <th scope="row">{{ name }}</th><td>{{ number(c.counts[i]) }}</td><td>{{ c.prices[i] == null ? '—' : c.prices[i]! / 1000 }}</td>
                <td>{{ c.prices[i] == null || c.parts[i] == null ? '—' : money(c.parts[i]!) }}</td>
              </tr>
            </tbody>
          </table>
        </article>
        <button v-if="current?.next != null" class="link-btn" :disabled="loading" @click="load(true)">更多调用</button>
        <small class="updated">{{ preview ? '示例' : '' }}价表 {{ snapshot?.price_version }} · 仅供估算</small>
      </div>
    </template>
    </template>
    <dialog @close="confirming = false" ref="help" class="panel-menu" aria-label="计价说明">
      <header class="drawer-header">
        <h2>计价说明</h2>
        <button class="icon-btn" autofocus aria-label="关闭计价说明" @click="help?.close()"><X :size="16"/></button>
      </header>
      <p>按公开 API 单价折算为美元。订阅实际扣费和剩余额度请查看服务商账单。</p>
      <p>每次调用的普通输入、缓存读写、输出分别计费后相加。输出已包含推理用量。缓存命中率为缓存读取占总输入的比例。</p>
      <p>GPT-6.3 Astra 单次总输入超过 272,000 Token 时，整次采用长上下文价格。缺少价格时只计 Token。</p>
      <small><template v-if="snapshot">{{ preview ? '示例' : '' }}价表 {{ snapshot.price_version }} · </template>DeepSeek Flash 固定按峰时价估算，不计低峰折扣。其他模型按 Standard 文本费率估算。金额汇总后取三位小数。缓存写按标准短时价，未计独立工具费。命中率仅含缓存可拆分的调用。</small>
      <template v-if="desktopMode">
        <p>仅在本机读取用量元数据。索引独立于小贴士数据目录，清除不会改动原始会话。</p>
        <small v-for="(name,i) in sources" :key="name" class="source-state">{{ name }} · {{ !status ? '未检查' : status.failed[i] ? '读取失败' : status?.found[i] ? '已发现' : '未发现目录' }}</small>
        <div v-if="!confirming" class="actions">
          <label><input type="checkbox" v-model="rebuild" :disabled="refreshing">下次刷新时重建索引</label>
          <button class="link-btn" :disabled="refreshing" @click="confirming = true">清除本机索引</button>
        </div>
        <div v-else>
          <p>清除后不再显示当前结果。下次点击刷新时重新扫描。</p>
          <div class="actions"><button class="link-btn" :disabled="clearing" @click="confirming = false">取消</button>
            <button class="secondary-btn" :disabled="clearing" @click="clearIndex">确认清除</button></div>
        </div>
      </template>
    </dialog>
  </section>
</template>

<style scoped>
.usage-panel { font-variant-numeric:tabular-nums }
.usage-panel :is(h2,p) { margin:0 }
.usage-panel :is(h2,strong) { font-weight:600 }
.usage-panel small { font-size:12px; color:var(--sub) }
.usage-panel :is(.bill,.periods,.heading,.row,.updated,.back,.remove-filter,.call-head,.notice) {
  display:flex; align-items:center; gap:8px;
}
.usage-panel :is(.bill,.heading,.call-head,.notice) { justify-content:space-between }
.bill > div:first-child { min-width:0; overflow-wrap:anywhere }
.bill > div:first-child > span { display:block; font-size:12px; margin-top:3px }
.hit { display:grid; place-items:center; gap:3px; font-size:12px; white-space:nowrap }
.hit .ring,.hit b { grid-area:1/1 }
.hit b { z-index:1; font-size:12px }
.hit .ring { width:58px; height:58px }
.hit .ring::after { content:""; width:46px; height:46px; border-radius:50%; background:#ffdc69 }
.periods { gap:5px }
.periods .filter-pill { min-height:29px; padding-inline:9px }
.periods .help { margin-left:auto }
.usage-panel .icon-btn { flex:none }
.spinning { animation:rotate .8s linear infinite }
@keyframes rotate { to { transform:rotate(360deg) } }
.usage-panel .heading { min-height:27px; gap:4px }
.mode { display:flex; padding:2px; background:var(--well); border-radius:7px; gap:2px }
.usage-panel :where(.row,.mode button,.back) { color:inherit; border:none; background:none; cursor:pointer }
.hint { margin-right:auto; margin-left:5px }
.mode button { font-size:12px; color:var(--sub); border-radius:6px; padding:3px 10px }
.mode button[aria-pressed=true] { color:var(--accent-primary); background:var(--soft); box-shadow:inset 0 0 0 1px var(--accent-primary) }
.usage-panel .sheet { border-radius:10px; overflow:clip; background:var(--paper-card); color:var(--ink) }
.row { padding:9px 12px; text-align:left; width:100%; min-height:48px; gap:10px }
.row + .row { border-top:1px solid var(--border-subtle) }
.usage-panel .row:hover,.mode button:not([aria-pressed=true]):hover,.back:hover { background:var(--surface-pill) }
.usage-panel .row[aria-pressed=true] { background:var(--soft); box-shadow:inset 3px 0 var(--fill) }
.row :deep(svg) { color:var(--sub); flex:none }
.distribution :deep(svg),.row[aria-pressed=true] :deep(svg) { color:var(--accent-primary) }
.stack { min-width:0; display:grid; gap:3px; flex:1; overflow-wrap:anywhere }
.stack.right { text-align:right; flex:none }
.row-label { font-weight:600 }
.distribution strong { min-width:57px; text-align:right; font-size:13px }
.track { background:var(--well); border-radius:2px; overflow:hidden; height:4px }
.track span { display:block; background:var(--fill); height:100%; border-radius:inherit }
.usage-panel .token-trigger { display:flex; align-items:center; align-self:flex-start; gap:5px; min-height:27px; padding:0; border:none; color:var(--accent-primary); background:none; cursor:pointer }
.flipped { transform:rotate(180deg) }
.stats { display:grid; grid-template-columns:repeat(4,minmax(0,1fr)); padding:12px 0; text-align:center }
.stats.large { grid-template-columns:repeat(2,minmax(0,1fr)); row-gap:10px }
.stats.large > div:nth-child(3) { border-left:none }
.stats > div + div { border-left:1px solid var(--border-subtle) }
.stats strong { display:block; font-size:13px; margin-top:3px; overflow-wrap:anywhere }
.remove-filter { align-self:flex-start; white-space:normal; overflow-wrap:anywhere }
.session { min-height:60px }
.updated { align-self:center; gap:5px; margin-block:4px }
.notice { padding:8px 11px; background:var(--soft); font-size:12px; border-radius:7px }
.notice button { flex:none }
.start { justify-content:safe center }
.start .btn-primary { display:inline-flex; align-items:center; gap:6px; margin-top:4px }
.start .empty-state > :deep(svg) { color:var(--accent-primary) }
.empty-state { display:grid; justify-items:center; gap:10px }
.empty-state strong { color:var(--ink); font-size:14px }
.back { padding:4px 6px; border-radius:7px }
.heading h2:not(.section-title) { font-size:15px }
.detail article { padding:12px }
.call-head { overflow-wrap:anywhere }
.call-head strong:last-child { flex:none }
.usage-panel :is(.rate,.missing) { display:block; margin:4px 0 8px; color:var(--sub); font-size:12px }
.detail table { width:100%; border-collapse:collapse; font-size:12px; text-align:right }
.detail :is(th,td) { padding:6px 0; font-weight:400 }
.detail tbody tr { border-top:1px solid var(--border-subtle) }
.detail th:first-child { text-align:left }
.detail thead { color:var(--sub) }
.panel-menu { overflow-y:auto; max-height:90vh }
.source-state { display:block }
.actions { display:flex; justify-content:space-between; margin-top:12px }
.panel-menu p { margin:12px 0; line-height:1.65 }
@media (height <= 600px) {
  .usage-panel .widget-toolbar { padding-bottom:6px; gap:6px }
  .usage-panel .widget-body { gap:6px }
  .row { padding-block:6px }
  .hit .ring { width:52px; height:52px }
  .hit .ring::after { width:42px; height:42px }
}
@media (height <= 480px) {
  .bill { gap:3px }
  .hit { white-space:normal; text-align:center; max-width:62px }
  .hit b { grid-area:2/1 }
  .usage-panel .bill > div:first-child > span { margin-top:1px }
}
@media (prefers-reduced-motion:reduce) { .spinning { animation:none } }
</style>
