<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { Check, ChevronDown, Ellipsis, Folder, GripVertical, ListPlus, Pencil, Pin, Plus, Trash2, X } from 'lucide-vue-next'
import { colors, parseTodo } from '../../src/model'
import type { Step, Task } from './sample'

const props = defineProps<{ item: Task, groups: string[], history: boolean, manual: boolean, query: string }>()
const emit = defineEmits<{
  toggle: [step?: Step], move: [name: string], remove: [], filter: [name: string],
  removeStep: [step: Step]
}>()
const menu = ref<HTMLDialogElement>()
const stepInput = ref<HTMLInputElement>()
const editing = ref('')
const text = ref('')
const checked = computed(() => props.item.steps.filter(child => child.completed).length)
const match = computed(() => !!props.query && props.item.steps.some(step => step.title.toLowerCase().includes(props.query)))
const expanded = computed(() => props.query ? searchOpen.value : props.item.expanded)
const searchOpen = ref(false)
watch(() => props.query, () => { searchOpen.value = match.value || props.item.expanded }, { immediate: true })

function expand(value: boolean) {
  if (props.query) searchOpen.value = value
  else props.item.expanded = value
}
function edit(target: Step) {
  menu.value?.close()
  editing.value = target.id
  text.value = target === props.item ? [target.title, ...props.item.tags.map(name => '#' + name)].join(' ') : target.title
  void nextTick(() => document.getElementById(props.item.id)?.querySelector<HTMLInputElement>('.inline-edit')?.select())
}
function finish(target: Step, save: boolean) {
  if (editing.value !== target.id) return
  if (save && text.value.trim()) {
    if (target === props.item) {
      const parsed = parseTodo(text.value)
      if (parsed.title) Object.assign(props.item, parsed)
    } else target.title = text.value.trim()
  }
  editing.value = ''
}
function startStep() {
  menu.value?.close()
  expand(true)
  props.item.stepDraft ??= ''
  void nextTick(() => stepInput.value?.focus())
}
function cancelStep() {
  props.item.stepDraft = undefined
  void nextTick(() => document.getElementById(props.item.id)?.querySelector<HTMLButtonElement>('.add-step, .first-step')?.focus())
}
function addStep() {
  const title = props.item.stepDraft?.trim()
  if (!title) return
  props.item.steps.push({ id: crypto.randomUUID(), title, completed: false })
  props.item.stepDraft = ''
  void nextTick(() => {
    stepInput.value?.focus()
    stepInput.value?.scrollIntoView({ block: 'nearest' })
  })
}
</script>

<template>
  <article :id="item.id" class="task-row sortable-item" :data-pin="String(item.pinned)" @contextmenu.prevent="menu?.showModal()">
    <div class="todo-card" :data-color="item.color" :class="{ 'is-completed': item.completed }">
      <input class="todo-checkbox" type="checkbox" :checked="item.completed" :indeterminate="!!checked && !item.completed"
        :aria-label="(item.completed ? '恢复 ' : '完成 ') + item.title"
        :title="item.steps.length ? (item.completed ? '恢复主待办和全部子待办' : '完成主待办和全部子待办') : item.title" @change="emit('toggle')">
      <Pin v-if="item.pinned" class="pin-mark" fill="currentColor" :size="12" aria-label="已置顶"/>
      <input v-if="editing === item.id" v-model="text" class="inline-edit" aria-label="编辑待办及标签" maxlength="600"
        @keydown.enter="!$event.isComposing && finish(item, true)" @keydown.esc="finish(item, false)" @blur="finish(item, true)">
      <div v-else class="todo-content">
        <div class="todo-title" tabindex="0" title="双击编辑待办及标签" @dblclick="edit(item)" @keydown.enter="edit(item)">{{ item.title }}</div>
        <span v-if="history" class="origin">{{ item.group }}</span>
        <button v-for="name in item.tags" :key="name" class="tag-chip" @click="emit('filter', name)">#{{ name }}</button>
      </div>
      <span v-if="manual && !history" class="drag-handle" title="组内排序"><GripVertical :size="14"/></span>
      <button v-if="item.steps.length" class="step-count" :aria-expanded="expanded"
        :aria-label="item.title + '，子待办已完成 ' + checked + '/' + item.steps.length" @click="expand(!expanded)">
        {{ checked }}/{{ item.steps.length }}<ChevronDown :size="14"/>
      </button>
      <button v-else-if="!history" class="icon-btn first-step" :aria-label="'为 ' + item.title + ' 添加子待办'" title="添加子待办" @click="startStep"><ListPlus :size="16"/></button>
      <button class="icon-btn" :aria-label="'更多操作 ' + item.title" aria-haspopup="dialog" title="更多操作" @click="menu?.showModal()"><Ellipsis :size="17"/></button>
    </div>

    <div v-if="expanded && (item.steps.length || item.stepDraft !== undefined)" class="steps">
      <div v-for="step in item.steps" :key="step.id" class="step" :class="{ matched: query && step.title.toLowerCase().includes(query) }">
        <input class="todo-checkbox" type="checkbox" :checked="step.completed" :aria-label="(step.completed ? '恢复 ' : '完成 ') + step.title" @change="emit('toggle', step)">
        <input v-if="editing === step.id" v-model="text" class="inline-edit" maxlength="300" aria-label="编辑子待办"
          @keydown.enter="!$event.isComposing && finish(step, true)" @keydown.esc="finish(step, false)" @blur="finish(step, true)">
        <span v-else tabindex="0" :class="{ done: step.completed }" title="双击编辑子待办" @dblclick="edit(step)" @keydown.enter="edit(step)">{{ step.title }}</span>
        <button v-if="!item.completed" class="icon-btn remove" :aria-label="'删除子待办 ' + step.title" title="删除子待办" @click="emit('removeStep', step)"><X :size="14"/></button>
      </div>
      <form v-if="item.stepDraft !== undefined && !item.completed" class="step compose" @submit.prevent="addStep" @keydown.esc.prevent="cancelStep">
        <label class="input-box"><input ref="stepInput" v-model="item.stepDraft" maxlength="300" aria-label="子待办内容" placeholder="输入子待办，回车添加"></label>
        <button class="icon-btn" aria-label="保存子待办" :disabled="!item.stepDraft.trim()"><Check :size="16"/></button>
        <button type="button" class="icon-btn" aria-label="取消添加子待办" @click="cancelStep"><X :size="15"/></button>
      </form>
      <button v-else-if="!item.completed" class="step add-step" @click="startStep"><Plus :size="15"/>添加子待办</button>
    </div>

    <dialog ref="menu" class="panel-menu" aria-label="待办操作" @click.self="menu?.close()">
      <header class="drawer-header"><h2>{{ item.title }}</h2><button class="icon-btn" aria-label="关闭" @click="menu?.close()"><X :size="16"/></button></header>
      <button v-if="!item.completed" class="panel-option" @click="startStep"><ListPlus :size="16"/>添加子待办</button>
      <button class="panel-option" @click="edit(item)"><Pencil :size="16"/>编辑待办及标签</button>
      <button v-if="!history" class="panel-option" @click="item.pinned = !item.pinned; menu?.close()"><Pin :size="16"/>{{ item.pinned ? '取消置顶' : '组内置顶' }}</button>
      <div class="preset-row">
        高亮色
        <div class="color-dots">
          <button v-for="choice in colors" :key="choice.label" class="color-dot" :data-color="choice.value || 'none'"
            :class="{ selected: choice.value === item.color }" :aria-label="choice.label" :title="choice.label" @click="item.color = choice.value"/>
        </div>
      </div>
      <h3>移动到分组</h3>
      <button v-for="name in groups" :key="name" class="panel-option" :aria-pressed="item.group === name"
        @click="menu?.close(); item.group !== name && emit('move', name)"><Folder :size="15"/>{{ name }}<Check v-if="item.group === name" :size="16"/></button>
      <button class="panel-option delete" @click="menu?.close(); emit('remove')"><Trash2 :size="15"/>删除待办{{ item.steps.length ? '及 ' + item.steps.length + ' 项子待办' : '' }}</button>
    </dialog>
  </article>
