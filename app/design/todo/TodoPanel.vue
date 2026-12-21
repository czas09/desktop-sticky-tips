<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { Check, ChevronDown, Folder, FolderPlus, Inbox, Pencil, Plus, Search, Trash2, X } from 'lucide-vue-next'
import { colors, moveItem, orderAfter, parseTodo, unique } from '../../src/model'
import { scrollFilters } from '../../src/sorting'
import SortedGroup from '../../src/SortedGroup.vue'
import TaskRow from './TaskRow.vue'
import Comparison from './Comparison.vue'
import { variant } from './variants'
import { inbox, sample, task, type Step, type Task } from './sample'

defineOptions({ inheritAttrs: false })
const emit = defineEmits<{ undo: [message: string, restore?: () => void] }>()
const board = ref(sample())
const destination = ref(inbox)
const draft = ref('')
const entry = ref<HTMLInputElement>()
const searchInput = ref<HTMLInputElement>()
const search = ref('')
const searching = ref(false)
const tag = ref('')
const sort = ref('manual')
const tags = computed(() => unique(board.value.tasks.flatMap(item => item.tags)))
const done = computed(() => board.value.tasks.filter(item => item.completed).length)
const query = computed(() => search.value.trim().toLowerCase())
const filtering = computed(() => !!(query.value || tag.value))
const historyKey = ''
const folded = ref(new Set([historyKey]))
const temporary = ref(new Set<string>())
const hidden = computed(() => filtering.value ? temporary.value : folded.value)
const settling = ref(new Map<string, number>())
watch([query, tag], () => temporary.value.clear())
watch(tags, names => { if (!names.includes(tag.value)) tag.value = '' })

const sections = computed(() => {
  const groups = board.value.groups.map(name => ({ name, history: false, items: [] as Task[] }))
  const history = { name: historyKey, history: true, items: [] as Task[] }
  for (const item of board.value.tasks) {
    if (tag.value && !item.tags.includes(tag.value)) continue
    const text = [item.title, item.group, ...item.tags, ...item.steps.map(step => step.title)]
    if (!text.some(field => field.toLowerCase().includes(query.value))) continue
    const group = item.completed && !settling.value.has(item.id) ? history : groups.find(g => g.name === item.group)!
    group.items.push(item)
  }
  const priority = (item: Task) => colors.findIndex(choice => choice.value === item.color)
  for (const group of groups) {
    group.items.sort((a, b) => Number(b.pinned) - Number(a.pinned)
      || (sort.value === 'created' ? b.createdAt - a.createdAt : sort.value === 'priority' ? priority(a) - priority(b) : 0)
      || a.order - b.order)
  }
  history.items.sort((a, b) => b.updatedAt - a.updatedAt)
  return [...groups, history].filter(group => group.items.length || (!filtering.value && !group.history))
})

function focusSearch() {
  searching.value = true
  void nextTick(() => searchInput.value?.focus())
}
defineExpose({ focusSearch })
function closeSearch() {
  search.value = ''
  searching.value = false
}
function clearFilters() {
  tag.value = ''
  closeSearch()
}
function toggleGroup(name: string) {
  if (!hidden.value.delete(name)) hidden.value.add(name)
}
function prepare(name: string) {
  destination.value = name
  hidden.value.delete(name)
  entry.value?.focus()
}
function reveal(item: Task) {
  clearFilters()
  folded.value.delete(item.completed ? historyKey : item.group)
  void nextTick(() => document.getElementById(item.id)?.scrollIntoView({ block: 'nearest' }))
}
function add() {
  const parsed = parseTodo(draft.value)
  if (!parsed.title) return
  const names = unique([...parsed.tags, ...(tag.value ? [tag.value] : [])])
  const item = task(parsed.title, destination.value, orderAfter(board.value.tasks), names)
  board.value.tasks.push(item)
  draft.value = ''
  reveal(item)
}
function move(item: Task, name: string) {
  const previous = item.group
  item.group = name
  reveal(item)
  emit('undo', '已移至「' + name + '」', () => {
    item.group = board.value.groups.includes(previous) ? previous : inbox
    reveal(item)
  })
}
function remove(items: Task[], clear = false) {
  board.value.tasks = board.value.tasks.filter(item => !items.includes(item))
  const message = clear ? '已清空 ' + items.length + ' 项已完成待办' : '已删除待办'
  emit('undo', message, () => {
    for (const item of items) if (!board.value.groups.includes(item.group)) item.group = inbox
    board.value.tasks.push(...items)
  })
}

