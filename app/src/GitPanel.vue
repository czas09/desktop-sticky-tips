<script setup lang="ts">
import { computed, nextTick, watch, onUnmounted, ref, shallowRef } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import { ArrowLeft, Check, Cloud, FolderPlus, Tag, GitBranch, RefreshCw, Settings, X } from 'lucide-vue-next'
import GitDetail from './GitDetail.vue'
import { clipboardWrite, desktopMode } from './native'
import { commitMarkers, parseTrees, layout, type Commit, type Snapshot } from './gitGraph'
import type { AppData } from './model'

const props = defineProps<{ visible: boolean, workspaceVisible: boolean }>()
const config = defineModel<AppData['git']>()
const emit = defineEmits<{ notify: [message: string] }>()
const current = computed(() => config.value?.current ?? '')
const paths = computed(() => config.value?.paths ?? [])
const worktrees = computed(() => config.value?.worktrees ?? [])
const isTree = (path: string) => worktrees.value.includes(path)
const name = (path: string) => path.split(/[\\/]/).pop() || path
const view = ref<'refs' | 'settings' | 'graph' | 'trees' | 'detail'>(current.value ? 'graph' : 'settings')
const repo = shallowRef<Snapshot>()
const busy = ref(false)
const error = ref('')
const selected = ref<Commit>()
const back = ref<HTMLButtonElement>()
async function returnToGraph() {
  const id = view.value === 'detail' ? selected.value?.id : undefined
  view.value='graph'
  // 返回后只靠提交 ID 恢复焦点，释放可能较大的文件清单。
  summary.value = undefined
  selected.value = undefined
  error.value=''
  if (!repo.value) void refresh()
  await nextTick()
  restoreScroll()
  if (id && list.value) {
    const row = [...list.value.querySelectorAll<HTMLButtonElement>('[data-commit]')].find(el=>el.dataset.commit===id)
    row?.focus({ preventScroll:true })
  }
}
watch([view,busy], async ([next,pending])=>{
  if (next==='detail' && !pending) {
    await nextTick()
    back.value?.focus()
  }
})
const summary = shallowRef<Record<string, string>>()
const query = ref('')
const list = ref<HTMLElement>()
const offset = ref(0)
let count = 200
let timer: number
let alive = true
const working = 'working'
const rows = computed(() => {
  const r = repo.value
  if (!r) return []
  const commits = [...r.commits]
  if (r.changes.length) commits.unshift({
    id: working, parents: r.head === '(initial)' ? [] : [r.head], title: '未提交的更改',
    refs: '', date: '', author: r.changes.length + ' 项 · 暂存区与工作区'
  })
  const markers = commitMarkers(r, trees.value)
  if (r.changes.length) markers.unshift({ refs: [], badges: [], title: '' })
  return layout(commits).map((row, i) => ({ ...row, marker: markers[i] }))
})
const start = computed(() => Math.max(0, Math.floor(offset.value / 52) - 6))
const trees = computed(() => parseTrees(repo.value?.trees ?? ''))
const references = computed(() => rows.value.flatMap(({ marker, commit }, index) =>
  marker.refs.map(r => ({ ...r, index, id: commit.id }))
))
async function locate(index: number) {
  view.value = 'graph'
  await nextTick()
  jump(index)
}
const matches = computed(() => {
  const q = query.value.trim().toLowerCase()
  return q ? rows.value.flatMap(({ commit: c }, i) =>
    [c.id, c.author, c.refs, c.title, c.date].some(v => v.toLowerCase().includes(q)) ? [i] : []) : []
})
function jump(i: number) {
  if (list.value) list.value.scrollTop = Math.max(0, i * 52 - 52)
}
function locateHead() {
  const i = rows.value.findIndex(r => r.commit.id === repo.value?.head)
  if (i < 0) emit('notify', '已加载的历史中没有 HEAD 提交')
  else jump(i)
}
function findNext() {
  const i = matches.value.find(n => n * 52 > offset.value + 52) ?? matches.value[0]
  if (i != null) jump(i)
}
async function run(fn: () => Promise<void>) {
  if (busy.value) return
  error.value = ''
  busy.value = true
  try { await fn() }
  catch (e) { error.value = String(e) }
  finally { busy.value = false }
}
async function switchRepo(event: Event) {
  const select = event.target as HTMLSelectElement
  const path = select.value
  select.value = current.value
  await refresh(path, 200)
}
function refresh(path = current.value, limit = count, worktree = isTree(path)) {
  if (!path) return
  return run(async () => {
    const data = await invoke<Snapshot>('git_read', { path, count: limit, revision: null, worktree })
    if (!alive) return
    const root = paths.value.find(p => p.toLowerCase() === data.root.toLowerCase()) ?? data.root
    const switching = root !== current.value || worktree !== isTree(root)
    if (switching) {
      const tracked = worktrees.value.filter(p => p !== root)
      if (worktree) tracked.push(root)
      config.value = { ...config.value, paths: [...new Set([...paths.value, root])], current: root, worktrees: tracked }
      query.value = ''
      offset.value = 0
      selected.value = undefined
      summary.value = undefined
      view.value = 'graph'
    } else if (view.value === 'detail' && selected.value) {
      const revision = selected.value.id
      summary.value = await invoke<Record<string, string>>('git_read', { path, count: limit, revision })
      selected.value = data.commits.find(c => c.id === revision) ?? selected.value
    }
    // Keep the same commit and intra-row offset when newer commits arrive.
    if (!switching && list.value?.clientHeight) offset.value = list.value.scrollTop
    const index = Math.floor(offset.value / 52)
    const anchor = index > 0 ? rows.value[index]?.commit.id : undefined
    repo.value = data
    count = limit
    if (anchor) {
      const next = rows.value.findIndex(r => r.commit.id === anchor)
      if (next >= 0) offset.value += (next - index) * 52
    }
    await nextTick()
    restoreScroll()
  })
}
async function track(path: string, worktree: boolean) {
  await refresh(path, 200, worktree)
  if (!error.value) view.value = 'graph'
}
async function add(worktree: boolean) {
  if (!desktopMode) { error.value = '请在桌面版中选择本地 Git 仓库'; return }
  const path = await open({ directory: true, multiple: false, title: worktree ? '选择工作树目录' : '选择本地 Git 仓库' })
  if (alive && path) await track(path, worktree)
}
function remove(path: string) {
  const rest = paths.value.filter(p => p !== path)
  const changed = path === current.value
  config.value = { ...config.value, paths: rest, worktrees: worktrees.value.filter(p => p !== path), current: changed ? rest[0] ?? '' : current.value }
  error.value = ''
  if (changed) {
    repo.value = undefined
    query.value = ''
    offset.value = 0
    count = 200
    if (rest.length) void refresh(rest[0])
  }
}
function detail(commit: Commit) {
  void run(async () => {
    selected.value = commit
    view.value = 'detail'
    summary.value = undefined
    summary.value = await invoke<Record<string, string>>('git_read', { path: current.value, count, revision: commit.id })
  })
}
async function copy(text: string) {
  try { await clipboardWrite(text); emit('notify', '已复制') }
  catch { emit('notify', '复制失败') }
}
function restoreScroll() {
  if (!list.value?.clientHeight) return
  list.value.scrollTop = offset.value
  offset.value = list.value.scrollTop
}
watch([() => props.visible, view], restoreScroll, { flush: 'post' })
const syncMinutes = computed(() => config.value?.syncMinutes ?? 20)
const syncing = ref(false)
const syncStatus = ref<Record<string, string>>({})
function changeInterval(event: Event) {
  const input = event.target as HTMLInputElement
  const minutes = input.valueAsNumber
  if (!Number.isInteger(minutes) || minutes < 0 || minutes > 1440) {
    input.value = String(syncMinutes.value)
    emit('notify', '请输入 0 到 1440 的整数')
    return
  }
  config.value = { paths: paths.value, current: current.value, ...config.value, syncMinutes: minutes }
}
async function syncMain() {
  if (!desktopMode || syncing.value || !paths.value.length) return
  syncing.value = true
  const targets = [...paths.value]
  try {
    const results = await invoke<Record<string, string>>('git_sync_main', { paths: targets })
    if (!alive) return
    const time = new Date().toLocaleTimeString()
    syncStatus.value = Object.fromEntries(targets.map(p => [p, results[p] || time + ' 已同步']))
    if (results[current.value] === '' && props.visible && props.workspaceVisible && view.value !== 'detail') await refresh()
  } catch {
    syncStatus.value = Object.fromEntries(targets.map(p => [p, '同步任务失败']))
  } finally {
    syncing.value = false
  }
}
watch([syncMinutes, () => paths.value.length > 0], ([minutes, enabled], _, cleanup) => {
  if (!desktopMode || !enabled || !Number.isInteger(minutes) || minutes < 1 || minutes > 1440) return
  const id = window.setInterval(syncMain, minutes * 60000)
  cleanup(() => clearInterval(id))
}, { immediate: true })

