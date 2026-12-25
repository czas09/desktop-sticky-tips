<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, reactive, ref, watch } from 'vue'
import { Braces, Check, ChevronDown, Copy, ExternalLink, FolderOpen, Folders, GripVertical, Pencil, Pin, Plus, Search, Trash2, X } from 'lucide-vue-next'
import { categoryName, copyPanelNames, fillVariables, moveItem, variables, type BookmarkItem, type CopyPanelKind, type LibraryGroups, type SnippetItem } from './model'
import SortedGroup from './SortedGroup.vue'

type Item = SnippetItem | BookmarkItem
const props = defineProps<{ kind: CopyPanelKind, items: Item[], copied: Set<string>, groups: LibraryGroups }>()
const emit = defineEmits<{
  create: [category?:string], locate: [path:string], edit: [item:Item], remove: [item:Item],
  open: [item:BookmarkItem], copy: [item:Item, value:string], groups: [groups:LibraryGroups]
}>()
const isBookmark = props.kind === 'bookmark'
const isPath = props.kind === 'path'
const isCommand = props.kind === 'command'
const itemName = copyPanelNames[props.kind]
const input = ref<HTMLInputElement>()
const search = ref('')
const sort = ref('manual')
const failedIcons = ref(new Set<string>())
const hasFavicon = (item: BookmarkItem) =>
  Boolean(item.faviconUrl?.startsWith('data:image/') && !failedIcons.value.has(item.faviconUrl))
const groupSizes = computed(()=>{
  const counts = new Map<string,number>()
  for (const item of props.items) {
    const group = categoryName(item)
    counts.set(group,(counts.get(group) ?? 0)+1)
  }
  return counts
})
const query = computed(() => search.value.trim().toLowerCase())
const temporaryFolded = ref<string[]>([])
watch(query, () => temporaryFolded.value = [])
const folded = computed(() => query.value ? temporaryFolded.value : props.groups.folded)
function fold(name:string) {
  const next = folded.value.includes(name) ? folded.value.filter(n => n !== name) : [...folded.value,name]
  if (query.value) temporaryFolded.value = next
  else emit('groups',{ ...props.groups, folded:next })
}
const sections = computed(() => {
  const buckets = new Map(props.groups.names.map(name => [name, [] as Item[]]))
  for (const item of props.items) {
    if (!query.value || [item.title,categoryName(item),...('url' in item ? [item.url,item.notes ?? ''] : [item.content])]
      .some(field=>field.toLowerCase().includes(query.value))) buckets.get(categoryName(item))?.push(item)
  }
  return [...buckets].filter(([,items])=>!query.value || items.length).map(([name,items]) => ({
    name, items:items.sort((a,b) => Number(b.pinned)-Number(a.pinned)
      || (sort.value==='usage' && 'useCount' in a && 'useCount' in b ? b.useCount-a.useCount : 0)
      || (sort.value==='updated' ? b.updatedAt-a.updatedAt : 0) || a.order-b.order)
  }))
})

const manager = ref<HTMLDialogElement>()
const original = ref('')
const name = ref('')
const error = ref('')
function editGroup(group='') {
  original.value = name.value = group
  error.value = ''
}
function saveGroup() {
  const next = name.value.trim(), old = original.value
  if (!next || (next!==old && props.groups.names.includes(next))) {
    error.value='请输入不重复的分类名称'
    return
  }
  const rename = (n:string) => n===old ? next : n
  if (old && old!==next) for (const item of props.items) {
    if (categoryName(item)===old) { item.category=next; item.updatedAt=Date.now() }
  }
  emit('groups',{ names:old ? props.groups.names.map(rename) : [...props.groups.names,next], folded:props.groups.folded.map(rename) })
  editGroup()
}
function removeGroup(group:string) {
  if (props.groups.names.length<=1 || props.items.some(item=>categoryName(item)===group)) return
  emit('groups',{ names:props.groups.names.filter(n=>n!==group), folded:props.groups.folded.filter(n=>n!==group) })
  editGroup()
}