// 操作主项会批量勾选。撤销时逐项恢复此前状态，包括只完成一部分的情况。
function toggle(item: Task, step?: Step, removeStep = false) {
  const before = item.completed
  const previous = new Map(item.steps.map(child => [child, child.completed]))
  const removedAt = step && removeStep ? item.steps.indexOf(step) : -1
  if (step) {
    if (removeStep) item.steps.splice(removedAt, 1)
    else step.completed = !step.completed
    item.completed = item.steps.length > 0 && item.steps.every(child => child.completed)
  } else {
    item.completed = !item.completed
    item.steps.forEach(child => { child.completed = item.completed })
  }
  item.updatedAt = Date.now()
  window.clearTimeout(settling.value.get(item.id))
  if (item.completed) {
    settling.value.set(item.id, window.setTimeout(() => settling.value.delete(item.id), 400))
  } else settling.value.delete(item.id)
  if (!item.completed) hidden.value.delete(item.group)
  const message = removeStep ? '已删除子待办' : step && before === item.completed
    ? (step.completed ? '已完成子待办' : '已恢复子待办') : (item.completed ? '已完成待办' : '已恢复待办')
  emit('undo', message, () => {
    if (removeStep && step) item.steps.splice(removedAt, 0, step)
    previous.forEach((completed, child) => { child.completed = completed })
    item.completed = before && item.steps.every(child => child.completed)
    window.clearTimeout(settling.value.get(item.id))
    settling.value.delete(item.id)
    hidden.value.delete(item.completed ? historyKey : item.group)
  })
}

const manager = ref<HTMLDialogElement>()
const nameInput = ref<HTMLInputElement>()
const original = ref('')
const groupName = ref('')
const error = ref('')
const count = (name: string) => board.value.tasks.filter(item => item.group === name).length
function manage(name = '') {
  original.value = groupName.value = name
  error.value = ''
  manager.value?.showModal()
  void nextTick(() => nameInput.value?.select())
}
function saveGroup() {
  const name = groupName.value.trim()
  if (!name || name === '已完成' || (name !== original.value && board.value.groups.includes(name))) {
    error.value = name ? '已有同名分组，请换一个名称' : '请输入分组名称'
    nameInput.value?.focus()
    return
  }
  if (original.value) {
    const old = original.value
    board.value.groups.splice(board.value.groups.indexOf(old), 1, name)
    for (const item of board.value.tasks) if (item.group === old) item.group = name
    if (destination.value === old) destination.value = name
    if (folded.value.delete(old)) folded.value.add(name)
    manager.value?.close()
  } else {
    board.value.groups.splice(-1, 0, name)
    manager.value?.close()
    clearFilters()
    prepare(name)
    void nextTick(() => document.querySelector('.new-group')?.scrollIntoView({ block: 'nearest' }))
  }
}
function removeGroup(name: string) {
  if (count(name)) return
  board.value.groups = board.value.groups.filter(value => value !== name)
  if (destination.value === name) destination.value = inbox
  folded.value.delete(name)
  manage()
}
</script>

