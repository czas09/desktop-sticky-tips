<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import {
  Bell, Check, ChevronDown, ChevronRight, GripVertical,
  NotebookPen, Pencil, Pin, Plus, Repeat, SlidersHorizontal, Tags, X,
} from 'lucide-vue-next'
import { colors, moveItem, orderAfter, parseTodo, todayDate, unique, type PriorityColor, type TodoItem } from './model'
import {
  cloneRepeatRule, defaultRepeatRule, fmtDate, HOLIDAY_YEARS_COVERED,
  isDueToRevive, isValidTime, LUNAR_DAY_NAMES, LUNAR_MONTH_NAMES,
  MON_WEEK_LABELS, nextAlarmOccurrence, nextOccurrences, repeatSummary,
  type HolidayRule, type LeapMonthPolicy, type LunarMode, type RepeatFreq, type ShortMonthPolicy, type TodoRepeatRule,
} from './schedule'
import { scrollFilters, useSorting } from './sorting'

type QuickFilter = 'all' | 'reminder' | 'repeat' | 'note'
type SortMode = 'manual' | 'alarm' | 'priority' | 'created'
type EditorDraft = {
  id?: string
  title: string
  note: string
  tags: string[]
  color: PriorityColor
  repeat: TodoRepeatRule
  alarmEnabled: boolean
  alarmTime: string
  onceDate: string
}

const props = defineProps<{ items: TodoItem[] }>()
const emit = defineEmits<{
  add: [item: TodoItem]
  clear: []
  undo: [message: string, callback: () => void]
  notify: [message: string]
}>()

const draft = ref('')
const search = ref('')
const tag = ref('')
const quickFilter = ref<QuickFilter>('all')
const sort = ref<SortMode>('manual')
const waitingOpen = ref(true)
const completedOpen = ref(true)
const expandedNotes = ref(new Set<string>())
const clock = ref(new Date())

const showSearch = ref(false)
const showPreset = ref(false)
const presetColor = ref<PriorityColor>(null)
const presetTags = ref<string[]>([])
const picker = ref<TodoItem | null>(null)
const tagQuery = ref('')
const editing = ref('')
const editValue = ref('')
const settling = ref(new Set<string>())
const editor = ref<EditorDraft | null>(null)
const editorError = ref('')
const editorTag = ref('')
const editorTagInput = ref<HTMLInputElement | null>(null)
const editorClose = ref<HTMLButtonElement | null>(null)
const editorSave = ref<HTMLButtonElement | null>(null)
let editorTrigger: HTMLElement | null = null

const list = ref<{ $el: HTMLElement } | null>(null)
const queryInput = ref<HTMLInputElement | null>(null)
const entry = ref<HTMLInputElement | null>(null)

function isRepeat(item: TodoItem) {
  return Boolean(item.repeat && item.repeat.freq !== 'none')
}

function reviveDueItems() {
  clock.value = new Date()
  let revived = 0
  for (const item of props.items) {
    if (isDueToRevive(item, clock.value)) {
      item.completed = false
      item.waitingNextAt = null
      item.updatedAt = Date.now()
      revived++
    }
  }
  if (revived > 0) emit('notify', `已到达新周期，自动激活 ${revived} 条重复待办`)
}

let reviveTimer: number | undefined
onMounted(() => {
  reviveDueItems()
  reviveTimer = window.setInterval(reviveDueItems, 30000)
  window.addEventListener('focus', reviveDueItems)
})
onBeforeUnmount(() => {
  if (reviveTimer !== undefined) window.clearInterval(reviveTimer)
  window.removeEventListener('focus', reviveDueItems)
})

const done = computed(() => props.items.filter(item => item.completed).length)
const tags = computed(() => unique(props.items.flatMap(item => item.tags)))
const availableTags = computed(() => unique([...tags.value, ...presetTags.value]))
const options = computed(() => matchingTags(tagQuery.value))
const editorOptions = computed(() => unique([...(editor.value?.tags ?? []), ...matchingTags(editorTag.value)]))
const priority: Record<string, number> = { red: 0, amber: 1, blue: 2, green: 3, purple: 4 }

const matching = computed(() => props.items.filter(item => {
  if (quickFilter.value === 'reminder' && !item.alarm?.enabled) return false
  if (quickFilter.value === 'repeat' && !isRepeat(item)) return false
  if (quickFilter.value === 'note' && !(item.note && item.note.trim())) return false
  if (tag.value && !item.tags.includes(tag.value)) return false
  const q = search.value.trim().toLowerCase()
  if (!q) return true
  return [item.title, item.note ?? '', ...item.tags].some(field => field.toLowerCase().includes(q))
}))

const active = computed(() => matching.value
  .filter(item => !item.completed || settling.value.has(item.id))
  .sort((a, b) => {
    if (a.pinned !== b.pinned) return Number(b.pinned) - Number(a.pinned)
    if (sort.value === 'alarm') {
      const ta = nextAlarmOccurrence(a, clock.value)?.at ?? Number.MAX_SAFE_INTEGER
      const tb = nextAlarmOccurrence(b, clock.value)?.at ?? Number.MAX_SAFE_INTEGER
      return ta - tb || a.order - b.order
    }
    if (sort.value === 'priority') return (priority[a.color ?? ''] ?? 5) - (priority[b.color ?? ''] ?? 5) || a.order - b.order
    return sort.value === 'created' ? b.createdAt - a.createdAt : a.order - b.order
  }))