// 草稿只保存在当前资料库对应组件内，绝不写入持久层。关闭或切页保留，删除或修改正文后清理。
// 窗口失焦前仅在内存记录选区，恢复焦点时不滚动、不抢占其他输入控件。
let selection: { field: HTMLTextAreaElement, start:number, end:number, direction: 'forward'|'backward'|'none' } | undefined
function rememberFocus() {
  const field = document.activeElement
  if (field instanceof HTMLTextAreaElement && field.closest('.inline-fill')) {
    selection = { field, start:field.selectionStart, end:field.selectionEnd, direction:field.selectionDirection }
  }
}
function restoreFocus() {
  const saved = selection
  selection = undefined
  if (!saved?.field.isConnected || !saved.field.getClientRects().length) return
  if (document.activeElement !== document.body && document.activeElement !== saved.field) return
  saved.field.focus({ preventScroll:true })
  saved.field.setSelectionRange(saved.start,saved.end,saved.direction)
}
if (props.kind==='prompt') {
  window.addEventListener('blur',rememberFocus)
  window.addEventListener('focus',restoreFocus)
  onBeforeUnmount(()=>{
    window.removeEventListener('blur',rememberFocus)
    window.removeEventListener('focus',restoreFocus)
  })
}
const selected = ref('')
const values = reactive(new Map<string,Record<string,string>>())
const fields = computed(() => values.get(selected.value)!)
function forget(id:string) {
  if (selected.value===id) selected.value=''
  values.delete(id)
}
if (props.kind === 'prompt') watch(()=> props.items.map(row=>[row.id,'content' in row ? row.content : ''] as const), (rows,old) => {
  const current = new Map(rows)
  for (const [id,body] of old) if (current.get(id)!==body) forget(id)
})
function expand(item:SnippetItem) {
  if (selected.value===item.id) { selected.value=''; return }
  if (!values.has(item.id)) values.set(item.id,Object.create(null))
  selected.value=item.id
  nextTick(()=>document.getElementById(cardId(item.id))?.querySelector('textarea')?.focus())
}
function cardId(id:string) { return 'entry-'+props.kind+'-'+id }
function copy(item:Item, shift=false) {
  if ('url' in item) emit('copy',item,item.url)
  else if (props.kind==='prompt' && shift && variables(item.content).length) expand(item)
  else emit('copy',item,item.content)
}
function reveal(id:string) {
  search.value=''
  nextTick(()=>document.getElementById(cardId(id))?.scrollIntoView({block:'nearest'}))
}
defineExpose({ focusSearch:()=>input.value?.focus(), forget, reveal })
</script>

