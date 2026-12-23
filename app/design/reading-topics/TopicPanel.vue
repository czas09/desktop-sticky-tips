<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { ArrowLeft, BookOpen, Check, ChevronDown, ChevronRight, Copy, FileText, Folder, Link2,
  Link2Off, MessageSquareText, Pencil, Plus, Search, Tag, Trash2, X } from 'lucide-vue-next'
import { useLibrary, type Topic, type Session, type Draft } from './model'
import '../../src/reading.css'
import './topics.css'

const props = defineProps<{visible:boolean}>()
const emit = defineEmits<{notify:[text:string,undo?:()=>void], copy:[value:string], collapse:[]}>()
const {data, status, queue, save} = useLibrary()
const topic = computed(() => data.value.topics.find(t => t.key === data.value.topic))
const draft = computed(() => topic.value?.drafts.find(d => d.key === data.value.draft))
const source = computed(() => topic.value?.sessions.find(s => s.key === draft.value?.session))
const query = ref('')
const editor = ref<HTMLTextAreaElement>()
const title = ref<HTMLInputElement>()
const key = () => crypto.randomUUID()
const shortId = (id:string) => id.length > 16 ? id.slice(0,7)+'…'+id.slice(-5) : id
const sessionName = (s:Session) => s.name || s.agent+' · '+shortId(s.id)
const label = (d:Draft) => d.title.trim() || '未命名草稿'
const tags = (d:Draft) => [...new Set(d.tags.split(/[\s#，,、]+/).filter(Boolean))].map(t=>'#'+t).join(' ')
function time(n:number) {
  const date = new Date(n)
  return date.toDateString() === new Date().toDateString() ? date.toTimeString().slice(0,5)
    : (date.getMonth()+1)+' 月 '+date.getDate()+' 日'
}
function rows(t:Topic, id:string|null) {
  return t.drafts.filter(d => d.session === id).sort((a,b) => b.updated-a.updated)
}
const buckets = computed(() => {
  const t = topic.value
  if (!t) return []
  return [
    ...t.sessions.map(session => ({session, id:session.key as string|null, drafts:rows(t,session.key)})),
    {session:null, id:null, drafts:rows(t,null)}
  ]
})
function matched(t:Topic) {
  const q = query.value.trim().toLowerCase()
  const has = (s:string) => s.toLowerCase().includes(q)
  const sessions = t.sessions.filter(s => [s.name,s.id,s.agent].some(has))
  const drafts = t.drafts.filter(d => [d.title,d.text,d.group,d.tags].some(has))
  return {sessions,drafts,hit:has(t.name) || sessions.length || drafts.length}
}
const topics = computed(() => data.value.topics.filter(t => matched(t).hit))
function toggle(id:string|null) {
  const a = data.value.expanded
  if (a.includes(id)) a.splice(a.indexOf(id),1)
  else a.push(id)
  queue(false)
}
function openTopic(t:Topic) {
  const state = data.value
  state.topic = t.key
  const first = t.sessions[0]
  state.expanded = first ? [first.key] : []
  if (!first || t.drafts.some(d=>!d.session)) state.expanded.push(null)
  if (query.value.trim()) {
    const {sessions,drafts} = matched(t)
    const ids = [...new Set([...sessions.map(s=>s.key), ...drafts.map(d=>d.session)])]
    if (ids.length) state.expanded = ids
  }
  queue(false)
  nextTick(() => document.getElementById('new-note')?.focus({preventScroll:true}))
}
function focusRow(id:string) {
  nextTick(() => {
    const el = document.getElementById(id)
    el?.focus({preventScroll:true})
    el?.scrollIntoView({block:'nearest'})
  })
}
function back() {
  if (draft.value) {
    const d = draft.value
    if (!data.value.expanded.includes(d.session)) data.value.expanded.push(d.session)
    data.value.draft = ''
    focusRow('draft-'+d.key)
  } else if (topic.value) {
    focusRow('topic-'+topic.value.key)
    data.value.topic = ''
  }
  queue(false)
  save()
}

let titleActive = false
let restoring = false
function resume() {
  const el = editor.value
  const d = draft.value
  if (!props.visible || !d || !el || dialog.value?.open || document.querySelector('dialog[open]')) return
  if (titleActive) { title.value?.focus(); return }
  const top = d.top || 0
  restoring = true
  el.setSelectionRange(d.start || 0,d.end || 0)
  el.focus({preventScroll:true})
  el.scrollTop = top
  requestAnimationFrame(() => requestAnimationFrame(() => {
    if (restoring && editor.value === el && document.activeElement === el) el.scrollTop = top
    restoring = false
  }))
}
function remember() {
  const el = editor.value
  if (!el?.clientHeight || !draft.value || restoring || !props.visible) return
  Object.assign(draft.value, {start:el.selectionStart,end:el.selectionEnd,top:el.scrollTop})
  queue(false)
}
function changed() {
  if (draft.value) draft.value.updated = Date.now()
  queue()
}
function write(d:Draft) {
  data.value.draft = d.key
  titleActive = false
  queue(false)
  nextTick(resume)
}
function createDraft(session:string|null) {
  if (!topic.value) return
  const d:Draft = {key:key(),session,title:'',group:'',tags:'',text:'',updated:Date.now()}
  topic.value.drafts.unshift(d)
  write(d)
  changed()
}
function removeDraft() {
  const t = topic.value!, d = draft.value!
  close()
  t.drafts.splice(t.drafts.indexOf(d),1)
  data.value.draft = ''
  queue()
  emit('notify','已删除草稿', () => { t.drafts.unshift(d); queue() })
}
onMounted(resume)
watch(()=>props.visible, visible => {
  if (!visible) save()
  else nextTick(resume)
})

type Mode = 'topic'|'session'|'choose'|'meta'
const dialog = ref<HTMLDialogElement>()
const mode = ref<Mode>('topic')
const name = ref('')
const id = ref('')
const agent = ref<Session['agent']>('Codex')
const editing = ref<Session>()
const duplicate = computed(() => topic.value?.sessions.some(s => s.key!==editing.value?.key &&
  s.agent===agent.value && s.id===id.value.trim()))
const heading = computed(() => ({
  topic:topic.value ? '重命名主题' : '新建主题',
  session:editing.value ? '编辑会话' : draft.value ? '添加并关联会话' : '添加会话',
  choose:'草稿所属会话', meta:'草稿分组和标签'
})[mode.value])
function open(m:Mode, s?:Session) {
  mode.value = m
  editing.value = s
  name.value = m==='topic' ? topic.value?.name ?? '' : s?.name ?? ''
  id.value = s?.id ?? ''
  agent.value = s?.agent ?? 'Codex'
  nextTick(() => {
    if (!dialog.value?.open) dialog.value?.showModal()
    dialog.value?.querySelector('input')?.select()
  })
}
function close() {
  dialog.value?.close()
  if (draft.value) nextTick(resume)
}
function saveTopic() {
  if (!name.value.trim()) return
  close()
  if (topic.value) topic.value.name = name.value.trim()
  else {
    const t:Topic = {key:key(),name:name.value.trim(),sessions:[],drafts:[]}
    data.value.topics.unshift(t)
    query.value = ''
    openTopic(t)
  }
  queue()
}
function assign(target:string|null) {
  if (!draft.value) return
  draft.value.session = target
  changed()
  close()
}
function saveSession() {
  if (!id.value.trim() || duplicate.value || !topic.value) return
  const s:Session = {key:editing.value?.key ?? key(),id:id.value.trim(),name:name.value.trim(),agent:agent.value}
  if (editing.value) Object.assign(editing.value,s)
  else {
    topic.value.sessions.push(s)
    if (!data.value.expanded.includes(s.key)) data.value.expanded.push(s.key)
  }
  if (draft.value) assign(s.key)
  else { close(); focusRow('session-'+s.key) }
  queue()
}
function escape(e:KeyboardEvent) {
  if (dialog.value?.open || e.isComposing) return
  if (draft.value) emit('collapse')
  else if (topic.value) back()
}
</script>
<template>
  <section class="pane reading topics" aria-label="阅读草稿" @keydown.esc="escape">
    <div v-show="!topic" class="pane library">
      <div class="widget-toolbar">
        <div class="input-row">
          <label class="input-box"><Search :size="16"/><input v-model="query" type="search" aria-label="搜索主题和草稿" placeholder="搜索主题、会话或草稿"></label>
          <button class="btn-primary" @click="open('topic')"><Plus :size="16"/>新建主题</button>
        </div>
        <h2 class="section-title">{{ query.trim() ? '搜索结果' : '全部主题' }} <small>{{ topics.length }}</small></h2>
      </div>
      <div class="widget-body">
        <button v-for="t in topics" :id="'topic-'+t.key" :key="t.key" class="draft-card topic-card" @click="openTopic(t)">
          <span class="line"><BookOpen :size="17"/><strong>{{ t.name }}</strong><ChevronRight :size="16"/></span>
          <span class="line foot">{{ t.sessions.length }} 个会话 · {{ t.drafts.length }} 篇草稿
            <span v-if="rows(t,null).length" class="muted">{{ rows(t,null).length }} 篇未关联</span>
          </span>
          <span v-if="t.drafts.length" class="excerpt">最近写过 · {{ label([...t.drafts].sort((a,b)=>b.updated-a.updated)[0]) }}</span>
        </button>
        <p v-if="!topics.length" class="empty-state">没有匹配的主题或草稿。<button class="link-btn" @click="query=''">清除搜索</button></p>
      </div>
    </div>

    <div v-if="topic" v-show="!draft" class="pane outline">
      <div class="widget-toolbar topic-tools">
        <div class="line crumbs">
          <button class="quiet" @click="back"><ArrowLeft :size="15"/>全部主题</button>
          <span>{{ topic.sessions.length }} 个会话 · {{ topic.drafts.length }} 篇草稿</span>
        </div>
        <div class="line topic-title">
          <h2>{{ topic.name }}</h2>
          <button class="icon-btn" aria-label="重命名主题" title="重命名主题" @click="open('topic')"><Pencil :size="15"/></button>
        </div>
        <div class="line actions">
          <button class="secondary-btn" @click="open('session')"><MessageSquareText :size="15"/>添加会话</button>
          <button id="new-note" class="btn-primary" title="直接写一篇未关联会话的草稿" @click="createDraft(null)"><Plus :size="16"/>新建草稿</button>
        </div>
      </div>
      <div class="widget-body">
        <div v-if="!topic.sessions.length && !topic.drafts.length" class="blank">
          <BookOpen :size="28"/>
          <strong>这个主题还没有会话</strong>
          <span>可以先写草稿，之后再决定是否关联会话。</span>
        </div>
        <template v-else>
          <div v-for="{session,id:bucketId,drafts} in buckets" :key="bucketId || 'loose'" class="bucket" :class="{loose:!session}">
            <div class="line bucket-head">
              <button :id="'session-'+bucketId" class="bucket-toggle" :aria-expanded="data.expanded.includes(bucketId)" @click="toggle(bucketId)">
                <ChevronDown :size="15"/>
                <span class="caption">
                  <b>{{ session ? session.name || session.agent : '未关联会话' }}</b>
                  <span v-if="session" class="line identity">
                    <template v-if="session.name">{{ session.agent }}</template>
                    <code :title="session.id">{{ shortId(session.id) }}</code>
                  </span>
                </span>
                <small>{{ drafts.length }} 篇</small>
              </button>
              <button v-if="session" class="icon-btn" :aria-label="'编辑会话 '+sessionName(session)" title="编辑会话" @click="open('session',session)"><Pencil :size="14"/></button>
              <button class="icon-btn quick-add" :title="session?'在此会话下新建草稿':'新建未关联草稿'"
                :aria-label="session?'在会话下新建草稿 '+sessionName(session):'新建未关联草稿'" @click="createDraft(bucketId)"><Plus :size="17"/></button>
            </div>
            <div v-show="data.expanded.includes(bucketId)" class="leaves">
              <button v-for="d in drafts" :id="'draft-'+d.key" :key="d.key" class="draft-card" @click="write(d)">
                <span class="line"><FileText :size="14"/><strong>{{ label(d) }}</strong><time>{{ time(d.updated) }}</time></span>
                <span class="excerpt">{{ d.text.trim().slice(0,130) || '还没有正文' }}</span>
                <span v-if="d.group || d.tags" class="line foot"><span class="clip">{{ d.group }}</span><span class="labels">{{ tags(d) }}</span></span>
              </button>
              <button v-if="!drafts.length" class="empty-add" @click="createDraft(bucketId)"><Plus :size="14"/>{{ session ? '在此会话下新建草稿' : '直接写一篇草稿' }}</button>
            </div>
          </div>
        </template>
      </div>
      <footer class="widget-footer">
        {{ topic.sessions.length ? '点会话旁的「＋」在该会话下写草稿' : '草稿不关联会话也会自动保存' }}
      </footer>
    </div>

    <div v-if="topic && draft" class="pane writer">
      <div class="widget-toolbar">
        <button class="quiet back-topic" :title="topic.name" @click="back"><ArrowLeft :size="15"/><span class="clip">{{ topic.name }}</span></button>
        <div class="line owner">
          <template v-if="source">
            <MessageSquareText :size="15"/><span class="clip" :title="source.id">{{ source.name ? source.agent+' · '+source.name : sessionName(source) }}</span>
            <button class="link-btn" @click="open('choose')">更换会话</button>
          </template>
          <template v-else>
            <Link2Off :size="15"/><span>尚未关联任何会话</span>
            <button class="link-btn" @click="open('choose')"><Link2 :size="14"/>关联会话</button>
          </template>
        </div>
        <input ref="title" v-model="draft.title" aria-label="草稿标题" placeholder="未命名草稿" class="draft-title" @focus="titleActive=true" @input="changed">
        <button class="details" aria-label="编辑分组和标签" @click="open('meta')">
          <Folder :size="14"/><span>{{ draft.group.trim() || '未分组' }}</span>
          <Tag :size="13"/><span>{{ tags(draft) || '加标签' }}</span><Pencil :size="12"/>
        </button>
      </div>
      <div class="expanded writing-area">
        <textarea ref="editor" v-model="draft.text" aria-label="草稿正文" spellcheck="false" placeholder="写下阅读时的想法，或粘贴会话片段…"
          @focus="titleActive=false" @input="restoring=false; changed(); remember()" @keydown="restoring=false"
          @wheel.passive="restoring=false" @pointerdown="restoring=false" @selectionchange="remember" @scroll="remember" @blur="remember"/>
      </div>
      <footer v-if="status!=='failed'" class="save-state">
        <span role="status"><Check v-if="status==='saved'" :size="14"/>{{ status==='pending'?'保存中…':'已自动保存' }}</span>
        <span>{{ draft.text.length }} 字</span>
      </footer>
    </div>
    <div v-if="status==='failed'" role="alert" class="save-state form-error">浏览器保存失败，请先备份正文<button class="link-btn" @click="save">重试</button></div>

    <dialog ref="dialog" class="panel-menu" aria-labelledby="dialog-heading">
      <header class="drawer-header"><h2 id="dialog-heading">{{ heading }}</h2>
        <button class="icon-btn" aria-label="关闭" @click="close"><X :size="16"/></button>
      </header>
      <form v-if="mode==='topic'" @submit.prevent="saveTopic">
        <label class="field">主题名称<input v-model="name" placeholder="例如，窗口焦点恢复" maxlength="100"></label>
        <p v-if="!topic" class="hint">创建后可以直接写草稿，也可以先添加会话。</p>
        <div class="drawer-actions">
          <button type="button" class="secondary-btn" @click="close">取消</button>
          <button class="btn-primary" :disabled="!name.trim()">{{ topic ? '保存' : '创建主题' }}</button>
        </div>
      </form>
      <form v-else-if="mode==='session'" @submit.prevent="saveSession">
        <div class="sources">
          <button v-for="a in (['Codex','Antigravity'] as const)" :key="a" type="button" :aria-pressed="agent===a" @click="agent=a">
            <Check v-if="agent===a" :size="14"/>{{ a }}
          </button>
        </div>
        <label class="field">会话 ID
          <input v-model="id" :placeholder="'粘贴 '+agent+' 会话 ID'" spellcheck="false">
        </label>
        <p v-if="duplicate" class="form-error" role="alert">本主题已添加这个会话。</p>
        <label class="field">会话名称（选填）<input v-model="name" placeholder="便于区分同一来源的不同会话"></label>
        <div class="drawer-actions">
          <button v-if="editing" type="button" class="quiet" @click="emit('copy',editing.id)"><Copy :size="14"/>复制 ID</button>
          <button type="button" class="secondary-btn" @click="draft ? open('choose') : close()">{{ draft?'返回':'取消' }}</button>
          <button class="btn-primary" :disabled="!id.trim() || duplicate">{{ editing ? '保存' : draft ? '添加并关联' : '添加' }}</button>
        </div>
      </form>
      <template v-else-if="mode==='choose' && topic && draft">
        <p class="hint">只更改当前草稿的归属，正文不变。</p>
        <button class="panel-option" :aria-pressed="!source" @click="assign(null)"><Link2Off :size="16"/>不关联会话<Check v-if="!source" :size="16"/></button>
        <button v-for="s in topic.sessions" :key="s.key" class="panel-option" :aria-pressed="draft.session===s.key" @click="assign(s.key)">
          <MessageSquareText :size="16"/><span class="caption"><b>{{ s.name || s.agent }}</b>
            <span class="identity" :title="s.id">{{ s.name ? s.agent+' · ' : '' }}{{ shortId(s.id) }}</span></span><Check v-if="draft.session===s.key" :size="16"/>
        </button>
        <button class="panel-option new-option" @click="open('session')"><Plus :size="16"/>添加并关联新会话</button>
      </template>
      <template v-else-if="mode==='meta' && draft">
        <label class="field">分组<input v-model="draft.group" placeholder="例如，复现记录" @input="changed"></label>
        <label class="field">标签<input v-model="draft.tags" placeholder="用空格或逗号分隔" @input="changed"></label>
        <div class="drawer-actions">
          <button class="remove" @click="removeDraft"><Trash2 :size="14"/>删除草稿</button>
          <button class="btn-primary" @click="close">完成</button>
        </div>
      </template>
    </dialog>
  </section>
</template>