<template>
  <section class="pane tasks" aria-label="待办事项">
    <Teleport to="body"><Comparison v-show="!variant"/></Teleport>
    <div class="widget-toolbar">
      <div class="paper progress" title="清单进度只统计主待办">
        <div><b>主待办进度</b><strong>{{ done }} / {{ board.tasks.length }}</strong></div>
        <div class="ring" :style="{ '--task-ratio': done / (board.tasks.length || 1) }"><Check :size="23"/></div>
      </div>
      <form class="input-row" @submit.prevent="add">
        <div class="input-box">
          <Plus :size="15"/>
          <input ref="entry" v-model="draft" aria-label="添加待办" placeholder="添加待办，回车保存…" maxlength="300">
          <select v-model="destination" class="sort-trigger" aria-label="新待办分组" :title="'添加到「' + destination + '」'">
            <option v-for="name in board.groups" :key="name">{{ name }}</option>
          </select>
        </div>
        <button class="secondary-btn" type="button" title="新建或管理分组" aria-label="管理分组" @click="manage()">
          <FolderPlus :size="16"/>分组
        </button>
      </form>
      <label v-if="searching" class="input-box">
        <Search :size="15"/>
        <input ref="searchInput" v-model="search" aria-label="搜索待办" placeholder="搜索分组、待办、子待办或标签…" @keydown.esc="closeSearch(); entry?.focus()">
        <button class="tool-icon" aria-label="关闭搜索" @click="closeSearch(); entry?.focus()"><X :size="15"/></button>
      </label>
      <div class="filter-row">
        <div class="filter-pills" aria-label="待办标签筛选" @wheel="scrollFilters">
          <button v-for="name in ['', ...tags]" :key="name" class="filter-pill" :class="{ 'is-active': tag === name }"
            :aria-pressed="tag === name" @click="tag = tag === name ? '' : name">{{ name ? '#' + name : '全部' }}</button>
        </div>
        <select v-model="sort" class="sort-trigger" aria-label="待办排序">
          <option value="manual">手动排序</option><option value="priority">颜色优先级</option><option value="created">创建时间</option>
        </select>
      </div>
    </div>

    <div class="widget-body">
      <section v-for="group in sections" :key="group.name" class="category" :class="{ 'new-group': destination === group.name }">
        <h2>
          <button :aria-expanded="!hidden.has(group.name)" @click="toggleGroup(group.name)">
            <ChevronDown :size="15"/>
            <component v-if="!group.history" :is="group.name === inbox ? Inbox : Folder" :size="15"/>
            {{ group.history ? '已完成' : group.name }} <span>· {{ group.items.length }}</span>
          </button>
          <button v-if="!group.history" :title="'添加到「' + group.name + '」'" :aria-label="'添加到 ' + group.name" @click="prepare(group.name)"><Plus :size="17"/></button>
          <button v-else-if="!hidden.has(historyKey)" class="clear" @click="remove(board.tasks.filter(item => item.completed), true)">
            {{ filtering ? '清空全清单已完成项 (' + done + ')' : '清空已完成' }}
          </button>
        </h2>
        <SortedGroup v-show="!hidden.has(group.name)" @move="(from, to) => moveItem(board.tasks, group.items, from, to)">
          <TaskRow v-for="item in group.items" :key="item.id" :item="item" :history="group.history" :groups="board.groups" :variant="variant || 'A'"
            :manual="sort === 'manual'" :query="query" @toggle="step => toggle(item, step)" @move="name => move(item, name)"
            @remove="remove([item])" @filter="name => tag = tag === name ? '' : name" @remove-step="step => toggle(item, step, true)"/>
          <button v-if="!group.items.length" class="add-first" @click="prepare(group.name)"><Plus :size="14"/>添加待办</button>
        </SortedGroup>
      </section>
      <p v-if="!sections.length" class="empty-state">没有符合条件的待办。<button class="link-btn" @click="clearFilters">清除筛选</button></p>
    </div>

    <dialog ref="manager" class="panel-menu" aria-label="管理分组" @click.self="manager?.close()">
      <form @submit.prevent="saveGroup">
        <header class="drawer-header"><h2>管理分组</h2><button type="button" class="icon-btn" aria-label="关闭" @click="manager?.close()"><X :size="16"/></button></header>
        <div class="groups">
          <div class="group-line" v-for="name in board.groups.slice(0, -1)" :key="name">
            <Folder :size="15"/><span>{{ name }} · {{ count(name) }}</span>
            <button type="button" class="icon-btn" :aria-label="'重命名 ' + name" @click="manage(name)"><Pencil :size="15"/></button>
            <button type="button" class="icon-btn" :aria-label="'删除分组 ' + name" title="仅可移除空分组" :disabled="!!count(name)" @click="removeGroup(name)"><Trash2 :size="15"/></button>
          </div>
        </div>
        <small>数量包含已完成待办。只有空分组可以删除。</small>
        <label class="field">分组名称<input ref="nameInput" v-model="groupName" autofocus maxlength="30" placeholder="例如 读书计划" @input="error = ''"></label>
        <p v-if="error" class="form-error" role="alert">{{ error }}</p>
        <div class="drawer-actions">
          <button type="button" class="secondary-btn" @click="original ? manage() : manager?.close()">取消</button>
          <button class="btn-primary">{{ original ? '保存名称' : '新建分组' }}</button>
        </div>
      </form>
    </dialog>
  </section>
</template>

<style scoped>
.input-box .sort-trigger { border-left:1px solid var(--border-subtle); border-radius:0; max-width:88px; margin-right:-5px; text-overflow:ellipsis }
.input-row .secondary-btn { height:36px; font-size:13px }
.widget-body { gap:8px; padding-top:0 }
.category h2 { margin:0 0 3px; gap:2px }
.category h2 button { padding:0 5px; border-radius:6px }
.category h2 button[aria-expanded=false] :deep(svg + svg) { transform:none }
.category h2 button:hover,.add-first:hover { background:var(--surface-pill) }
.category h2 span { color:var(--sub); font-size:12px; font-weight:400; white-space:nowrap; font-variant-numeric:tabular-nums }
.category h2 .clear { font-size:12px; font-weight:400 }
.card-list { grid-template-columns:minmax(0, 1fr) }
.add-first { display:flex; align-items:center; gap:6px; border:0; background:none; color:var(--sub); padding:12px; cursor:pointer; font-size:13px }
.groups { max-height:33dvh; overflow:auto; border-radius:8px }
.group-line svg { flex:none }
small { display:block; color:var(--sub); margin-top:7px }
</style>