const waiting = computed(() => matching.value
  .filter(item => item.completed && !settling.value.has(item.id) && isRepeat(item))
  .sort((a, b) => (a.waitingNextAt ?? '9999').localeCompare(b.waitingNextAt ?? '9999') || b.updatedAt - a.updatedAt))

const completed = computed(() => matching.value
  .filter(item => item.completed && !settling.value.has(item.id) && !isRepeat(item))
  .sort((a, b) => b.updatedAt - a.updatedAt))

const hasClearable = computed(() => props.items.some(item => item.completed && !isRepeat(item)))

useSorting(computed(() => list.value?.$el ?? null), (from, to) => {
  if (sort.value === 'manual') moveItem(props.items, active.value, from, to)
})

function initialTags(extra: string[] = []) {
  return unique([...presetTags.value, ...extra, ...(tag.value ? [tag.value] : [])])
}

function add() {
  const parsed = parseTodo(draft.value)
  if (!parsed.title) return
  const now = Date.now()
  emit('add', {
    id: crypto.randomUUID(),
    title: parsed.title,
    note: '',
    tags: initialTags(parsed.tags),
    color: presetColor.value,
    completed: false,
    pinned: false,
    order: orderAfter(props.items),
    createdAt: now,
    updatedAt: now,
  })
  draft.value = ''
  search.value = ''
  showPreset.value = false
}

function toggle(item: TodoItem) {
  const now = new Date()
  if (item.completed) {
    item.completed = false
    item.waitingNextAt = null
    item.updatedAt = now.getTime()
    settling.value.delete(item.id)
    return
  }
  item.completed = true
  item.updatedAt = now.getTime()
  settling.value.add(item.id)
  if (isRepeat(item)) {
    const next = nextOccurrences(item, now, 1, true)[0]
    item.waitingNextAt = next?.dateStr ?? null
    const label = item.waitingNextAt ? `${item.waitingNextAt.slice(5)} 00:00` : '下一周期'
    window.setTimeout(() => settling.value.delete(item.id), 400)
    emit('undo', `已打卡 · 将在 ${label} 自动激活`, () => {
      item.completed = false
      item.waitingNextAt = null
      item.updatedAt = Date.now()
      settling.value.delete(item.id)
    })
  } else {
    window.setTimeout(() => settling.value.delete(item.id), 400)
    emit('undo', '已完成待办', () => {
      item.completed = false
      item.updatedAt = Date.now()
      settling.value.delete(item.id)
    })
  }
}

function color(item: TodoItem, value: PriorityColor) {
  item.color = value
  item.updatedAt = Date.now()
}

function toggleNote(id: string) {
  const next = new Set(expandedNotes.value)
  if (next.has(id)) next.delete(id)
  else next.add(id)
  expandedNotes.value = next
}

function updateNote(item: TodoItem, value: string) {
  item.note = value
  item.updatedAt = Date.now()
}

function toggleFilter(name: string) {
  tag.value = tag.value === name ? '' : name
}

function setQuickFilter(mode: QuickFilter) {
  quickFilter.value = quickFilter.value === mode && mode !== 'all' ? 'all' : mode
}