<template>
  <section class="pane library" :aria-label="isPath ? '本地路径' : isBookmark ? '网址收藏夹' : isCommand ? '常用指令' : '提示词片段'">
    <div class="widget-toolbar">
      <div class="input-row">
        <label class="input-box"><Search :size="15"/><input ref="input" v-model="search" type="search" :aria-label="`搜索${itemName}`" :placeholder="`搜索${itemName}`"></label>
        <button class="secondary-btn" aria-label="管理分类" title="管理分类" @click="editGroup();manager?.showModal()"><Folders :size="15"/>分类</button>
        <button class="btn-primary new-btn" @click="emit('create')"><Plus :size="15"/>新建</button>
      </div>
      <div class="filter-row"><span>{{ items.length }} 条{{itemName}}</span>
        <select v-model="sort" class="sort-trigger" aria-label="列表排序"><option value="manual">手动排序</option><option v-if="!isBookmark" value="usage">使用频次</option><option v-else value="updated">最近更新</option></select>
      </div>
    </div>
    <div class="widget-body">
      <div v-for="section in sections" :key="section.name" class="category">
        <h2>
          <button :aria-expanded="!folded.includes(section.name)" @click="fold(section.name)">
            <ChevronDown :size="15"/>{{ section.name }} · {{ section.items.length }}
          </button>
          <button :title="'在'+section.name+'新建'" :aria-label="'在'+section.name+'新建'" @click="emit('create',section.name)"><Plus :size="16"/></button>
        </h2>
        <SortedGroup v-if="!folded.includes(section.name)" @move="(from,to)=>moveItem(items,section.items,from,to)">
          <article v-for="item in section.items" :id="cardId(item.id)" :key="item.id" class="copy-card sortable-item"
            :class="{ 'is-copied': copied.has(item.id) }" :data-pin="String(item.pinned)">
            <div class="entry-head">
              <span v-if="sort==='manual'" class="drag-handle" title="拖动排序"><GripVertical :size="15"/></span>
              <button class="copy-card-main" :aria-label="`复制 ${item.title}`" :title="'url' in item ? item.url : item.content" @click="copy(item,$event.shiftKey)">
                <span v-if="'url' in item" class="site-badge" :class="{ 'has-favicon': hasFavicon(item) }"
                  :style="hasFavicon(item) ? undefined : { background: item.iconColor || '#0f6cbd' }">
                  <img v-if="hasFavicon(item)" :src="item.faviconUrl" alt="" @error="failedIcons.add(item.faviconUrl!)">
                  <template v-else>{{item.iconText || item.title.slice(0,2).toUpperCase()}}</template>
                </span>
                <span class="entry-name" :class="{ 'prompt-preview': kind==='prompt' }">
                  <Pin v-if="item.pinned" :size="12" class="pin-mark" aria-label="置顶"/> {{item.title}}
                  <small v-if="'url' in item">{{item.url}}</small>
                  <small v-else-if="isPath" class="local-path">{{item.content}}</small>
                </span>
              </button>
              <button v-if="'url' in item" class="icon-btn" title="在浏览器打开" aria-label="在浏览器打开" @click="emit('open',item)"><ExternalLink :size="15"/></button>
              <button v-else-if="isPath" class="icon-btn" title="在资源管理器中定位" aria-label="在资源管理器中定位" @click="emit('locate',item.content)"><FolderOpen :size="15"/></button>
              <button v-else-if="kind==='prompt' && variables(item.content).length" class="fill-btn" :aria-expanded="selected===item.id" @click="expand(item)"><Braces :size="14"/>填变量</button>
              <button class="icon-btn" :aria-label="'编辑 '+item.title" title="编辑" @click="emit('edit',item)"><Pencil :size="14"/></button>
              <button class="icon-btn" :aria-label="'删除 '+item.title" title="删除" @click="emit('remove',item)"><Trash2 :size="14"/></button>
              <button class="entry-copy" :title="isCommand?'复制全部':'复制原文'" @click="copy(item)">
                <Check v-if="copied.has(item.id)" :size="15"/><Copy v-else :size="15"/>{{isCommand?'全部':''}}
              </button>
            </div>
            <small v-if="'url' in item && item.notes" class="bookmark-note">{{item.notes}}</small>
            <template v-if="'content' in item">
              <div v-if="isCommand" class="commands">
                <button v-for="(line,j) in item.content.split(/\r\n?|\n/)" :key="j" :disabled="!line.trim()" :aria-label="'复制第 '+(j+1)+' 行'" :title="'复制第 '+(j+1)+' 行'" @click="emit('copy',item,line)">
                  <b>{{j+1}}</b><span>{{line}}</span><Copy :size="14"/>
                </button>
              </div>
              <template v-else-if="!isPath">
                <button class="snippet-body prompt-preview" @click="copy(item,$event.shiftKey)" title="点击复制原文">
                  <template v-for="(part,i) in item.content.split(/(\{\{[^{}\n]+\}\})/)" :key="i"><mark v-if="i%2">{{selected===item.id && fields[part.slice(2,-2).trim()] || part}}</mark><template v-else>{{part}}</template></template>
                </button>
                <form v-if="selected===item.id" class="inline-fill" @submit.prevent="emit('copy',item,fillVariables(item.content,fields))">
                  <label v-for="key in variables(item.content)" :key="key" class="field">{{key}}<textarea v-model="fields[key]" required rows="2"/></label>
                  <button class="btn-primary"><Copy :size="14"/>复制填写结果</button>
                </form>
              </template>
              <small v-if="item.useCount" class="usage">已用 {{ item.useCount }} 次</small>
            </template>
            <span v-if="copied.has(item.id)" class="copied-badge" role="status"><Check :size="12"/>{{isCommand?'已复制指令':isPath?'已复制路径':isBookmark?'已复制网址':'已复制'}}</span>
          </article>
        </SortedGroup>
      </div>
      <p v-if="query && !sections.length" class="empty-state">没有匹配项。<button class="link-btn" @click="search=''">清除搜索</button></p>
      <p v-else-if="!items.length" class="empty-state">暂无{{itemName}}，点击「新建」添加</p>
    </div>
    <dialog ref="manager" class="panel-menu" aria-label="管理分类">
      <form @submit.prevent="saveGroup">
        <header class="drawer-header"><h2>管理分类</h2><button type="button" class="icon-btn" aria-label="关闭" @click="manager?.close()"><X :size="16"/></button></header>
        <div class="group-line" v-for="group in groups.names" :key="group">
          <span>{{group}} · {{groupSizes.get(group) ?? 0}}</span>
          <button type="button" class="icon-btn" :title="'重命名'+group" @click="editGroup(group)"><Pencil :size="15"/></button>
          <button type="button" class="icon-btn" :aria-label="'删除分类 '+group" title="仅可移除空分类" :disabled="groups.names.length===1 || groupSizes.has(group)" @click="removeGroup(group)"><Trash2 :size="15"/></button>
        </div>
        <label class="field">分类名称<input v-model="name" required maxlength="30" placeholder="例如 研发工具"></label>
        <p class="form-error" v-if="error" role="alert">{{error}}</p>
        <div class="drawer-actions">
          <button v-if="original" type="button" class="secondary-btn" @click="editGroup()">取消重命名</button>
          <button class="btn-primary">{{original?'保存名称':'新建分类'}}</button>
        </div>
      </form>
    </dialog>
  </section>
</template>
