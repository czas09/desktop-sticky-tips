<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import { Check, Pin, ChevronDown, ChevronRight, GripVertical, Pencil, Plus, SlidersHorizontal, Tags, X } from 'lucide-vue-next'
import { colors, moveItem, orderAfter, parseTodo, unique, type PriorityColor, type TodoItem } from './model'
import { scrollFilters, useSorting } from './sorting'

const props = defineProps<{ items: TodoItem[] }>()
const emit = defineEmits<{
  add: [item: TodoItem], clear: [], undo: [message: string, callback: () => void]
}>()
const draft = ref('')
const search = ref('')
const tag = ref('')
const sort = ref<'manual' | 'priority' | 'created'>('manual')
const completedOpen = ref(true)
const done = computed(() => props.items.filter(item => item.completed).length)
const showSearch = ref(false)
const showPreset = ref(false)
const presetColor = ref<PriorityColor>(null)
const presetTags = ref<string[]>([])
const picker = ref<TodoItem | null>(null)
const tagQuery = ref('')
const editing = ref('')
const editValue = ref('')
const settling = ref(new Set<string>())
const list = ref<{ $el:HTMLElement } | null>(null)
const queryInput = ref<HTMLInputElement | null>(null)
const entry = ref<HTMLInputElement | null>(null)
const tags = computed(() => unique(props.items.flatMap(item => item.tags)))
const options = computed(() => unique([...tags.value, ...presetTags.value]).filter(name => name.toLowerCase().includes(tagQuery.value.toLowerCase())))
const priority: Record<string, number> = { red: 0, amber: 1, blue: 2, green: 3, purple: 4 }
const matching = computed(() => props.items.filter(item => (!tag.value || item.tags.includes(tag.value))
  && [item.title, ...item.tags].some(field => field.toLowerCase().includes(search.value.trim().toLowerCase()))))
const active = computed(() => matching.value.filter(item => !item.completed || settling.value.has(item.id)).sort((a, b) => {
  if (a.pinned!==b.pinned) return Number(b.pinned)-Number(a.pinned)
  if (sort.value === 'priority') return (priority[a.color ?? ''] ?? 5) - (priority[b.color ?? ''] ?? 5) || a.order - b.order
  return sort.value === 'created' ? b.createdAt - a.createdAt : a.order - b.order
}))
const completed = computed(() => matching.value.filter(item => item.completed && !settling.value.has(item.id)).sort((a, b) => b.updatedAt - a.updatedAt))
useSorting(computed(()=>list.value?.$el ?? null), (from, to) => {
  if (sort.value === 'manual') moveItem(props.items, active.value, from, to)
})

