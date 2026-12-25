import { onBeforeUnmount, ref, shallowRef, watch, type Ref } from 'vue'
import { Channel, invoke } from '@tauri-apps/api/core'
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
interface Progress { done: number, total: number }

export const number = (n: number) => n.toLocaleString('en-US')
export const money = (nano: number) => nano > 0 && nano < 1e6 ? '< $0.001' : '$' + (nano / 1e9).toFixed(3)
export function estimate(t: Sum, labelMissing = true) {
  if (!t.count || t.count === t.missing) return '—'
  return (t.missing && labelMissing ? '已估 ' : '') + money(t.cost)
}
export const kinds = ['普通输入', '缓存读取', '缓存写入', '输出']
export const time = (at: number) => new Date(at).toTimeString().slice(0, 5)
export function dateLabel(row: Row, asOf?: number) {
  if (row.dateLabel) return row.dateLabel
  const d = new Date(row.at)
  const now = new Date(asOf ?? Date.now())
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
  let request = 0
  let loadedQuery: Query | undefined
  let timer: number | undefined
  let restored = false
  const failure = () => snapshot.value ? '读取用量失败，已保留上次结果。' : '读取用量失败，请再次刷新。'

  // 重启后仅恢复本机索引缓存，不自动扫描原始会话目录。
  async function restore() {
    if (restored || !desktopMode || props.preview || snapshot.value || refreshing.value) return
    restored = true
    const token = ++request
    const q = query.value
    try {
      const page = await invoke<Snapshot>('usage_snapshot', { query: q })
      if (token !== request || snapshot.value) return
      if (page.status?.as_of || page.count) {
        loadedQuery = q
        snapshot.value = page
      }
    } catch {
      // 缓存恢复失败时保持未读取状态，用户仍可手动刷新。
    }
  }

  // 分页和详情共用一次发布的版本，过期时从首页重新取到原来的页数。
  async function load(more = false, afterRefresh = false): Promise<void> {
    if (!snapshot.value && !afterRefresh) return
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
      if (e === 'stale') return load(false, afterRefresh)
      error.value = failure()
    } finally {
      if (token === request) loading.value = false
    }
  }
  function complete() {
    refreshed.value = true
    window.clearTimeout(timer)
    timer = window.setTimeout(() => { refreshed.value = false }, 1400)
  }
  async function refresh(rebuild = false) {
    if (refreshing.value || !props.visible || (!desktopMode && !props.preview)) return
    refreshing.value = true
    refreshed.value = false
    error.value = ''
    try {
      if (props.preview) {
        await new Promise(resolve => window.setTimeout(resolve, 450))
      } else {
        const channel = new Channel<Progress>(({ done, total }) => {
          progress.value = total ? '正在索引 ' + done + ' / ' + total : '正在检查本机会话…'
        })
        await invoke('usage_refresh', { mode: rebuild ? 'rebuild' : 'changed', progress: channel })
      }
      await load(false, true)
      if (!error.value && !snapshot.value?.status?.failed.some(Boolean)) complete()
    } catch {
      error.value = failure()
    } finally {
      refreshing.value = false
      progress.value = ''
    }
  }
  // 切页和窗口显隐均不触发扫描。首次打开时仅读取已保存的本机索引缓存。
  watch(() => props.visible, visible => {
    if (visible) void restore()
  }, { immediate: true })
  watch([query, () => props.preview], () => { void load() })
  watch(selected, id => {
    if (!id) detail.value = undefined
    void load()
  })
  onBeforeUnmount(() => window.clearTimeout(timer))
  async function clear() {
    await invoke('usage_clear_cache')
    request++
    loading.value = refreshed.value = false
    snapshot.value = undefined
    detail.value = undefined
    loadedQuery = undefined
    error.value = selected.value = ''
  }
  return { snapshot, detail, error, loading, refreshing, refreshed, progress, load, refresh, clear }
}
