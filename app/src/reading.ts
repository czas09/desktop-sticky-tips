import { onBeforeUnmount, ref, watch } from 'vue'

export const agents = ['Codex', 'Antigravity'] as const
export type Agent = typeof agents[number]
export interface Session {
  agent: Agent
  id: string
  text: string
  start?: number
  end?: number
  top?: number
}
export interface Draft {
  key: string
  title: string
  group: string
  tags: string
  updated: number
  sessions: Session[]
}
export interface Notebook {
  drafts: Draft[]
  editing: string
  expanded: number
  offset: number
}

export function tags(value: string) {
  return [...new Set(value.split(/[\s,，、#]+/).filter(Boolean))]
}

type Position = Pick<Session, 'start' | 'end' | 'top'>
type View = Omit<Notebook, 'drafts'> & { positions: Position[], resume: boolean }
export interface ReadingStore {
  load(): Promise<{ drafts: Draft[], view?: View | null }>
  write(changes: { key: string, draft?: Draft }[], view: View): Promise<void>
}

export const browserKey = 'sticky-tips.reading.v1'
export function browserReadingStore(key = browserKey, examples?: () => Notebook): ReadingStore {
  // 浏览器预览与离线设计稿分别存储。兼容初版设计稿的扁平结构。
  function read() {
    const text = localStorage.getItem(key)
    if (!text) return { drafts:examples?.().drafts ?? [], view:null }
    const data = JSON.parse(text)
    return { drafts:data.drafts as Draft[], view:data.view ?? data }
  }
  return {
    async load() { return read() },
    async write(changes, view) {
      const rows = new Map(read().drafts.map(d => [d.key,d]))
      for (const {key, draft} of changes) {
        if (draft) rows.set(key,draft)
        else rows.delete(key)
      }
      localStorage.setItem(key, JSON.stringify({drafts:[...rows.values()], view}))
    }
  }
}

export function useNotebook(store: ReadingStore, active: () => boolean) {
  const book = ref<Notebook>({drafts:[], editing:'', expanded:0, offset:0})
  const status = ref<'loading' | 'loadError' | 'saved' | 'saving' | 'error'>('loading')
  let timer = 0
  let dirty = false
  const keys = new Set<string>()
  let writing: Promise<boolean> | undefined

  async function load() {
    status.value = 'loading'
    try {
      const { drafts, view } = await store.load()
      const draft = drafts.find(d => d.key === view?.editing)
      if (draft && view) {
        draft.sessions.forEach((s,i) => {
          const pos = view.positions?.[i]
          if (pos) Object.assign(s,{start:pos.start,end:pos.end,top:pos.top})
        })
        book.value = {drafts, editing:draft.key, expanded:view.expanded, offset:view.offset}
      } else book.value.drafts = drafts
      status.value = 'saved'
      if (draft && active() !== view?.resume) queue()
    } catch { status.value = 'loadError' }
  }
  function queue(key?: string) {
    if (status.value === 'loading' || status.value === 'loadError') return
    dirty = true
    if (key) {
      keys.add(key)
      if (status.value !== 'error') status.value = 'saving'
    }
    clearTimeout(timer)
    timer = window.setTimeout(save, 250)
  }

  // 写入期间仍可编辑。失败时保留待写键，重试时重新取得最新正文和删除状态。
  async function drain() {
    while (dirty) {
      dirty = false
      const {drafts, editing, expanded, offset} = book.value
      const positions = drafts.find(d => d.key === editing)?.sessions.map(
        ({start,end,top}) => ({start,end,top})) ?? []
      const changes = [...keys].map(key => {
        const d = drafts.find(row => row.key === key)
        const draft = d && {...d, sessions:d.sessions.map(({agent,id,text}) => ({agent,id,text}))}
        return {key, draft}
      })
      keys.clear()
      try {
        await store.write(changes, {editing, expanded, offset, positions, resume:!!editing && active()})
      } catch {
        for (const {key} of changes) keys.add(key)
        dirty = true
        status.value = 'error'
        return false
      }
    }
    status.value = 'saved'
    return true
  }
  async function save(): Promise<boolean> {
    clearTimeout(timer)
    if (writing) return writing
    if (!dirty) return true
    writing = drain().finally(() => { writing = undefined })
    return writing
  }
  watch(active, () => {
    if (book.value.editing) queue()
  })
  function flush() { void save() }
  window.addEventListener('pagehide', flush)
  window.addEventListener('blur', flush)
  onBeforeUnmount(() => {
    clearTimeout(timer)
    window.removeEventListener('pagehide', flush)
    window.removeEventListener('blur', flush)
  })
  return { book, status, load, queue, save }
}
