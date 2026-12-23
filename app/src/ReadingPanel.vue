<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { ArrowLeft, Check, ChevronDown, ChevronRight, Copy, Folder, Link2, MessageSquareText,
  Pencil, Plus, Search, Tag, Trash2, X } from 'lucide-vue-next'
import { agents, tags, useNotebook, type Agent, type Draft, type Body, type ReadingStore } from './reading'
import './reading.css'

const props = defineProps<{ active: boolean, visible: boolean, store: () => ReadingStore }>()
const emit = defineEmits<{ collapse:[], copy:[value:string], notify:[message:string, undo?:()=>void] }>()
const { book, status, load, queue, save } = useNotebook(props.store(), () => props.active)
const search = ref<HTMLInputElement>()
const title = ref<HTMLInputElement>()
let lastField: 'body' | 'title' = 'body'
const current = computed(() => book.value.drafts.find(d => d.key === book.value.editing))
const sections = computed(() => {
  const draft = current.value
  if (!draft) return []
  return [
    {index:'note' as const, body:draft, session:null},
    ...draft.sessions.map((session,index) => ({index, body:session, session}))
  ]
})
defineExpose({ save, status, focusSearch: () => search.value?.focus(), editing: computed(() => !!current.value) })
const query = ref('')
const filter = ref<Agent | ''>('')
const folded = ref(new Set<string>())
const list = ref<HTMLElement>()
const drawers = ref<HTMLElement>()
const groups = computed(() => [...new Set(book.value.drafts.map(d => d.group.trim() || '未分组'))])
const results = computed(() => {
  const term = query.value.trim().toLowerCase()
  const matches = book.value.drafts.filter(d => {
    if (filter.value && !d.sessions.some(s => s.agent === filter.value)) return false
    const contains = (value: string) => value.toLowerCase().includes(term)
    return !term || [d.title, d.group, d.tags, d.text].some(contains)
      || d.sessions.some(s => contains(s.agent) || contains(s.id) || contains(s.text))
  }).sort((a,b) => b.updated - a.updated)
  const grouped = new Map<string, Draft[]>()
  for (const d of matches) {
    const name = d.group.trim() || '未分组'
    if (!grouped.has(name)) grouped.set(name, [])
    grouped.get(name)!.push(d)
  }
  return grouped
})
const count = computed(() => [...results.value.values()].reduce((n, rows) => n + rows.length, 0))
const searching = computed(() => !!query.value.trim() || !!filter.value)
const searchFolded = ref(new Set<string>())
const collapsed = computed(() => searching.value ? searchFolded.value : folded.value)
watch([query, filter], () => searchFolded.value.clear())
function toggleGroup(group:string) {
  if (!collapsed.value.delete(group)) collapsed.value.add(group)
}
function time(value: number) {
  const date = new Date(value)
  return date.toDateString() === new Date().toDateString()
    ? date.toTimeString().slice(0,5) : (date.getMonth()+1) + ' 月 ' + date.getDate() + ' 日'
}
function preview(d: Draft) {
  return (d.text.trim() || d.sessions.find(s => s.text.trim())?.text.trim())?.slice(0,150).replace(/\n+/g, ' · ') || '还没有正文'
}
function sources(d: Draft) {
  return [...new Set(d.sessions.map(s => s.agent))].join(' · ')
}