</template>

<style scoped>
.task-row + .task-row { border-top:1px solid var(--border-subtle) }
.tasks .todo-card { gap:6px; padding-right:6px }
.todo-card .icon-btn { flex:none }
.todo-checkbox:indeterminate { background:var(--soft); border-color:var(--accent-primary) }
.todo-checkbox:indeterminate::after { content:""; width:9px; height:2px; background:var(--accent-primary); border-radius:2px }
.todo-title,.step span,.origin,.panel-option,h2 { overflow-wrap:anywhere }
.todo-title { border-radius:5px }
.origin { font-size:12px; color:var(--sub) }
.drag-handle { display:grid; place-items:center; width:14px; min-height:28px; cursor:grab; opacity:0; color:var(--sub) }
.todo-card:is(:hover,:focus-within) .drag-handle,.step:is(:hover,:focus-within) .remove { opacity:1 }
.step-count,.add-step { display:inline-flex; align-items:center; gap:4px; background:none; border:0; color:var(--sub); cursor:pointer; border-radius:6px }
.step-count { font-size:12px; padding:4px 5px; font-variant-numeric:tabular-nums; white-space:nowrap; line-height:1.5; background:var(--surface-pill) }
.step-count[aria-expanded=true],.step-count:hover,.add-step:hover,.matched { background:var(--soft); color:var(--accent-primary) }
.step-count[aria-expanded=false] svg { transform:rotate(-90deg) }
.steps { margin:-2px 6px 6px 20px }
.step { position:relative; display:flex; align-items:center; min-height:33px; padding:2px 0 2px 17px; gap:8px; font-size:13px; border-radius:6px }
.step::before,.step::after { content:""; position:absolute; left:0; border-left:1px solid var(--border-subtle) }
.step::before { top:-1px; bottom:50%; width:11px; border-bottom:1px solid var(--border-subtle); border-bottom-left-radius:5px }
.step:not(:last-child)::after { inset:calc(50% - 5px) auto 0 0 }
.step .todo-checkbox { width:15px; height:15px; border-radius:4px }
.step span { flex:1; min-width:0; border-radius:4px }
.done { color:var(--sub); text-decoration:line-through }
.remove { opacity:0; flex:none }
.compose { gap:3px }
.compose .input-box { flex:1 }
.panel-menu { max-width:300px }
.panel-menu h2 { max-height:4.5em; overflow:auto }
.panel-menu svg,.drawer-header button { flex:none }
.panel-option svg:last-child:not(:first-child) { margin-left:auto }
.preset-row { padding:7px }
.color-dots { gap:10px }
h3,.delete { border-top:1px solid var(--border-subtle); margin:8px 0 0 }
h3 { font-size:12px; padding:9px 7px 5px; color:var(--sub) }
.delete { color:#a23228 }
[data-theme=dark] .delete { color:#ffaba1 }
</style>
