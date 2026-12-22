<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { Check, ChevronDown, ChevronLeft, ChevronRight, Ellipsis, Folder, GripVertical, ListPlus, Pencil, Pin, Plus, Trash2, X } from 'lucide-vue-next'
import { colors, parseTodo } from '../../src/model'
import type { Step, Task } from './sample'
import type { Variant } from './variants'

const props = defineProps<{ item: Task, groups: string[], history: boolean, manual: boolean, query: string, variant: Variant, demo?: boolean }>()
const emit = defineEmits<{
  toggle: [step?: Step], move: [name: string], remove: [], filter: [name: string],
  removeStep: [step: Step]
}>()
const menu = ref<HTMLDialogElement>()
const stepInput = ref<HTMLInputElement>()
const editing = ref('')
const text = ref('')
const checked = computed(() => props.item.steps.filter(child => child.completed).length)
const firstOpen = computed(() => props.item.steps.find(step => !step.completed))
const selected = ref<Step>()
const current = computed(() => {
  const steps = props.item.steps
  if (selected.value && steps.includes(selected.value)) return selected.value
  return firstOpen.value ?? steps.at(-1)
})
const visibleSteps = computed(() => props.variant === 'C' && current.value ? [current.value] : props.item.steps)
function browse(delta: number) {
  const steps = props.item.steps
  const index = steps.indexOf(current.value!)
  selected.value = steps[(index + delta + steps.length) % steps.length]
}
function checkStep(step: Step) {
  emit('toggle', step)
  if (props.variant === 'C') {
    selected.value = undefined
    void nextTick(() => document.getElementById(props.item.id)?.querySelector<HTMLInputElement>('.step .todo-checkbox')?.focus({ preventScroll: true }))
  }
}
const match = computed(() => !!props.query && props.item.steps.some(step => step.title.toLowerCase().includes(props.query)))
const expanded = computed(() => props.query ? searchOpen.value : props.item.expanded)
const searchOpen = ref(false)
watch(() => props.query, value => {
  searchOpen.value = match.value || props.item.expanded
  selected.value = value ? props.item.steps.find(step => step.title.toLowerCase().includes(value)) : undefined
}, { immediate: true })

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
  if (props.variant === 'C') selected.value = props.item.steps.at(-1)
  props.item.stepDraft = ''
  void nextTick(() => {
    stepInput.value?.focus()
    stepInput.value?.scrollIntoView({ block: 'nearest' })
  })
}
</script>