function changed() {
  if (!current.value) return
  current.value.updated = Date.now()
  queue(current.value.key)
}
// WebView2 在聚焦后的绘制过程中可能异步滚到选区，不能把这次滚动当作阅读进度。
let restoring: HTMLTextAreaElement | undefined
function cancelRestore() { restoring = undefined }
function remember(s: Body, event: Event) {
  const field = event.target as HTMLTextAreaElement
  if (!field.clientHeight || !props.visible) return
  if (restoring === field) return
  if (s.start === field.selectionStart && s.end === field.selectionEnd && s.top === field.scrollTop) return
  s.start = field.selectionStart
  s.end = field.selectionEnd
  s.top = field.scrollTop
  queue(undefined, true)
}
function rememberOffset() {
  if (!drawers.value?.clientHeight || !props.visible) return
  if (book.value.offset === drawers.value.scrollTop) return
  book.value.offset = drawers.value.scrollTop
  queue(undefined, true)
}
function resume(reveal = false) {
  const area = drawers.value
  if (!area || !props.visible || !current.value || document.querySelector('dialog[open],.overlay')) return
  if (!reveal && document.activeElement?.matches('[role=tab]:focus-visible')) return
  const s = book.value.expanded === 'note' ? current.value : current.value.sessions[book.value.expanded]
  const field = area.querySelector('textarea')
  area.scrollTop = book.value.offset
  if (!reveal && lastField === 'title') {
    title.value?.focus({preventScroll:true})
    return
  }
  if (!s || !field) return
  // 选区可能已滚出视口。先设选区再聚焦，避免浏览器强制滚到光标。
  const top = s.top ?? 0
  const start = s.start ?? 0
  const end = s.end ?? start
  restoring = field
  if (field.selectionStart !== start || field.selectionEnd !== end) field.setSelectionRange(start, end)
  field.focus({preventScroll:true})
  field.scrollTop = top
  requestAnimationFrame(() => requestAnimationFrame(() => {
    if (restoring !== field) return
    cancelRestore()
    if (document.activeElement === field && field.selectionStart === start && field.selectionEnd === end) {
      field.scrollTop = top
    }
  }))
  if (reveal) field.closest('article')?.scrollIntoView({block:'nearest'})
}
async function openNotebook() {
  await load()
  await nextTick()
  resume()
}
onMounted(openNotebook)
watch(() => props.visible, visible => {
  if (!visible) void save()
  else nextTick(() => resume())
})
function expand(index:number | 'note') {
  lastField = 'body'
  book.value.expanded = index
  queue()
  nextTick(() => resume(true))
}
function enter(d: Draft) {
  book.value.editing = d.key
  book.value.offset = 0
  expand(d.sessions.length ? 0 : 'note')
}
function escapeEditor(event: KeyboardEvent) {
  if (event.isComposing || !current.value || link.value?.open || metadata.value?.open) return
  event.preventDefault()
  emit('collapse')
}
function back() {
  const key = book.value.editing
  book.value.editing = ''
  queue()
  void save()
  nextTick(() => {
    const previous = document.getElementById('draft-' + key)
    const target = previous || document.getElementById('new-draft')
    target?.focus({preventScroll:true})
    if (previous && list.value) {
      const row = previous.getBoundingClientRect()
      const box = list.value.getBoundingClientRect()
      if (row.top < box.top || row.bottom > box.bottom) previous.scrollIntoView({block:'nearest'})
    }
  })
}

const link = ref<HTMLDialogElement>()
const metadata = ref<HTMLDialogElement>()
const agent = ref<Agent>('Codex')
const sessionId = ref('')
const editingIndex = ref(-1)
function createDraft(group = '') {
  const draft: Draft = {
    key:crypto.randomUUID(), title:'', group, tags:'', text:'', updated:Date.now(), sessions:[]
  }
  book.value.drafts.unshift(draft)
  query.value = filter.value = ''
  folded.value.delete(group || '未分组')
  enter(draft)
  changed()
}

const duplicate = computed(() => current.value?.sessions.some((s,i) =>
  i !== editingIndex.value && s.agent === agent.value && s.id === sessionId.value.trim()))
function associate(index = -1) {
  const session = current.value?.sessions[index]
  editingIndex.value = index
  agent.value = session?.agent ?? (filter.value || 'Codex')
  sessionId.value = session?.id || ''
  link.value?.showModal()
  nextTick(() => link.value?.querySelector('input')?.select())
}
function connect() {
  const d = current.value
  const id = sessionId.value.trim()
  if (!d || !id || duplicate.value) return
  link.value?.close()
  if (editingIndex.value < 0) {
    d.sessions.push({agent:agent.value, id, text:''})
    expand(d.sessions.length - 1)
  } else {
    Object.assign(d.sessions[editingIndex.value], {agent:agent.value, id})
    expand(editingIndex.value)
  }
  changed()
}
function removeSession() {
  const d = current.value!
  const index = editingIndex.value
  if (index < 0) return
  link.value?.close()
  const [removed] = d.sessions.splice(index,1)
  expand(d.sessions.length ? Math.min(index,d.sessions.length-1) : 'note')
  changed()
  emit('notify','已移除会话和对应正文', () => {
    const existing = d.sessions.find(s => s.agent === removed.agent && s.id === removed.id)
    if (existing) {
      existing.text = [removed.text, existing.text].filter(Boolean).join('\n\n')
    } else d.sessions.splice(index,0,removed)
    if (current.value === d) expand(existing ? d.sessions.indexOf(existing) : index)
    queue(d.key)
  })
}
function removeDraft() {
  metadata.value?.close()
  const d = current.value!
  book.value.drafts.splice(book.value.drafts.indexOf(d),1)
  queue(d.key)
  back()
  emit('notify','已删除草稿', () => {
    book.value.drafts.push(d)
    queue(d.key)
  })
}
</script>