function tagName(input: string) {
  return input.trim().replace(/^[#＃]+/u, '').trim()
}

function matchingTags(input: string) {
  const query = tagName(input).toLowerCase()
  return availableTags.value.filter(name => name.toLowerCase().includes(query))
}

function toggleTag(selected: string[], name: string) {
  return selected.includes(name) ? selected.filter(value => value !== name) : [...selected, name]
}

function setTags(name: string, target = picker.value) {
  name = tagName(name)
  if (!name) return
  const next = toggleTag(target?.tags ?? presetTags.value, name)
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

/* ===== 待办详情编辑框 ===== */
const freqOptions: { value: RepeatFreq, label: string }[] = [
  { value: 'none', label: '不重复' },
  { value: 'daily', label: '按天' },
  { value: 'weekly', label: '按周' },
  { value: 'monthly', label: '按月' },
  { value: 'yearly', label: '按年' },
  { value: 'lunar', label: '农历' },
]

function openEditor(item?: TodoItem) {
  editorTrigger = document.activeElement as HTMLElement
  editorError.value = ''
  editorTag.value = ''
  // 新建弹窗默认「不重复 + 关闭提醒」，用户只填标题即可保存
  editor.value = item
    ? {
        id: item.id,
        title: item.title,
        note: item.note ?? '',
        tags: [...item.tags],
        color: item.color,
        repeat: cloneRepeatRule(item.repeat),
        alarmEnabled: Boolean(item.alarm?.enabled),
        alarmTime: item.alarm?.time || '09:00',
        onceDate: item.onceDate || todayDate(clock.value),
      }
    : {
        title: '',
        note: '',
        tags: initialTags(),
        color: presetColor.value,
        repeat: defaultRepeatRule(),
        alarmEnabled: false,
        alarmTime: '09:00',
        onceDate: todayDate(clock.value),
      }
}

function closeEditor() {
  editor.value = null
  editorError.value = ''
  void nextTick(() => {
    const trigger = editorTrigger?.isConnected ? editorTrigger : entry.value
    trigger?.focus({ preventScroll: true })
    editorTrigger = null
  })
}

function addEditorTag() {
  const form = editor.value
  const name = tagName(editorTag.value)
  if (!form || !name) return
  if (!form.tags.includes(name)) form.tags.push(name)
  editorTag.value = ''
  editorTagInput.value?.focus()
}

async function toggleEditorTag(name: string, event: MouseEvent) {
  const form = editor.value
  if (!form) return
  const button = event.currentTarget as HTMLButtonElement
  form.tags = toggleTag(form.tags, name)
  editorTag.value = ''
  // 选中的标签会移到前面，取消未保存的新标签时按钮会消失。
  await nextTick()
  const target = button.isConnected ? button : editorTagInput.value
  target?.focus()
}

function onEditorTagEnter(event: KeyboardEvent) {
  if (event.isComposing) return
  event.preventDefault()
  addEditorTag()
}

function toggleWeekDay(day: number) {
  const form = editor.value
  if (!form) return
  const set = new Set(form.repeat.weekDays)
  if (set.has(day)) {
    if (set.size > 1) set.delete(day)
  } else {
    set.add(day)
  }
  form.repeat.weekDays = [...set].sort((a, b) => a - b)
}

function toggleMonthDay(day: number) {
  const form = editor.value
  if (!form) return
  const list = form.repeat.monthDays
  form.repeat.monthDays = list.includes(day) ? list.filter(v => v !== day) : [...list, day].sort((a, b) => a - b)
}

function toggleLunarDay(day: number) {
  const form = editor.value
  if (!form) return
  const list = form.repeat.lunarDays
  form.repeat.lunarDays = list.includes(day) ? list.filter(v => v !== day) : [...list, day].sort((a, b) => a - b)
}

const editorPreview = computed(() => {
  const form = editor.value
  if (!form) return []
  return nextOccurrences({ repeat: form.repeat, onceDate: form.onceDate }, clock.value, 3, false)
})

function saveEditor() {
  const form = editor.value
  if (!form) return
  const title = form.title.trim()
  if (!title) { editorError.value = '请填写待办标题'; return }
  if (form.alarmEnabled && !isValidTime(form.alarmTime)) { editorError.value = '请输入有效的提醒时间（HH:mm）'; return }
  if (form.repeat.freq === 'weekly' && !form.repeat.weekDays.length) { editorError.value = '请至少选择一个星期'; return }
  if (form.repeat.freq === 'monthly' && !form.repeat.monthDays.length && !form.repeat.monthEnd) { editorError.value = '请至少选择一个公历日期或「月末」'; return }
  if (form.repeat.freq === 'yearly' && !/^(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])$/.test(form.repeat.yearDay.trim())) {
    editorError.value = '请输入有效的公历月日，例如 05-01'
    return
  }
  if (form.repeat.freq === 'lunar' && form.repeat.lunarMode === 'monthly' && !form.repeat.lunarDays.length && !form.repeat.lunarEnd) {
    editorError.value = '请至少选择一个农历日期或「月末」'
    return
  }

  const now = Date.now()
  const existing = form.id ? props.items.find(item => item.id === form.id) : undefined
  const pendingTag = tagName(editorTag.value)
  const patch = {
    title,
    note: form.note,
    tags: pendingTag ? unique([...form.tags, pendingTag]) : form.tags,
    color: form.color,
    repeat: cloneRepeatRule(form.repeat),
    alarm: { enabled: form.alarmEnabled, time: form.alarmTime.trim() || '09:00' },
    onceDate: form.repeat.freq === 'none' ? form.onceDate : undefined,
    updatedAt: now,
  }
  if (existing) {
    Object.assign(existing, patch)
    if (tag.value && !tags.value.includes(tag.value)) tag.value = ''
    if (existing.repeat?.freq === 'none') existing.waitingNextAt = null
    emit('notify', '待办已更新')
  } else {
    emit('add', {
      id: crypto.randomUUID(),
      ...patch,
      completed: false,
      pinned: false,
      order: orderAfter(props.items),
      createdAt: now,
      lastFiredAt: 0,
    })
  }
  closeEditor()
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
        <div><b>清单进度</b><strong>{{ done }} / {{ items.length }}</strong></div>
        <div class="ring" :style="{ '--task-ratio': done / (items.length || 1) }"><Check :size="23" /></div>
      </div>

      <form class="input-row" @submit.prevent="add">
        <label class="input-box"><Plus :size="15" /><input ref="entry" v-model="draft" aria-label="添加待办" placeholder="添加待办，回车保存（可带 #标签）…" maxlength="300"></label>
        <button class="icon-btn toolbar-icon" type="button" title="预设高亮色和标签" aria-label="预设高亮色和标签" :aria-expanded="showPreset" @click="showPreset = !showPreset; tagQuery = ''"><SlidersHorizontal :size="16" /></button>
        <button class="btn-primary quick-rule-btn" type="button" title="新建待办（可选标签、颜色、备注、周期与提醒）" @click="openEditor()">＋ 规则</button>
      </form>

      <div v-if="showPreset" class="inline-popover">
        <div class="preset-row"><strong>高亮色</strong><div class="color-dots">
          <button v-for="choice in colors" :key="choice.label" class="color-dot" :class="{ selected: presetColor === choice.value }" :data-color="choice.value || 'none'" :title="choice.label" :aria-label="choice.label" :aria-pressed="presetColor === choice.value" @click="presetColor = choice.value" />
        </div></div>
        <form class="tag-entry" @submit.prevent="setTags(tagQuery)"><input v-model="tagQuery" placeholder="搜索或新建预设标签" maxlength="30" aria-label="搜索或新建预设标签"><button class="link-btn">添加</button></form>
        <div class="tag-choices"><button v-for="name in options" :key="name" class="filter-pill" :class="{ 'is-active': presetTags.includes(name) }" :aria-pressed="presetTags.includes(name)" @click="setTags(name)">#{{ name }}{{ presetTags.includes(name) ? ' ×' : '' }}</button></div>
      </div>

      <label v-if="showSearch" class="input-box search-line"><input ref="queryInput" v-model="search" placeholder="搜索待办、备注或标签…" aria-label="搜索待办" @keydown.esc="showSearch = false; search = ''; entry?.focus()"></label>

      <div class="filter-row">
        <div class="filter-pills" aria-label="待办筛选" @wheel="scrollFilters">
          <button class="filter-pill" :class="{ 'is-active': quickFilter === 'all' && !tag }" @click="quickFilter = 'all'; tag = ''">全部</button>
          <button class="filter-pill" :class="{ 'is-active': quickFilter === 'reminder' }" @click="setQuickFilter('reminder')">提醒</button>
          <button class="filter-pill" :class="{ 'is-active': quickFilter === 'repeat' }" @click="setQuickFilter('repeat')">周期</button>
          <button class="filter-pill" :class="{ 'is-active': quickFilter === 'note' }" @click="setQuickFilter('note')">备注</button>
          <button v-for="name in tags" :key="name" class="filter-pill" :class="{ 'is-active': tag === name }" @click="toggleFilter(name)">#{{ name }}</button>
        </div>
        <select v-model="sort" class="sort-trigger" aria-label="待办排序">
          <option value="manual">手动排序</option>
          <option value="alarm">下次提醒</option>
          <option value="priority">颜色优先级</option>
          <option value="created">创建时间</option>
        </select>
      </div>
    </div>

    <div class="widget-body">
      <h2 class="section-title">待处理 · {{ active.length }}</h2>
      <TransitionGroup tag="div" name="task" class="card-list" ref="list">
        <article
          v-for="item in active"
          :key="item.id"
          :data-todo-id="item.id"
          class="todo-card sortable-item"
          :data-pin="String(item.pinned)"
          :class="{ 'is-completed': item.completed }"
          :data-color="item.color"
          @contextmenu.prevent="picker = item; tagQuery = ''"
        >
          <div class="todo-main">
            <input class="todo-checkbox" type="checkbox" :checked="item.completed" :aria-label="`完成 ${item.title}`" @change="toggle(item)">
            <div class="todo-content">
              <input v-if="editing === item.id" v-model="editValue" class="inline-edit" maxlength="300" aria-label="编辑待办" @keydown.enter="!$event.isComposing && finishEdit(item, true)" @keydown.esc="finishEdit(item, false)" @blur="finishEdit(item, true)">
              <div v-else class="todo-title" tabindex="0" title="双击编辑标题" @dblclick="startEdit(item, $event)" @keydown.enter="startEdit(item, $event)">{{ item.title }}</div>

              <div v-if="item.alarm?.enabled || isRepeat(item) || item.note?.trim() || expandedNotes.has(item.id) || item.tags.length" class="todo-meta">
                <span v-if="item.alarm?.enabled" class="todo-badge is-alarm"><Bell :size="11" />{{ item.alarm.time }}</span>
                <span v-if="isRepeat(item)" class="todo-badge"><Repeat :size="11" />{{ repeatSummary(item.repeat) }}</span>
                <button v-if="item.note?.trim() || expandedNotes.has(item.id)" type="button" class="todo-badge is-btn" @click="toggleNote(item.id)"><NotebookPen :size="11" />{{ expandedNotes.has(item.id) ? '收起备注' : '备注' }}</button>
                <span v-for="name in item.tags" :key="name" class="tag-chip">
                  <button title="切换标签筛选" @click="toggleFilter(name)">#{{ name }}</button>
                  <button :aria-label="`移除标签 ${name}`" title="移除标签" @click="setTags(name, item)"><X :size="12" /></button>
                </span>
              </div>

              <div v-if="expandedNotes.has(item.id)" class="todo-note-box">
                <textarea
                  :value="item.note ?? ''"
                  rows="2"
                  placeholder="补充链接、步骤或说明…"
                  aria-label="待办备注"
                  @input="updateNote(item, ($event.target as HTMLTextAreaElement).value)"
                ></textarea>
              </div>
            </div>
          </div>

          <span v-if="item.pinned" class="pinned-indicator" title="已置顶" aria-hidden="true"><Pin :size="13" /></span>
          <div class="todo-hover-tools">
            <div class="todo-tool-row">
              <span v-if="sort === 'manual'" class="tool-icon drag-handle" title="拖动排序"><GripVertical :size="15" /></span>
              <button class="tool-icon todo-pin" title="置顶待办" :aria-label="'置顶 ' + item.title" :aria-pressed="item.pinned" @click="item.pinned = !item.pinned; item.updatedAt = Date.now()"><Pin :size="14" /></button>
              <button class="tool-icon" title="展开/收起备注" aria-label="展开或收起备注" @click="toggleNote(item.id)"><NotebookPen :size="13" /></button>
              <button class="tool-icon" title="编辑周期、提醒与备注" aria-label="编辑周期提醒与备注" @click="openEditor(item)"><Pencil :size="13" /></button>
              <button class="tool-icon add-tag" title="编辑标签" aria-label="编辑标签" @click="picker = item; tagQuery = ''"><Tags :size="13" /></button>
            </div>
            <div class="color-dots">
              <button v-for="choice in colors" :key="choice.label" class="color-dot" :data-color="choice.value || 'none'" :title="choice.label" :aria-label="choice.label" @click="color(item, choice.value)" />
            </div>
          </div>
        </article>
      </TransitionGroup>

      <p v-if="!active.length" class="empty-state">{{ search || tag || quickFilter !== 'all' ? '没有符合条件的待办' : '暂无待办，在上方添加一条' }}</p>

      <!-- 重复任务专用：已打卡 · 等待下周期 -->
      <template v-if="waiting.length">
        <div class="completed-header">
          <button class="sort-trigger completed-toggle" :aria-expanded="waitingOpen" @click="waitingOpen = !waitingOpen">
            <component :is="waitingOpen ? ChevronDown : ChevronRight" :size="14" />已打卡 · 等待下周期 ({{ waiting.length }})
          </button>
          <span class="waiting-hint">到点自动激活</span>
        </div>
        <template v-if="waitingOpen">
          <article v-for="item in waiting" :key="item.id" class="todo-card is-completed is-waiting" :data-color="item.color" @contextmenu.prevent="picker = item; tagQuery = ''">
            <div class="todo-main">
              <input class="todo-checkbox" type="checkbox" checked :aria-label="`取消打卡 ${item.title}`" @change="toggle(item)">
              <div class="todo-content">
                <div class="todo-title">{{ item.title }}</div>
                <div class="todo-meta">
                  <span class="todo-badge is-wait">下次激活 {{ item.waitingNextAt ? `${item.waitingNextAt.slice(5)} 00:00` : '下一周期' }}</span>
                  <span class="todo-badge"><Repeat :size="11" />{{ repeatSummary(item.repeat) }}</span>
                </div>
              </div>
            </div>
            <div class="todo-hover-tools">
              <div class="todo-tool-row">
                <button class="tool-icon" title="编辑周期与提醒" aria-label="编辑周期与提醒" @click="openEditor(item)"><Pencil :size="13" /></button>
              </div>
            </div>
          </article>
        </template>
      </template>

      <!-- 一次性已完成 -->
      <div class="completed-header">
        <button class="sort-trigger completed-toggle" :aria-expanded="completedOpen" @click="completedOpen = !completedOpen"><component :is="completedOpen ? ChevronDown : ChevronRight" :size="14" />已完成 ({{ completed.length }})</button>
        <button v-if="hasClearable" class="link-btn" @click="emit('clear')">清空已完成</button>
      </div>
      <template v-if="completedOpen">
        <article v-for="item in completed" :key="item.id" class="todo-card is-completed" :data-color="item.color" @contextmenu.prevent="picker = item; tagQuery = ''">
          <div class="todo-main">
            <input class="todo-checkbox" type="checkbox" checked :aria-label="`恢复 ${item.title}`" @change="toggle(item)">
            <div class="todo-content">
              <input v-if="editing === item.id" v-model="editValue" class="inline-edit" maxlength="300" aria-label="编辑待办" @keydown.enter="!$event.isComposing && finishEdit(item, true)" @keydown.esc="finishEdit(item, false)" @blur="finishEdit(item, true)">
              <div v-else class="todo-title" tabindex="0" title="双击编辑" @dblclick="startEdit(item, $event)" @keydown.enter="startEdit(item, $event)">{{ item.title }}</div>
              <div v-if="item.tags.length || item.note?.trim()" class="todo-meta">
                <button v-if="item.note?.trim()" type="button" class="todo-badge is-btn" @click="toggleNote(item.id)"><NotebookPen :size="11" />备注</button>
                <span v-for="name in item.tags" :key="name" class="tag-chip">
                  <button title="切换标签筛选" @click="toggleFilter(name)">#{{ name }}</button>
                  <button :aria-label="`移除标签 ${name}`" title="移除标签" @click="setTags(name, item)"><X :size="12" /></button>
                </span>
              </div>
              <div v-if="expandedNotes.has(item.id)" class="todo-note-box">
                <textarea :value="item.note ?? ''" rows="2" placeholder="备注…" aria-label="待办备注" @input="updateNote(item, ($event.target as HTMLTextAreaElement).value)"></textarea>
              </div>
            </div>
          </div>
          <div class="todo-hover-tools">
            <div class="todo-tool-row">
              <button class="tool-icon" title="编辑待办" aria-label="编辑待办" @click="openEditor(item)"><Pencil :size="13" /></button>
              <button class="tool-icon add-tag" title="编辑标签" aria-label="编辑标签" @click="picker = item; tagQuery = ''"><Tags :size="13" /></button>
            </div>
          </div>
        </article>
      </template>
    </div>

    <!-- 标签编辑抽屉 -->
    <div v-if="picker" class="overlay" @click.self="picker = null" @keydown.esc="picker = null">
      <section class="drawer tag-drawer" role="dialog" aria-modal="true" aria-label="编辑待办标签">
        <header class="drawer-header"><h2>编辑标签</h2><button class="link-btn" @click="picker = null">完成</button></header>
        <form class="tag-entry" @submit.prevent="setTags(tagQuery)"><input v-model="tagQuery" placeholder="搜索或新建标签" aria-label="搜索或新建标签" maxlength="30" v-focus><button class="link-btn">添加</button></form>
        <div class="tag-choices"><button v-for="name in options" :key="name" class="filter-pill" :class="{ 'is-active': picker.tags.includes(name) }" :aria-pressed="picker.tags.includes(name)" @click="setTags(name)">#{{ name }}{{ picker.tags.includes(name) ? ' ×' : '' }}</button></div>
      </section>
    </div>

    <div v-if="editor" class="overlay" @click.self="closeEditor" @keydown.esc.stop="!$event.isComposing && closeEditor()">
      <form class="drawer todo-editor" role="dialog" aria-modal="true" aria-labelledby="todo-editor-title" @submit.prevent="saveEditor">
        <header class="drawer-header">
          <h2 id="todo-editor-title">{{ editor.id ? '编辑待办' : '新建待办' }}</h2>
          <button ref="editorClose" type="button" class="icon-btn" aria-label="关闭编辑" @keydown.shift.tab.exact.prevent="editorSave?.focus()" @click="closeEditor"><X :size="17" /></button>
        </header>
        <div class="drawer-body">
          <label class="field">标题
            <input v-model="editor.title" v-focus maxlength="300" required placeholder="只填标题即可保存，其他均选填">
          </label>
          <div role="radiogroup" aria-labelledby="todo-color">
            <strong id="todo-color">颜色标记</strong>
            <div class="editor-colors">
              <label v-for="choice in colors" :key="choice.label" class="filter-pill" :class="{ 'is-active': editor.color === choice.value }">
                <input v-model="editor.color" type="radio" name="todo-color" class="color-dot" :data-color="choice.value || 'none'" :value="choice.value">
                {{ choice.label }}
              </label>
            </div>
          </div>
          <div class="field">
            <label for="todo-tag">标签 <small class="field-hint">（可多选）</small></label>
            <div class="tag-entry">
              <input id="todo-tag" ref="editorTagInput" v-model="editorTag" maxlength="30" placeholder="输入标签，回车添加" @keydown.enter="onEditorTagEnter">
              <button type="button" class="link-btn" :disabled="!tagName(editorTag)" @click="addEditorTag">添加</button>
            </div>
            <div v-if="editorOptions.length" class="choices editor-tags">
              <button
                v-for="name in editorOptions" :key="name" type="button" class="filter-pill"
                :class="{ 'is-active': editor.tags.includes(name) }" :aria-pressed="editor.tags.includes(name)"
                @click="toggleEditorTag(name, $event)"
              >#{{ name }}<span v-if="editor.tags.includes(name)" aria-hidden="true"> ×</span></button>
            </div>
          </div>
          <label class="field"><span>备注 <small class="field-hint">（选填，可放链接、流程或背景说明）</small></span>
            <textarea v-model="editor.note" rows="2" placeholder="在主列表保持简洁，需要时点击展开"></textarea>
          </label>

          <div class="field">
            <span class="field-label">重复周期 <small class="field-hint">（选填，完成后下周期起点自动激活）</small></span>
            <div class="freq-grid">
              <button
                v-for="opt in freqOptions"
                :key="opt.value"
                type="button"
                class="filter-pill freq-pill"
                :class="{ 'is-active': editor.repeat.freq === opt.value }"
                @click="editor.repeat.freq = opt.value"
              >{{ opt.label }}</button>
            </div>
          </div>

          <template v-if="editor.repeat.freq === 'weekly'">
            <div class="field">
              <span class="field-label">重复星期</span>
              <div class="choices">
                <button class="filter-pill" type="button" @click="editor.repeat.weekDays = [1, 2, 3, 4, 5]">工作日</button>
                <button class="filter-pill" type="button" @click="editor.repeat.weekDays = [1, 2, 3, 4, 5, 6, 7]">每天</button>
                <button class="filter-pill" type="button" @click="editor.repeat.weekDays = [6, 7]">周末</button>
              </div>
              <div class="day-picker">
                <button
                  v-for="(name, idx) in MON_WEEK_LABELS"
                  :key="name"
                  type="button"
                  class="alarm-day"
                  :class="{ 'is-on': editor.repeat.weekDays.includes(idx + 1) }"
                  :aria-pressed="editor.repeat.weekDays.includes(idx + 1)"
                  @click="toggleWeekDay(idx + 1)"
                >{{ name }}</button>
              </div>
            </div>
          </template>

          <template v-else-if="editor.repeat.freq === 'monthly'">
            <div class="field">
              <span class="field-label">公历几号 <small class="field-hint">（可多选）</small></span>
              <div class="month-picker">
                <button
                  v-for="day in 31"
                  :key="day"
                  type="button"
                  class="month-day"
                  :class="{ 'is-on': editor.repeat.monthDays.includes(day) }"
                  :aria-pressed="editor.repeat.monthDays.includes(day)"
                  @click="toggleMonthDay(day)"
                >{{ day }}</button>
                <button
                  type="button"
                  class="month-end"
                  :class="{ 'is-on': editor.repeat.monthEnd }"
                  :aria-pressed="editor.repeat.monthEnd"
                  @click="editor.repeat.monthEnd = !editor.repeat.monthEnd"
                ><span class="month-end-dot"></span>月末</button>
              </div>
              <select v-model="editor.repeat.shortMonth as ShortMonthPolicy" aria-label="短月策略">
                <option value="last">短月无该日（如 2 月 31）→ 取当月最后一天</option>
                <option value="skip">短月无该日 → 本月跳过</option>
              </select>
            </div>
          </template>

          <template v-else-if="editor.repeat.freq === 'yearly'">
            <label class="field">公历月日（MM-DD）
              <input v-model="editor.repeat.yearDay" maxlength="5" placeholder="例如：05-01">
            </label>
          </template>

          <template v-else-if="editor.repeat.freq === 'lunar'">
            <div class="field">
              <span class="field-label">农历规则</span>
              <div class="pair-row">
                <select v-model="editor.repeat.lunarMode as LunarMode" aria-label="农历模式">
                  <option value="monthly">按农历每月</option>
                  <option value="yearly">按农历每年</option>
                </select>
                <select v-model="editor.repeat.leapPolicy as LeapMonthPolicy" aria-label="闰月策略">
                  <option value="main">闰月：仅非闰月</option>
                  <option value="both">闰月：都触发</option>
                  <option value="leap">闰月：仅闰月</option>
                </select>
              </div>
              <template v-if="editor.repeat.lunarMode === 'yearly'">
                <div class="pair-row">
                  <select v-model.number="editor.repeat.lunarMonth" aria-label="农历月份">
                    <option v-for="(name, idx) in LUNAR_MONTH_NAMES" :key="name" :value="idx + 1">{{ name }}</option>
                  </select>
                  <select v-model.number="editor.repeat.lunarDay" aria-label="农历日期">
                    <option v-for="(name, idx) in LUNAR_DAY_NAMES" :key="name" :value="idx + 1">{{ name }}</option>
                  </select>
                </div>
              </template>
              <template v-else>
                <div class="month-picker">
                  <button
                    v-for="day in 30"
                    :key="day"
                    type="button"
                    class="month-day"
                    :class="{ 'is-on': editor.repeat.lunarDays.includes(day) }"
                    :aria-pressed="editor.repeat.lunarDays.includes(day)"
                    @click="toggleLunarDay(day)"
                  >{{ day }}</button>
                  <button
                    type="button"
                    class="month-end"
                    :class="{ 'is-on': editor.repeat.lunarEnd }"
                    :aria-pressed="editor.repeat.lunarEnd"
                    @click="editor.repeat.lunarEnd = !editor.repeat.lunarEnd"
                  ><span class="month-end-dot"></span>末</button>
                </div>
              </template>
              <select v-model="editor.repeat.lunarShortMonth as ShortMonthPolicy" aria-label="农历小月策略">
                <option value="last">小月无三十 → 取廿九（月末）</option>
                <option value="skip">小月无三十 → 本月跳过</option>
              </select>
            </div>
          </template>

          <label v-if="editor.repeat.freq !== 'none'" class="field">
            <span class="field-label">法定节假日与调休 <small class="field-hint">已内置 {{ HOLIDAY_YEARS_COVERED }}</small></span>
            <select v-model="editor.repeat.holiday as HolidayRule" aria-label="节假日与调休策略">
              <option value="ignore">所有日期（含周末和法定节假日）</option>
              <option value="cn_workday">仅中国工作日（跳过法定假 + 含调休补班）</option>
              <option value="cn_restday">仅休息日与法定节假日（排除调休补班）</option>
              <option value="shift_next">遇节假日/休息日顺延至下一工作日</option>
              <option value="shift_prev">遇节假日/休息日提前至上一工作日</option>
            </select>
          </label>

          <label class="setting-line">到点系统提醒<input v-model="editor.alarmEnabled" class="todo-checkbox" type="checkbox"></label>
          <div v-if="editor.alarmEnabled" class="pair-row">
            <label class="field">提醒时间
              <input v-model="editor.alarmTime" type="time" aria-label="提醒时间">
            </label>
            <label v-if="editor.repeat.freq === 'none'" class="field">触发日期
              <input v-model="editor.onceDate" type="date" :min="fmtDate(clock)" aria-label="触发日期">
            </label>
          </div>

          <div v-if="editorPreview.length" class="schedule-preview">
            <div class="schedule-preview-title">接下来 {{ editorPreview.length }} 次激活预览</div>
            <ul>
              <li v-for="occ in editorPreview" :key="occ.dateStr">
                <span>{{ occ.dateStr }} {{ occ.weekday }} <small>({{ occ.lunar.monthName }}{{ occ.lunar.dayName }})</small></span>
                <span class="preview-tags">
                  <span v-if="occ.shifted" class="todo-badge is-workday">{{ occ.shifted }}</span>
                  <span v-if="occ.holiday" class="todo-badge" :class="occ.holiday.type === 'holiday' ? 'is-holiday' : 'is-workday'">{{ occ.holiday.name }}·{{ occ.holiday.type === 'holiday' ? '休' : '班' }}</span>
                  <strong v-if="editor.alarmEnabled" class="preview-clock">{{ editor.alarmTime }}</strong>
                </span>
              </li>
            </ul>
          </div>
        </div>
        <p v-if="editorError" class="form-error" role="alert">{{ editorError }}</p>
        <div class="drawer-actions">
          <button type="button" class="secondary-btn" @click="closeEditor">取消</button>
          <button ref="editorSave" class="btn-primary" @keydown.tab.exact.prevent="editorClose?.focus()"><Check :size="14" style="margin-right:4px" />保存</button>
        </div>
      </form>
    </div>
  </section>
</template>

<style scoped>
.quick-rule-btn { flex-shrink: 0; padding: 0 9px; font-size: 12px; }

.tag-chip {
  min-height: 20px;
  padding: 2px 3px 2px 7px;
  border-radius: 10px;
  font-size: 11px;
  line-height: 1.35;
  display: inline-flex;
  align-items: center;
  gap: 1px;
}
.tag-chip button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 16px;
  min-height: 16px;
  padding: 0;
  border: 0;
  background: transparent;
  color: inherit;
  cursor: pointer;
}
.tag-chip button:hover { color: var(--accent-primary); }

.todo-badge {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  height: 20px;
  padding: 0 7px;
  border-radius: 999px;
  background: var(--soft);
  color: var(--sub);
  font-size: 11px;
  line-height: 1;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}
.todo-badge.is-alarm { color: var(--accent-primary); font-weight: 600; }
.todo-badge.is-btn { border: 0; cursor: pointer; font-family: inherit; }
.todo-badge.is-btn:hover { color: var(--ink); }
.todo-badge.is-wait { color: var(--accent-primary); }
.todo-badge.is-holiday { background: rgba(180, 35, 24, 0.12); color: #b42318; }
.todo-badge.is-workday { background: rgba(29, 78, 216, 0.12); color: #1d4ed8; }
:global([data-theme="dark"]) .todo-badge.is-holiday { background: rgba(248, 113, 113, 0.16); color: #fca5a5; }
:global([data-theme="dark"]) .todo-badge.is-workday { background: rgba(96, 165, 250, 0.16); color: #93c5fd; }

.todo-note-box {
  margin-top: 6px;
  padding: 6px 8px;
  border-radius: 7px;
  background: var(--field);
  border: 1px solid var(--border-subtle);
}
.todo-note-box textarea {
  width: 100%;
  min-height: 44px;
  border: 0;
  background: transparent;
  color: var(--ink);
  font-size: 12.5px;
  font-family: inherit;
  line-height: 1.45;
  resize: vertical;
  outline: none;
}
.todo-card.is-waiting { opacity: 0.85; }
.waiting-hint { font-size: 11px; color: var(--sub); }

.field-hint { font-weight: 400; color: var(--sub); font-size: 11px; }
.editor-tags { max-height: 96px; overflow-y: auto; margin-top: 2px; font-weight: 400; }
.editor-colors { display: flex; flex-wrap: wrap; gap: 4px; margin-top: 4px; }
.editor-colors label {
  flex: auto;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 4px;
  padding: 6px 4px;
}
.editor-colors .color-dot { appearance: none; width: 11px; height: 11px; margin: 0; transform: none; }
.editor-colors .color-dot[data-color="none"] { border-color: var(--field-line); }
.editor-colors .color-dot:checked { outline: 1px solid var(--accent-primary); outline-offset: 1px; }
.editor-colors label:has(:focus-visible) { outline: 2px solid var(--accent-primary); outline-offset: -3px; }
@media (max-height: 480px) {
  .todo-editor .drawer-body { gap: 8px; }
}
.freq-grid { display: grid; grid-template-columns: repeat(3, 1fr); gap: 5px; }
.freq-pill { justify-content: center; text-align: center; }
.pair-row { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
.todo-editor select {
  width: 100%;
  min-height: 36px;
  padding: 5px 8px;
  border-radius: 7px;
  border: 1px solid var(--field-line);
  background: var(--field);
  color: var(--ink);
  font-size: 12.5px;
  font-family: inherit;
}
.schedule-preview {
  padding: 8px 10px;
  border-radius: 8px;
  background: var(--well);
  border: 1px solid var(--border-subtle);
}
.schedule-preview-title { font-size: 11px; font-weight: 600; color: var(--sub); margin-bottom: 4px; }
.schedule-preview ul { list-style: none; padding: 0; margin: 0; display: flex; flex-direction: column; gap: 3px; font-size: 11.5px; font-variant-numeric: tabular-nums; }
.schedule-preview li { display: flex; align-items: center; justify-content: space-between; gap: 6px; }
.schedule-preview small { color: var(--sub); }
.preview-tags { display: inline-flex; align-items: center; gap: 4px; flex-shrink: 0; }
.preview-clock { color: var(--accent-primary); }
</style>
