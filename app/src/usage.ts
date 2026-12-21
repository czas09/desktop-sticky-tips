import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch, type Ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { desktopMode } from './native'

export interface Sum {
  counts: number[], tokens: number, cost: number, count: number, hit: number | null, missing: number, unknown?: number
}
export interface Row {
  id: string, source: string, channel: string, at: number, models: string[], sum: Sum, dateLabel?: string, time?: string
}
export interface Call {
  model: string, counts: number[], prices: (number | null)[], parts: (number | null)[], cost: number | null,
  above: number, at?: number, basis?: string, unknown?: boolean, reasoning?: number, priced_as?: string
}
export interface Query {
  period: string, source?: string, model?: string, sort: string, cursor?: number, revision?: number
}
interface Status {
  failed: number[], found: boolean[], as_of: number, invalid: number, pending: number, unsupported: number
}
export interface Snapshot {
  revision: number, status?: Status, price_version: string, summary: Sum, sources: Record<string, Sum>,
  models: Record<string, Sum>, sessions: Row[], count: number, next: number | null
}
export interface Detail { row: Row, calls: Call[], next: number | null }
export interface Preview {
  snapshot: (q: Query) => Snapshot, session: (q: Query, id: string) => Detail | null
}
interface Progress { revision: number, running: boolean, error: boolean, done: number, total: number }

export const number = (n: number) => n.toLocaleString('en-US')
export const money = (nano: number) => nano > 0 && nano < 1e6 ? '< $0.001' : '$' + (nano / 1e9).toFixed(3)
export function estimate(t: Sum, labelMissing = true) {
  if (!t.count || t.count === t.missing) return '—'
  return (t.missing && labelMissing ? '已估 ' : '') + money(t.cost)
}
export const kinds = ['普通输入', '缓存读取', '缓存写入', '输出']
export const time = (at: number) => new Date(at).toTimeString().slice(0, 5)
export function dateLabel(row: Row) {
  if (row.dateLabel) return row.dateLabel
  const d = new Date(row.at)
  const now = new Date()
  if (now.toDateString() === d.toDateString()) return '今天'
  now.setDate(now.getDate() - 1)
  if (now.toDateString() === d.toDateString()) return '昨天'
  return d.toLocaleDateString('zh-CN')
}
export function label(row: Row) {
  return row.source + (['CLI','Insiders'].includes(row.channel) ? ' ' + row.channel : '') + ' · ' + row.id.slice(0,8)
}

export function useUsage(props: { visible: boolean, preview?: Preview }, query: Ref<Query>, selected: Ref<string>) {
  const snapshot = shallowRef<Snapshot>()
  const detail = shallowRef<Detail>()
  const error = ref('')
  const loading = ref(false)
  const refreshing = ref(false)
  const refreshed = ref(false)
  const progress = ref('')
  const shown = ref(true)
  let request = 0
  let loadedQuery: Query | undefined
  let interval: number | undefined
  let timer: number | undefined
  const paused = ref(false)
  const active = computed(() => props.visible && shown.value && !paused.value)
  watch(() => props.visible, visible => { if (!visible) paused.value = false })
  const unlisten: (() => void)[] = []
  const failure = '读取用量失败，已保留上次结果。'

  // 分页和详情共用一次发布的版本，过期时从首页重新取到原来的页数。
  async function load(more = false): Promise<void> {
    if (!active.value || (!desktopMode && !props.preview)) return
    const token = ++request
    const q = query.value
    const id = selected.value
    const target = (loadedQuery === q ? snapshot.value?.sessions.length ?? 0 : 0) + (more && !id ? 30 : 0)
    const calls = (detail.value?.calls.length ?? 0) + (more && id ? 30 : 0)
    loading.value = true
    try {
      const get = (query: Query) => props.preview?.snapshot(query) ?? invoke<Snapshot>('usage_snapshot', { query })
      const page = await get(q)
      const version = { ...q, revision: page.revision }
      while (page.next != null && page.sessions.length < target && token === request) {
        const next = await get({ ...version, cursor: page.next })
        page.sessions.push(...next.sessions)
        page.next = next.next
      }
      let session: Detail | null = null
      if (id && token === request) {
        const read = (query: Query) => props.preview ? props.preview.session(query, id)
          : invoke<Detail | null>('usage_session', { sessionKey: id, query })
        session = await read(version)
        while (session?.next != null && session.calls.length < calls && token === request) {
          const next = await read({ ...version, cursor: session.next })
          if (!next) break
          session.calls.push(...next.calls)
          session.next = next.next
        }
      }
      if (token !== request) return
      loadedQuery = q
      snapshot.value = page
      detail.value = session ?? undefined
      if (id && !session) selected.value = ''
    } catch (e) {
      if (token !== request) return
      if (e === 'stale') return void load()
      error.value = failure
    } finally {
      if (token === request) loading.value = false
    }
  }
  function complete() {
    refreshed.value = true
    window.clearTimeout(timer)
    timer = window.setTimeout(() => { refreshed.value = false }, 1400)
  }
  async function refresh(mode: 'changed' | 'rebuild' = 'changed') {
    if (!desktopMode || !active.value || refreshing.value) return
    refreshing.value = true
    refreshed.value = false
    error.value = ''
    try { await invoke('usage_refresh', { mode }) }
    catch { refreshing.value = false; error.value = failure }
  }
  let generation = 0
  async function activate() {
    const current = ++generation
    window.clearInterval(interval)
    if (!active.value) {
      request++
      progress.value = ''
      loading.value = refreshing.value = false
      if (desktopMode) await invoke('usage_active', { active: false })
      return
    }
    if (desktopMode) {
      const visible = await invoke<boolean>('usage_active', { active: true })
      if (current !== generation) return
      if (!visible) { shown.value = false; return }
      interval = window.setInterval(() => void refresh(), 60000)
      void refresh()
    }
    void load()
  }
  watch([query, () => props.preview], () => {
    void load()
  })
  watch(selected, id => {
    if (!id) detail.value = undefined
    void load()
  })
  watch(active, activate)
  onMounted(async () => {
    if (desktopMode) {
      unlisten.push(await listen<boolean>('usage-visibility', e => { shown.value = e.payload }))
      unlisten.push(await listen<Progress>('usage-updated', ({ payload: p }) => {
        if (!active.value) return
        refreshing.value = p.running
        progress.value = p.running && p.total ? '正在索引 ' + p.done + ' / ' + p.total : ''
        if (p.error) error.value = failure
        else if (!p.running) complete()
        if (p.revision !== snapshot.value?.revision || !p.running) void load()
      }))
    }
    if (active.value) void activate()
  })
  onBeforeUnmount(() => {
    window.clearInterval(interval)
    window.clearTimeout(timer)
    unlisten.forEach(fn => fn())
  })
  async function clear() {
    paused.value = true
    request++
    try { await invoke('usage_clear_cache') }
    catch (e) { paused.value = false; throw e }
    snapshot.value = detail.value = undefined
    selected.value = ''
  }
  return { resume: () => { paused.value = false }, snapshot, detail, error, loading, refreshing, refreshed, progress, load, refresh, clear, complete }
}