function add() {
  const parsed = parseTodo(draft.value)
  if (!parsed.title) return
  const now = Date.now()
  emit('add', { id: crypto.randomUUID(), title: parsed.title, tags: unique([...presetTags.value, ...parsed.tags, ...(tag.value ? [tag.value] : [])]),
    color: presetColor.value, completed: false, pinned: false, order: orderAfter(props.items), createdAt: now, updatedAt: now })
  draft.value = ''
  search.value = ''
  showPreset.value = false
}
function toggle(item: TodoItem) {
  item.completed = !item.completed
  item.updatedAt = Date.now()
  if (!item.completed) {
    settling.value.delete(item.id)
    return
  }
  settling.value.add(item.id)
  window.setTimeout(() => settling.value.delete(item.id), 400)
  emit('undo', '已完成待办', () => { item.completed = false; item.updatedAt = Date.now(); settling.value.delete(item.id) })
}
function color(item: TodoItem, value: PriorityColor) {
  item.color = value
  item.updatedAt = Date.now()
}
function toggleFilter(name: string) {
  tag.value = tag.value === name ? '' : name
}
function setTags(name: string, target = picker.value) {
  name = name.trim().replace(/^[#＃]+/u, '')
  if (!name) return
  const selected = target?.tags ?? presetTags.value
  const next = selected.includes(name) ? selected.filter(value => value !== name) : [...selected, name]
  if (target) { target.tags = next; target.updatedAt = Date.now() } else presetTags.value = next
  if (tag.value && !tags.value.includes(tag.value)) tag.value = ''
  tagQuery.value = ''
}
function startEdit(item: TodoItem, event: Event) {
  editing.value = item.id
  editValue.value = item.title
  const content = (event.currentTarget as HTMLElement).closest('.todo-card')
  void nextTick(() => content?.querySelector<HTMLInputElement>('input.inline-edit')?.select())
}
function finishEdit(item: TodoItem, commit: boolean) {
  if (editing.value !== item.id) return
  if (commit && editValue.value.trim()) { item.title = editValue.value.trim(); item.updatedAt = Date.now() }
  editing.value = ''
}
function focusSearch() {
  showSearch.value = true
  void nextTick(() => queryInput.value?.focus())
}
defineExpose({ focusSearch })
</script>

<template>
  <section class="pane tasks" aria-label="待办事项">
    <div class="widget-toolbar">
      <div class="paper progress">
        <div><b>清单进度</b><strong>{{done}} / {{items.length}}</strong></div>
        <div class="ring" :style="{ '--task-ratio':done/(items.length || 1) }"><Check :size="23"/></div>
      </div>
      <form class="input-row" @submit.prevent="add">
        <label class="input-box"><Plus :size="15"/><input ref="entry" v-model="draft" aria-label="添加待办" placeholder="添加待办，回车保存…" maxlength="300"></label>
        <button class="icon-btn toolbar-icon" type="button" title="预设高亮色和标签" aria-label="预设高亮色和标签" :aria-expanded="showPreset" @click="showPreset = !showPreset; tagQuery = ''"><SlidersHorizontal :size="16"/></button>
      </form>
      <div v-if="showPreset" class="inline-popover">
        <div class="preset-row"><strong>高亮色</strong><div class="color-dots">
          <button v-for="choice in colors" :key="choice.label" class="color-dot" :class="{ selected: presetColor === choice.value }" :data-color="choice.value || 'none'" :title="choice.label" :aria-label="choice.label" :aria-pressed="presetColor === choice.value" @click="presetColor = choice.value" />
        </div></div>
        <form class="tag-entry" @submit.prevent="setTags(tagQuery)"><input v-model="tagQuery" placeholder="搜索或新建预设标签" maxlength="30" aria-label="搜索或新建预设标签"><button class="link-btn">添加</button></form>
        <div class="tag-choices"><button v-for="name in options" :key="name" class="filter-pill" :class="{ 'is-active': presetTags.includes(name) }" :aria-pressed="presetTags.includes(name)" @click="setTags(name)">#{{ name }}{{ presetTags.includes(name) ? ' ×' : '' }}</button></div>
      </div>
      <label v-if="showSearch" class="input-box search-line"><input ref="queryInput" v-model="search" placeholder="搜索待办或标签…" aria-label="搜索待办" @keydown.esc="showSearch = false; search = ''; entry?.focus()"></label>
      <div class="filter-row">
        <div class="filter-pills" aria-label="待办标签筛选" @wheel="scrollFilters">
          <button class="filter-pill" :class="{ 'is-active': !tag }" @click="tag = ''">全部</button>
          <button v-for="name in tags" :key="name" class="filter-pill" :class="{ 'is-active': tag === name }" @click="toggleFilter(name)">#{{ name }}</button>
        </div>
        <select v-model="sort" class="sort-trigger" aria-label="待办排序"><option value="manual">手动排序</option><option value="priority">颜色优先级</option><option value="created">创建时间</option></select>
      </div>
    </div>

    <div class="widget-body">
      <h2 class="section-title">待处理 · {{ active.length }}</h2>
      <TransitionGroup tag="div" name="task" class="card-list" ref="list">
        <article v-for="item in active" :key="item.id" class="todo-card sortable-item" :data-pin="String(item.pinned)" :class="{ 'is-completed': item.completed }" :data-color="item.color" @contextmenu.prevent="picker = item; tagQuery = ''">
          <div class="todo-main">
            <input class="todo-checkbox" type="checkbox" :checked="item.completed" :aria-label="`完成 ${item.title}`" @change="toggle(item)">
            <div class="todo-content">
              <input v-if="editing === item.id" v-model="editValue" class="inline-edit" maxlength="300" aria-label="编辑待办" @keydown.enter="!$event.isComposing && finishEdit(item, true)" @keydown.esc="finishEdit(item, false)" @blur="finishEdit(item, true)">
              <div v-else class="todo-title" tabindex="0" title="双击编辑" @dblclick="startEdit(item, $event)" @keydown.enter="startEdit(item, $event)">{{ item.title }}</div>
              <div v-if="item.tags.length" class="todo-meta">
                <span v-for="name in item.tags" :key="name" class="tag-chip">
                  <button title="切换标签筛选" @click="toggleFilter(name)">#{{ name }}</button>
                  <button :aria-label="`移除标签 ${name}`" title="移除标签" @click="setTags(name, item)"><X :size="12" /></button>
                </span>
              </div>
            </div>
          </div>
          <button class="tool-icon todo-pin" title="置顶待办" :aria-label="'置顶 '+item.title" :aria-pressed="item.pinned" @click="item.pinned=!item.pinned;item.updatedAt=Date.now()"><Pin :size="15"/></button>
          <div class="todo-hover-tools">
            <div class="todo-tool-row">
              <span v-if="sort === 'manual'" class="tool-icon drag-handle" title="拖动排序"><GripVertical :size="15" /></span>
              <button class="tool-icon" title="编辑待办" aria-label="编辑待办" @click="startEdit(item, $event)"><Pencil :size="13" /></button>
              <button class="tool-icon add-tag" title="编辑标签" aria-label="编辑标签" @click="picker = item; tagQuery = ''"><Tags :size="13" /></button>
            </div>
            <div class="color-dots">
              <button v-for="choice in colors" :key="choice.label" class="color-dot" :data-color="choice.value || 'none'" :title="choice.label" :aria-label="choice.label" @click="color(item, choice.value)" />
            </div>
          </div>
        </article>
      </TransitionGroup>
      <p v-if="!active.length" class="empty-state">{{ search || tag ? '没有符合条件的待办' : '暂无待办，在上方添加一条' }}</p>
      <div class="completed-header">
        <button class="sort-trigger completed-toggle" :aria-expanded="completedOpen" @click="completedOpen = !completedOpen"><component :is="completedOpen ? ChevronDown : ChevronRight" :size="14"/>已完成 ({{ completed.length }})</button>
        <button v-if="items.some(item => item.completed)" class="link-btn" @click="emit('clear')">清空已完成</button>
      </div>
      <template v-if="completedOpen">
        <article v-for="item in completed" :key="item.id" class="todo-card is-completed" :data-color="item.color" @contextmenu.prevent="picker = item; tagQuery = ''">
          <div class="todo-main">
            <input class="todo-checkbox" type="checkbox" checked :aria-label="`恢复 ${item.title}`" @change="toggle(item)">
            <div class="todo-content">
              <input v-if="editing === item.id" v-model="editValue" class="inline-edit" maxlength="300" aria-label="编辑待办" @keydown.enter="!$event.isComposing && finishEdit(item, true)" @keydown.esc="finishEdit(item, false)" @blur="finishEdit(item, true)">
              <div v-else class="todo-title" tabindex="0" title="双击编辑" @dblclick="startEdit(item, $event)" @keydown.enter="startEdit(item, $event)">{{ item.title }}</div>
              <div v-if="item.tags.length" class="todo-meta">
                <span v-for="name in item.tags" :key="name" class="tag-chip">
                  <button title="切换标签筛选" @click="toggleFilter(name)">#{{ name }}</button>
                  <button :aria-label="`移除标签 ${name}`" title="移除标签" @click="setTags(name, item)"><X :size="12" /></button>
                </span>
              </div>
            </div>
          </div>
          <div class="todo-hover-tools">
            <div class="todo-tool-row">
              <button class="tool-icon" title="编辑待办" aria-label="编辑待办" @click="startEdit(item, $event)"><Pencil :size="13" /></button>
              <button class="tool-icon add-tag" title="编辑标签" aria-label="编辑标签" @click="picker = item; tagQuery = ''"><Tags :size="13" /></button>
            </div>
          </div>
        </article>
      </template>
    </div>

    <div v-if="picker" class="overlay" @click.self="picker = null" @keydown.esc="picker = null">
      <section class="drawer tag-drawer" role="dialog" aria-modal="true" aria-label="编辑待办标签">
        <header class="drawer-header"><h2>编辑标签</h2><button class="link-btn" @click="picker = null">完成</button></header>
        <form class="tag-entry" @submit.prevent="setTags(tagQuery)"><input v-model="tagQuery" placeholder="搜索或新建标签" aria-label="搜索或新建标签" maxlength="30" v-focus><button class="link-btn">添加</button></form>
        <div class="tag-choices"><button v-for="name in options" :key="name" class="filter-pill" :class="{ 'is-active': picker.tags.includes(name) }" :aria-pressed="picker.tags.includes(name)" @click="setTags(name)">#{{ name }}{{ picker.tags.includes(name) ? ' ×' : '' }}</button></div>
      </section>
    </div>
  </section>
</template>

<style scoped>
.tag-chip { padding-right: 3px; }
.tag-chip button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 18px;
  min-height: 18px;
  padding: 0;
  border: 0;
  background: transparent;
  color: inherit;
  cursor: pointer;
}
.tag-chip button:hover { color: var(--accent-primary); }
</style>