<template>
  <section class="pane reading" aria-label="阅读草稿" @keydown.esc="escapeEditor">
    <p v-if="status==='loading'" class="empty-state" role="status">正在加载草稿…</p>
    <p v-else-if="status==='loadError'" class="empty-state" role="alert">无法读取草稿。<button class="link-btn" @click="openNotebook">重试</button></p>
    <div v-else v-show="!current" class="pane library">
      <div class="widget-toolbar">
        <div class="input-row">
          <label class="input-box"><Search :size="16"/>
            <input ref="search" v-model="query" type="search" aria-label="搜索草稿" placeholder="搜索标题、正文、标签或会话 ID">
          </label>
          <button id="new-draft" class="btn-primary" @click="createDraft()"><Plus :size="16"/>新建</button>
        </div>
        <div class="filters">
          <button v-for="source in (['', ...agents] as const)" :key="source" :aria-pressed="filter===source" @click="filter=source">
            {{ source || '全部' }}
          </button>
          <span>共 {{ count }} 篇</span>
        </div>
      </div>
      <div ref="list" class="widget-body">
        <section v-for="[group,rows] in results" :key="group" class="category">
          <h2>
            <button :aria-expanded="!collapsed.has(group)" @click="toggleGroup(group)">
              <ChevronDown :size="15"/>{{ group }} <small>{{ rows.length }}</small>
            </button>
            <button :aria-label="'在'+group+'新建'" @click="createDraft(group)"><Plus :size="15"/></button>
          </h2>
          <div v-show="!collapsed.has(group)" class="card-list">
            <button v-for="d in rows" :id="'draft-'+d.key" :key="d.key" class="draft-card" @click="enter(d)">
              <span class="line"><strong>{{ d.title.trim() || '未命名草稿' }}</strong><time>{{ time(d.updated) }}</time></span>
              <span class="excerpt">{{ preview(d) }}</span>
              <span class="line foot">
                <MessageSquareText v-if="d.sessions.length" :size="14"/>{{ sources(d) || '未关联会话' }}<span v-if="d.sessions.length>1">({{ d.sessions.length }})</span>
                <span class="labels">{{ tags(d.tags).map(t => '#'+t).join('  ') }}</span>
              </span>
            </button>
          </div>
        </section>
        <p v-if="!results.size" class="empty-state">
          <template v-if="searching">没有匹配的草稿。<button class="link-btn" @click="query=filter=''">清除筛选</button></template>
          <template v-else>还没有阅读草稿，点「新建」开始写笔记。</template>
        </p>
      </div>
      <footer class="widget-footer" v-if="status!=='error'">点击卡片继续写<span class="footer-separator"></span>草稿自动保存在本机</footer>
    </div>

    <template v-if="current">
      <div class="edit-head">
        <div class="line">
          <button class="icon-btn" aria-label="返回草稿列表" title="返回列表" @click="back"><ArrowLeft :size="18"/></button>
          <input ref="title" v-model="current.title" @focus="lastField='title'" class="draft-title" aria-label="标题" placeholder="未命名草稿" @input="changed">
        </div>
        <div class="line">
          <button class="details" aria-label="编辑分组和标签" @click="metadata?.showModal()">
            <Folder :size="14"/><span>{{ current.group.trim() || '未分组' }}</span>
            <Tag :size="13"/><span>{{ tags(current.tags).join(' · ') || '加标签' }}</span><Pencil :size="12"/>
          </button>
          <button class="add-session" @click="associate()"><Plus :size="15"/>关联会话</button>
        </div>
      </div>
      <div ref="drawers" class="sessions" @scroll="rememberOffset">
        <article v-for="{ index, body, session } in sections" :key="session ? session.agent + session.id : 'note'"
          :class="{expanded:book.expanded===index}">
          <div v-if="current.sessions.length" class="session-head">
            <button class="summary" :aria-expanded="book.expanded===index" :title="session?.id"
              @click="expand(book.expanded===index ? -1 : index)">
              <ChevronDown v-if="book.expanded===index" :size="16"/><ChevronRight v-else :size="16"/>
              <b>{{ session?.agent ?? '笔记正文' }}</b>
              <code v-if="session">{{ session.id.length>16 ? session.id.slice(0,7)+'…'+session.id.slice(-5) : session.id }}</code>
              <small v-if="book.expanded!==index">{{ body.text.length }} 字</small>
            </button>
            <template v-if="session">
              <button class="icon-btn" title="复制会话 ID" aria-label="复制会话 ID" @click="emit('copy',session.id)"><Copy :size="14"/></button>
              <button class="icon-btn" title="编辑关联会话" aria-label="编辑关联会话" @click="associate(index)"><Pencil :size="14"/></button>
            </template>
          </div>
          <label v-else class="note-label" for="reading-note">笔记正文</label>
          <textarea v-if="book.expanded===index" :id="session ? undefined : 'reading-note'" @focus="lastField='body'"
            v-model="body.text" :aria-label="session ? session.agent+' 正文' : '笔记正文'" spellcheck="false"
            :placeholder="session ? '粘贴会话片段，或写下阅读时的想法…' : '写下阅读时的想法…'"
            @input="cancelRestore(); changed(); remember(body,$event)"
            @keydown="cancelRestore" @pointerdown="cancelRestore" @wheel.passive="cancelRestore"
            @select="remember(body,$event)" @selectionchange="remember(body,$event)" @scroll="remember(body,$event)" @blur="remember(body,$event)"/>
        </article>
      </div>
      <footer v-if="status!=='error'" class="save-state">
        <span role="status"><Check v-if="status==='saved'" :size="14"/>{{ status==='saved' ? '已自动保存' : '保存中…' }}</span>
        <span>{{ current.sessions.length }} 个会话 · 共 {{ current.sessions.reduce((n,s) => n+s.text.length,current.text.length) }} 字</span>
      </footer>
    </template>
    <div v-if="status==='error'" class="save-state form-error" role="alert">本地保存失败，请先复制正文备份<button class="link-btn" @click="save">重试</button></div>

    <dialog ref="link" class="panel-menu" aria-labelledby="session-heading">
      <form @submit.prevent="connect">
        <header class="drawer-header">
          <h2 id="session-heading">{{ editingIndex>=0 ? '编辑关联会话' : '关联会话' }}</h2>
          <button type="button" class="icon-btn" aria-label="关闭" @click="link?.close()"><X :size="16"/></button>
        </header>
        <div class="sources">
          <button v-for="source in agents" :key="source" type="button" :aria-pressed="agent===source" @click="agent=source">
            <Check v-if="agent===source" :size="14"/>{{ source }}
          </button>
        </div>
        <label class="field">会话 ID
          <input v-model="sessionId" spellcheck="false" :placeholder="'粘贴 '+agent+' 会话 ID'">
        </label>
        <p v-if="duplicate" class="form-error" role="alert">这篇草稿已关联该会话。</p>
        <p v-else class="hint">只保存会话 ID 和你写的正文，不会读取会话内容。</p>
        <div class="drawer-actions">
          <button v-if="editingIndex>=0" type="button" class="remove" @click="removeSession"><Trash2 :size="14"/>移除会话</button>
          <button class="secondary-btn" type="button" @click="link?.close()">取消</button>
          <button class="btn-primary" :disabled="!sessionId.trim() || duplicate"><Link2 :size="15"/>{{ editingIndex>=0 ? '更新关联' : '添加会话' }}</button>
        </div>
      </form>
    </dialog>
    <dialog ref="metadata" class="panel-menu" aria-label="分组和标签" @close="save">
      <template v-if="current">
        <header class="drawer-header"><h2>分组和标签</h2><button class="icon-btn" aria-label="关闭" @click="metadata?.close()"><X :size="16"/></button></header>
        <label class="field">分组<input v-model="current.group" list="groups" placeholder="选择或输入新分组" @input="changed"></label>
        <datalist id="groups"><option v-for="group in groups" :key="group">{{ group }}</option></datalist>
        <label class="field">标签<input v-model="current.tags" placeholder="用空格或逗号分隔" @input="changed" @keydown.enter="!$event.isComposing && metadata?.close()"></label>
        <div class="drawer-actions">
          <button class="remove" @click="removeDraft"><Trash2 :size="14"/>删除草稿</button>
          <button class="btn-primary" @click="metadata?.close()">完成</button>
        </div>
      </template>
    </dialog>
  </section>
</template>