watch(() => props.visible, visible => {
  clearInterval(timer)
  if (!visible || !desktopMode) return
  if (view.value !== 'settings') void refresh()
  timer = window.setInterval(() => {
    if (props.workspaceVisible && view.value !== 'settings') void refresh()
  }, 5 * 60 * 1000)
}, { immediate: true })
onUnmounted(() => { alive = false; clearInterval(timer) })
</script>

<template>
  <section class="pane git" aria-label="Git 仓库" @keydown.esc="view==='detail' && !busy && returnToGraph()">
    <div class="bar">
      <template v-if="view === 'graph'">
        <select :value="current" :disabled="busy" aria-label="切换仓库" :title="current" @change="switchRepo">
          <option v-for="p in paths" :key="p" :value="p">{{ isTree(p) ? '工作树 · ' : '' }}{{ paths.filter(q => name(q) === name(p)).length > 1 ? p : name(p) }}</option>
        </select>
        <button title="仓库设置" :disabled="busy" @click="view = 'settings'; error = ''"><Settings :size="16"/></button>
      </template>
      <template v-else>
        <button v-if="current" ref="back" title="返回泳道图" :disabled="busy" @click="returnToGraph"><ArrowLeft :size="16"/>返回泳道图</button>
        <strong>{{ view === 'settings' ? '仓库设置' : view === 'trees' ? '工作树' : view === 'refs' ? '分支与标签' : selected?.id === working ? '本地更改' : '提交详情' }}</strong>
      </template>
      <button v-if="current && view !== 'settings'" title="刷新本地记录" :disabled="busy" @click="refresh()"><RefreshCw :size="15"/></button>
    </div>
    <div v-if="error || (busy && (!repo || (view === 'detail' && !summary)))" role="status">{{ error || '正在读取本地仓库…' }}</div>
    <div v-if="view === 'settings'" class="scroll">
      <div class="card sync">
        <label class="bar">自动同步 origin/main
          <input type="number" min="0" max="1440" step="1" :value="syncMinutes" @change="changeInterval"> 分钟
        </label>
        <small>0 表示关闭。后台同步全部已添加仓库，同一仓库只抓取一次。不会合并或改动工作树。</small>
        <button :disabled="syncing || !paths.length || !desktopMode" @click="syncMain">{{ syncing ? '正在同步…' : '立即同步' }}</button>
      </div>
      <p>仓库显示全部分支。工作树只显示当前检出版本和 main 的历史。移除追踪会保留磁盘文件。</p>
      <div class="bar">
        <button class="add" :disabled="busy" @click="add(false)"><FolderPlus :size="16"/> 添加仓库</button>
        <button class="add" :disabled="busy" @click="add(true)"><FolderPlus :size="16"/> 追踪工作树</button>
      </div>
      <div v-for="p in paths" :key="p" class="bar card">
        <button class="grow" :disabled="busy" @click="p === current && repo ? view = 'graph' : refresh(p, 200)">
          <b>{{ isTree(p) ? '工作树' : '仓库' }} · {{ name(p) }} {{ p === current ? ' · 当前' : '' }}</b><small>{{ p }}</small>
          <small v-if="syncStatus[p]">{{ syncStatus[p] }}</small>
        </button>
        <button :disabled="busy" @click="track(p, !isTree(p))">{{ isTree(p) ? '仓库全览' : '追踪工作树' }}</button>
        <button :title="'移除 ' + name(p)" :disabled="busy" @click="remove(p)"><X :size="15"/></button>
      </div>
    </div>
    <div v-if="view === 'refs'" class="scroll">
      <small>仅列出已加载历史中的引用，远程分支以本地记录为准。</small>
      <button v-for="r in references" :key="r.index + r.kind + r.label" class="card reference" @click="locate(r.index)">
        <small>{{ r.kind }}</small><b class="grow cut" :title="r.label">{{ r.label }}</b>{{ r.id.slice(0,7) }}
      </button>
    </div>
    <div v-if="view === 'trees'" class="scroll">
      <div v-for="t in trees" :key="t.path" class="card">
        <b>{{ t.branch ?? '分离 HEAD' }}</b> · {{ t.head?.slice(0, 8) }}
        <small>{{ t.path }}</small>
        <div class="bar">
          <button :disabled="busy" @click="track(t.path, true)">{{ isTree(t.path) ? '查看工作树' : '追踪工作树' }}</button>
          <button @click="copy(t.path)">复制路径</button>
        </div>
      </div>
    </div>
    <GitDetail v-if="view === 'detail' && selected && repo && summary" :commit="selected" :repo="repo" :summary="summary" @copy="copy" />
    <div v-show="view === 'graph' && repo" class="graph">
      <div class="bar summary">
        <button class="grow reference" title="分支与标签" @click="view = 'refs'">
          <GitBranch :size="14"/><b class="grow cut">{{ repo?.branch === '(detached)' ? '分离 HEAD' : repo?.branch }}</b> ▾
        </button>
        <span title="基于本地上游记录，仅自动同步 origin/main">{{ repo?.tracking.replace('+','↑').replace('-','↓') }}</span>
        <button @click="view = 'trees'">{{ trees.length }} 工作树</button>
      </div>
      <div v-if="isTree(current)" class="comparison">
        <template v-if="repo?.main">
          <b :title="repo.main.id">{{ repo.main.label }} · {{ repo.main.id.slice(0, 8) }}</b>
          <span v-if="repo.main.ahead != null">当前领先 {{ repo.main.ahead }} · 落后 {{ repo.main.behind }}</span>
          <span v-else>暂无法比较</span>
        </template>
        <span v-else>本地未找到 main 或 origin/main</span>
      </div>
      <div class="bar">
        <input v-model="query" type="search" placeholder="搜索已加载的提交、作者、分支或标签" @keydown.enter="findNext">
        <button v-if="query" @click="findNext">{{ matches.length }} 项 ↓</button>
        <button v-else @click="locateHead">HEAD</button>
      </div>
      <div ref="list" class="scroll git-history" @scroll="list?.clientHeight && (offset = list.scrollTop)">
        <p v-if="!rows.length">仓库暂无提交或更改</p>
        <div :style="{ height: rows.length * 52 + 'px' }">
          <div :style="{ transform: 'translateY(' + start * 52 + 'px)' }">
            <button v-for="({commit:c,paths:lines,width,cx,color,marker},i) in rows.slice(start,start+60)" :key="c.id"
              class="row" :class="{ hit: matches.includes(start+i) }" :disabled="busy" :data-commit="c.id" @click="detail(c)">
              <svg :width="width" height="52" :viewBox="'0 0 '+width+' 52'" preserveAspectRatio="none" aria-hidden="true">
                <path v-for="(line,j) in lines" :key="j" :d="line.d" :stroke="line.color" fill="none" stroke-width="2" :stroke-dasharray="c.id === working ? '3 2' : undefined"/>
                <circle :cx="cx" cy="26" r="4" :fill="c.id === working ? 'var(--panel-solid)' : color" :stroke="color"/>
                <circle v-if="c.id === repo?.head || c.parents.length > 1" :cx="cx" cy="26" r="7" fill="none" :stroke="color"/>
              </svg>
              <span class="grow">
                <span class="cut" :title="c.title">{{ c.title }}</span>
                <small v-if="marker.badges.length" class="badges" :title="marker.title + '\n' + c.id.slice(0,7) + ' · ' + c.author + ' ' + c.date">
                  <span v-for="b in marker.badges.slice(0,2)" :key="b.kind + b.label" class="badge"
                    :class="{ current: b.current, remote: b.kind === '远程' }">
                    <Check v-if="b.current" :size="12" :stroke-width="3"/>
                    <Cloud v-else-if="b.kind === '远程'" :size="12"/>
                    <Tag v-else-if="b.kind === '标签'" :size="11"/>
                    <GitBranch v-else :size="11"/>
                    <span class="cut">{{ b.label }}</span>
                    <Cloud v-if="b.origin" :size="12"/>
                    <i v-if="b.paths.length > (b.current ? 1 : 0)" class="tree-dot"/>
                  </span>
                  <span v-if="marker.badges.length > 2">+{{ marker.badges.length - 2 }}</span>
                  <span v-else class="hash">{{ c.id.slice(0,7) }}</span>
                </small>
                <small v-else class="cut" :title="c.author + ' ' + c.date">
                  {{ c.id === working ? '' : c.id.slice(0,7) }} · {{ c.author }} {{ c.date }}
                </small>
              </span>
            </button>
          </div>
        </div>
        <button v-if="repo?.more && count < 5000" class="add" :disabled="busy" @click="refresh(current, count + 200)">加载更早的 200 条提交</button>
        <p v-else-if="repo?.more">已显示最近 5000 条提交</p>
      </div>
    </div>
  </section>