<template>
  <article :id="item.id" class="task-row sortable-item" :data-style="variant" :data-pin="String(item.pinned)" @contextmenu.prevent="menu?.showModal()">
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
        <template v-for="name in item.tags" :key="name">
          <span v-if="demo" class="tag-chip">#{{ name }}</span>
          <button v-else class="tag-chip" @click="emit('filter', name)">#{{ name }}</button>
        </template>
      </div>
      <span v-if="manual && !history" class="drag-handle" title="组内排序"><GripVertical :size="14"/></span>
      <button v-if="item.steps.length" class="step-count" :aria-expanded="expanded"
        :aria-label="item.title + '，子待办已完成 ' + checked + '/' + item.steps.length" @click="expand(!expanded)">
        <i v-if="variant === 'A'" class="mini-ring" :style="{ '--done': checked / item.steps.length }"/>
        {{ checked }}/{{ item.steps.length }}<ChevronDown :size="14"/>
      </button>
      <button v-else-if="!history" class="icon-btn first-step" :aria-label="'为 ' + item.title + ' 添加子待办'" title="添加子待办" @click="startStep"><ListPlus :size="16"/></button>
      <button v-if="!demo" class="icon-btn" :aria-label="'更多操作 ' + item.title" aria-haspopup="dialog" title="更多操作" @click="menu?.showModal()"><Ellipsis :size="17"/></button>
      <button v-else-if="item.steps.length && !item.completed && variant !== 'E'" class="icon-btn add-step" aria-label="添加子待办" title="添加子待办" @click="startStep"><Plus :size="17"/></button>
    </div>

    <div v-if="expanded && (item.steps.length || item.stepDraft !== undefined)" class="steps">
      <div v-if="variant === 'C' && current" class="focus-nav">
        <div class="segments" aria-hidden="true">
          <i v-for="child in item.steps" :key="child.id" :class="{ filled: child.completed, active: child === current }"/>
        </div>
        <button class="icon-btn" aria-label="上一项" :disabled="item.steps.length < 2" @click="browse(-1)"><ChevronLeft :size="16"/></button>
        <span>第 {{ item.steps.indexOf(current) + 1 }} 项</span>
        <button class="icon-btn" aria-label="下一项" :disabled="item.steps.length < 2" @click="browse(1)"><ChevronRight :size="16"/></button>
      </div>
      <div v-for="step in visibleSteps" :key="step.id" class="step"
        :class="{ matched: query && step.title.toLowerCase().includes(query), complete: step.completed, current: step === firstOpen, editing: editing === step.id }">
        <input class="todo-checkbox" type="checkbox" :checked="step.completed" :data-number="item.steps.indexOf(step) + 1"
          :aria-label="(step.completed ? '恢复 ' : '完成 ') + step.title" @change="checkStep(step)">
        <small v-if="variant === 'B'" aria-hidden="true">{{ String(item.steps.indexOf(step) + 1).padStart(2, '0') }}</small>
        <input v-if="editing === step.id" v-model="text" class="inline-edit" maxlength="300" aria-label="编辑子待办"
          @keydown.enter="!$event.isComposing && finish(step, true)" @keydown.esc="finish(step, false)" @blur="finish(step, true)">
        <span v-else tabindex="0" title="双击编辑子待办" @dblclick="edit(step)" @keydown.enter="edit(step)">{{ step.title }}</span>
        <small v-if="variant === 'D' && step === firstOpen" class="now">当前</small>
        <button v-if="!item.completed" class="icon-btn remove" :aria-label="'删除子待办 ' + step.title" title="删除子待办" @click="emit('removeStep', step)"><X :size="14"/></button>
      </div>
      <form v-if="item.stepDraft !== undefined && !item.completed" class="compose" @submit.prevent="addStep" @keydown.esc.prevent="cancelStep">
        <label class="input-box"><input ref="stepInput" v-model="item.stepDraft" maxlength="300" aria-label="子待办内容" placeholder="输入子待办，回车添加"></label>
        <button class="icon-btn" aria-label="保存子待办" :disabled="!item.stepDraft.trim()"><Check :size="16"/></button>
        <button type="button" class="icon-btn" aria-label="取消添加子待办" @click="cancelStep"><X :size="15"/></button>
      </form>
      <button v-else-if="!item.completed && (!demo || variant === 'E')" class="add-step" aria-label="添加子待办" title="添加子待办" @click="startStep">
        <Plus :size="15"/><template v-if="variant !== 'E'">添加子待办</template>
      </button>
    </div>

    <dialog v-if="!demo" ref="menu" class="panel-menu" aria-label="待办操作" @click.self="menu?.close()">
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
.tasks .todo-card { gap:6px; padding-right:8px }
.todo-card:has(.step-count) .todo-title { font-weight:600 }
.todo-card:has(.step-count)::before { width:3px; top:14px; bottom:14px; border-radius:0 4px 4px 0 }
.todo-card .icon-btn { flex:none }
.todo-checkbox:indeterminate { background:var(--soft); border-color:var(--accent-primary) }
.todo-checkbox:indeterminate::after { content:""; width:9px; height:2px; background:var(--accent-primary); border-radius:2px }
.todo-title,.step span,.origin,.panel-option,h2 { overflow-wrap:anywhere }
.todo-title { border-radius:5px }
.origin { font-size:12px; color:var(--sub) }
.drag-handle { display:grid; place-items:center; width:14px; min-height:28px; cursor:grab; opacity:0; color:var(--sub) }
.todo-card:is(:hover,:focus-within) .drag-handle,.step:is(:hover,:focus-within) .remove { opacity:1 }
.step-count,.add-step { display:inline-flex; align-items:center; gap:4px; background:none; border:0; color:var(--sub); cursor:pointer; border-radius:6px }
.step-count { font-size:12px; padding:4px 5px; font-variant-numeric:tabular-nums; white-space:nowrap; line-height:1.5 }
.step-count:hover,.add-step:hover,.matched { background:var(--soft); color:var(--accent-primary) }
.step-count[aria-expanded=false] svg { transform:rotate(-90deg) }
.steps { margin:0 12px 12px; --faint:color-mix(in srgb,var(--sub) 55%,transparent); --wash:color-mix(in srgb,var(--sub) 8%,transparent) }
.step { position:relative; display:flex; align-items:center; gap:10px; font-size:13px; min-width:0; border-radius:6px }
.step .todo-checkbox { width:16px; height:16px; border-radius:50%; border-color:var(--faint); background:transparent }
.step .todo-checkbox:hover,.step .todo-checkbox:focus-visible { outline:2px solid var(--accent-primary); outline-offset:2px }
.step .todo-checkbox:checked { border-color:var(--fill); background:var(--fill) }
.step span { flex:1; min-width:0; border-radius:4px; padding-block:3px }
.complete span { color:var(--sub); text-decoration:line-through }
.remove { opacity:0; flex:none; width:22px; height:22px }
.compose { display:flex; align-items:center; gap:3px; margin-top:6px; grid-column:1/-1; flex:1 0 100%; min-width:0 }
.compose .input-box { flex:1 }
.steps .add-step { font-size:12px; min-height:28px; grid-column:1/-1; justify-self:start; margin-top:3px; padding:3px 5px; gap:7px }
.mini-ring { width:13px; height:13px; border-radius:50%; background:conic-gradient(var(--accent-primary) calc(var(--done) * 1turn),var(--border-subtle) 0); mask:radial-gradient(circle,transparent 4px,black 4.5px) }

/* A 和 C 共用浅底圆角。A 的整组子项共用一道边框，勾选圈与主标题对齐。 */
[data-style=A] .steps,[data-style=C] .steps { background:var(--wash); border-radius:9px }
[data-style=A] .steps { margin:-2px 12px 9px 24px; border:1px solid var(--border-subtle); padding:3px 8px 4px 11px }
[data-style=A] .step { min-height:31px }
[data-style=A] .step + .step::before { content:""; position:absolute; inset:0 4px auto 26px; height:1px; background:var(--border-subtle); opacity:.65 }
[data-style=A] .steps .add-step { margin-left:-5px }
[data-style=A] .compose { margin-top:2px }

/* B · 三列短卡，编辑时独占一行。 */
[data-style=B] .steps { display:grid; grid-template-columns:repeat(3,minmax(0,1fr)); gap:6px }
[data-style=B] .step { display:grid; grid-template-columns:1fr auto; align-content:start; gap:11px 4px;
  background:var(--wash); padding:10px 6px; border-radius:9px; border:1px solid var(--border-subtle) }
[data-style=B] .step.complete { background:var(--soft); border-color:transparent }
[data-style=B] .step small { justify-self:end; color:var(--sub); font:600 12px/16px "Segoe UI",sans-serif }
[data-style=B] .step :is(span,.inline-edit) { grid-column:1/-1; font-size:12px; padding-block:0 }
[data-style=B] .step .todo-checkbox { border-radius:5px }
[data-style=B] .step.editing { grid-column:1/-1 }
[data-style=B] .step .remove { position:absolute; right:4px; top:6px }
[data-style=B] .step:is(:hover,:focus-within) small { visibility:hidden }

/* C · 每次只显示一步，进度分段与浏览顺序分开。 */
[data-style=C] .steps { padding:4px 8px 8px 12px }
.focus-nav { display:flex; gap:3px; align-items:center; color:var(--sub); font-size:12px }
.segments { display:flex; flex:1; min-width:0; gap:4px; margin-right:14px; overflow:hidden }
.segments i { min-width:0; height:4px; border-radius:4px; flex:1; background:var(--border-subtle) }
.segments .active { background:var(--faint) }
.segments .filled { background:var(--fill) }
[data-style=C] .step { min-height:36px }
[data-style=C] .step span { font-size:14px; font-weight:600 }
[data-style=C] .step input[type=checkbox] { width:19px; height:19px; border-radius:6px }

/* D · 编号本身就是勾选入口。 */
[data-style=D] .steps { margin:-1px 12px 8px 28px }
[data-style=D] .step { min-height:41px; padding:5px 0 5px 8px }
[data-style=D] .step:has(+ .step)::after { content:""; width:1px; position:absolute; top:calc(50% + 12px); left:19px; height:calc(50% - 12px); background:var(--border-strong) }
[data-style=D] .step + .step::before { content:""; width:1px; position:absolute; bottom:calc(50% + 12px); left:19px; height:calc(50% - 12px); background:var(--border-strong) }
[data-style=D] .step .todo-checkbox { width:23px; height:23px }
[data-style=D] .step .todo-checkbox:not(:checked)::after { content:attr(data-number); font:600 12px/1 "Segoe UI",sans-serif; color:var(--sub) }
[data-style=D] .current { background:var(--soft); font-weight:600 }
[data-style=D] .current .todo-checkbox { border:1.5px solid var(--accent-primary) }
[data-style=D] .current .todo-checkbox::after,.now { color:var(--accent-primary) }
.now { font-size:11px; white-space:nowrap }
[data-style=D] .steps .add-step { margin-left:7px }

/* E · 短标题并排，长标题在标签内换行。 */
[data-style=E] .steps { display:flex; flex-wrap:wrap; gap:7px; align-items:center }
[data-style=E] .step { gap:6px; padding:3px 15px 3px 8px; border:1px solid var(--border-subtle); border-radius:17px; font-size:12px; max-width:100% }
[data-style=E] .step.complete { background:var(--soft); border-color:transparent }
[data-style=E] .step .todo-checkbox { width:14px; height:14px }
[data-style=E] .step.editing { flex-basis:100%; border-radius:8px }
[data-style=E] .step .remove { position:absolute; top:-6px; right:0; width:17px; height:17px; background:var(--paper-card); border:1px solid var(--border-subtle); border-radius:50% }
[data-style=E] .steps .add-step { margin:0; height:31px; width:31px; border:1px dashed var(--border-strong); border-radius:50%; justify-content:center }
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