</template>
<style scoped>
.git,.graph { display:flex;flex-direction:column;gap:7px;min-height:0;min-width:0;font-size:13px;color:var(--text-primary);overflow-wrap:anywhere }
.git { padding:8px 12px }
.graph,.scroll { flex:1 }
.scroll { min-height:0;overflow:auto }
.bar,button { display:flex;align-items:center;gap:6px }
button,select,input { font:inherit;color:inherit;background:var(--surface-input);padding:7px;border:1px solid var(--border-subtle);border-radius:9px }
button { cursor:pointer;justify-content:center;white-space:nowrap }
button:hover,.hit { background:var(--surface-pill-hover) }
.grow,select,input { flex:1;min-width:0 }
button.grow { display:block;text-align:left;white-space:normal }
button.reference { display:flex;text-align:left }
.card,.add { width:100%;margin:7px 0;background:var(--surface-card);padding:9px;border-radius:11px }
.add { background:var(--accent-fill);color:var(--accent-primary-fg);font-weight:600 }
.sync button { margin-top:6px;background:var(--surface-input) }
.comparison { display:flex;flex-wrap:wrap;justify-content:space-between;gap:4px;padding:7px;background:var(--accent-soft);border-radius:9px;font-size:12px }
.summary { padding-left:5px }
.summary button,.card button,.row { background:transparent;border:none }
.row { width:100%;height:52px;padding:0 5px;text-align:left;gap:4px }
.row:hover,.hit,.card button:hover { background:var(--surface-pill) }
svg { flex:none }
.row > svg { max-width:42% }
small,.cut { display:block }
small { color:var(--text-muted);margin-top:3px;font-size:11px }
.cut { overflow:hidden;text-overflow:ellipsis;white-space:nowrap }
.badges,.badge { display:flex;align-items:center;gap:4px }
.badge { min-width:0;gap:3px;padding:1px 5px;border:1px solid var(--border-subtle);border-radius:5px;background:var(--surface-pill);color:var(--text-primary);font-weight:600;line-height:15px }
.badge.remote { color:var(--text-muted);font-weight:500 }
.badge.current { background:#13784c;color:white;border-color:transparent }
.tree-dot { flex:none;width:6px;height:6px;border-radius:50%;background:#ffca28;box-shadow:0 0 0 1px #80570066 }
.hash { margin-left:auto }
</style>
