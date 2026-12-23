<script setup lang="ts">
import { onReminderFired } from './native'
import { computed, nextTick, ref, watch } from 'vue'
import { Bell, CalendarClock, Check, Plus, Trash2, X } from 'lucide-vue-next'
import {
  isValidReminderTime, nextOccurrenceDetail, repeatLabel, todayDate, weekdayFull, weekdayNames,
  type ReminderItem, type ReminderRepeat,
} from './model'

type Filter = 'all' | 'on' | 'off'
type Draft = {
  id?: string
  label: string
  time: string
  days: number[]
  monthDays: number[]
  monthEnd: boolean
  repeat: ReminderRepeat
  date: string
  enabled: boolean
}

const props = defineProps<{ items: ReminderItem[], active: boolean }>()
const emit = defineEmits<{
  notify: [message: string, undo?: () => void]
  'test-notification': []
}>()

const filter = ref<Filter>('all')
const draft = ref<Draft | null>(null)
const error = ref('')
const clock = ref(new Date())
const refresh = () => { clock.value = new Date() }
// 这里只更新预览文字，实际到点通知始终由桌面端调度。
watch(() => props.active, (active, _, cleanup) => {
  if (!active) return
  refresh()
  const tick = window.setInterval(refresh, 15000)
  const fired = onReminderFired(refresh)
  window.addEventListener('focus',refresh)
  cleanup(() => {
    window.clearInterval(tick)
    window.removeEventListener('focus',refresh)
    void fired.then(stop=>stop())
  })
}, { immediate:true })
const upcoming = computed(() => {
  let best: { item:ReminderItem, at:number, text:string } | undefined
  for (const item of props.items) {
    if (!item.enabled) continue
    const next = nextOccurrenceDetail(item,clock.value)
    if (next && (!best || next.at < best.at)) best={ item, ...next }
  }
  return best
})
const preview = computed(() => {
  const form = draft.value
  if (!form || !isValidReminderTime(form.time) || (form.repeat==='daily' && !form.days.length)) return null
  return nextOccurrenceDetail(form,clock.value)
})

const visible = computed(() => {
  if (filter.value === 'on') return props.items.filter(item => item.enabled)
  if (filter.value === 'off') return props.items.filter(item => !item.enabled)
  return props.items
})


const emptyHint = computed(() => {
  if (filter.value === 'on') return '没有已开启的提醒'
  if (filter.value === 'off') return '没有已关闭的提醒'
  return '暂无提醒，点击「＋ 新建」添加'
})

function toggle(item: ReminderItem) {
  refresh()
  item.enabled = !item.enabled
  item.updatedAt = Date.now()
  emit('notify', item.enabled ? `已开启「${item.label || '未命名提醒'}」` : `已暂停「${item.label || '未命名提醒'}」`)
}

function remove(item: ReminderItem) {
  const index = props.items.findIndex(entry => entry.id === item.id)
  if (index < 0) return
  const [removed] = props.items.splice(index, 1)
  emit('notify', `已删除「${removed.label || '未命名提醒'}」`, () => {
    props.items.splice(index, 0, removed)
  })
}

function openEditor(item?: ReminderItem) {
  refresh()
  error.value = ''
  draft.value = item
    ? { id: item.id, label: item.label, time: item.time, days: [...item.days],
        monthDays: [...(item.monthDays ?? [])], monthEnd: item.monthEnd ?? false,
        repeat: item.repeat, date: item.date || todayDate(), enabled: item.enabled }
    : { label: '', time: '09:00', days: [1, 2, 3, 4, 5], monthDays: [], monthEnd: false,
        repeat: 'daily', date: todayDate(), enabled: true }
  void nextTick(() => document.querySelector<HTMLElement>('.drawer input')?.focus())
}

function closeEditor() {
  if (!draft.value) return
  draft.value = null
  error.value = ''
}

function toggleDay(day: number) {
  const form = draft.value
  if (!form) return
  form.days = form.days.includes(day) ? form.days.filter(value => value !== day) : [...form.days, day].sort()
}

function setRepeat(repeat: ReminderRepeat) {
  const form = draft.value
  if (!form) return
  form.repeat = repeat
  if (repeat === 'daily' && !form.days.length) form.days = [1, 2, 3, 4, 5]
}

// 切换月份里的某一天
function toggleMonthDay(day: number) {
  const form = draft.value
  if (!form) return
  form.monthDays = form.monthDays.includes(day)
    ? form.monthDays.filter(value => value !== day)
    : [...form.monthDays, day].sort((a, b) => a - b)
}

// 快捷选择：叠加语义，不清掉已有选择
function quickPick(kind: 'one' | 'mid' | 'end' | 'clear') {
  const form = draft.value
  if (!form) return
  if (kind === 'clear') { form.monthDays = []; form.monthEnd = false; return }
  if (kind === 'end') { form.monthEnd = true; return }
  if (kind === 'one' && !form.monthDays.includes(1)) form.monthDays = [...form.monthDays, 1].sort((a, b) => a - b)
  if (kind === 'mid' && !form.monthDays.includes(15)) form.monthDays = [...form.monthDays, 15].sort((a, b) => a - b)
}

// 是否选中了没有该日期的月份里的号（29/30/31）
const hasLongMonthDay = computed(() => (draft.value?.monthDays ?? []).some(day => day >= 29))

// 月度提示文案
const monthHint = computed(() => {
  const form = draft.value
  if (!form || form.repeat !== 'monthly') return ''
  const count = form.monthDays.length + (form.monthEnd ? 1 : 0)
  if (!count) return '尚未选择任何日期'
  let text = `已选 ${count} 个日期`
  if (form.monthEnd) text += ' · 「末」= 每月最后一天'
  if (hasLongMonthDay.value) {
    text += ' · 29/30/31 号在没有该日期的月份（如 2 月）会跳过，需要每月最后一天请另选「月末」'
  }
  return text
})


function save() {
  const form = draft.value
  if (!form) return
  const label = form.label.trim()
  if (!label) { error.value = '请填写提醒名称'; return }
  if (!isValidReminderTime(form.time)) { error.value = '请输入正确的触发时间'; return }
  if (form.repeat === 'daily' && !form.days.length) { error.value = '请至少选择一个星期'; return }
  if (form.repeat === 'monthly' && !form.monthDays.length && !form.monthEnd) { error.value = '请至少选择一个日期'; return }
  if (form.repeat === 'once' && !form.date) { error.value = '请选择触发日期'; return }
  refresh()
  if (!preview.value) { error.value='请选择未来的有效日期和时间'; return }
  const now = Date.now()
  const existing = form.id ? props.items.find(item => item.id === form.id) : undefined
  if (existing) {
    Object.assign(existing, { label, time: form.time.trim(), days: [...form.days].sort(),
      monthDays: [...form.monthDays].sort((a, b) => a - b), monthEnd: form.monthEnd,
      repeat: form.repeat, date: form.repeat === 'once' ? form.date : '', enabled: form.enabled, updatedAt: now })
  } else {
    props.items.push({ id: crypto.randomUUID(), label, time: form.time.trim(), days: [...form.days].sort(),
      monthDays: [...form.monthDays].sort((a, b) => a - b), monthEnd: form.monthEnd,
      repeat: form.repeat, date: form.repeat === 'once' ? form.date : '', enabled: form.enabled,
      lastFiredAt: 0, order: props.items.length, updatedAt: now })
  }
  draft.value = null
  error.value = ''
  emit('notify', existing ? '提醒已更新' : '提醒已添加')
}

function weekdayState(item: ReminderItem) {
  if (item.repeat !== 'daily') return { text: repeatLabel(item), days: [] as number[] }
  return { text: repeatLabel(item), days: item.days }
}
</script>

<template>
  <section class="pane reminder-pane" aria-label="每日提醒">
    <div class="widget-toolbar">
      <div class="paper next-reminder">
        <b><Bell :size="15"/>{{ upcoming?'下次提醒 · '+upcoming.text.split(' ')[0]:'没有待触发的提醒' }}</b>
        <div v-if="upcoming"><strong>{{upcoming.item.time}}</strong><span>{{upcoming.item.label}}</span></div>
      </div>
      <div class="input-row">
        <div class="filter-row" style="flex:1">
          <div class="filter-pills">
            <button class="filter-pill" :class="{ 'is-active': filter === 'all' }" @click="filter = 'all'">全部</button>
            <button class="filter-pill" :class="{ 'is-active': filter === 'on' }" @click="filter = 'on'">已开启</button>
            <button class="filter-pill" :class="{ 'is-active': filter === 'off' }" @click="filter = 'off'">已关闭</button>
          </div>
        </div>
        <button class="icon-btn toolbar-icon" type="button" title="发送测试通知" aria-label="发送测试通知" @click="emit('test-notification')">
          <Bell :size="16"/>
        </button>
        <button class="btn-primary" type="button" @click="openEditor()"><Plus :size="14" style="margin-right:4px"/>新建</button>
      </div>
    </div>

    <div class="widget-body">
      <div class="card-list alarm-list">
        <article v-for="item in visible" :key="item.id" class="alarm-card" :class="{'is-on':item.enabled, 'is-off':!item.enabled, nextup:item===upcoming?.item}">
          <button type="button" class="alarm-main" @click="openEditor(item)">
            <div class="alarm-time">{{ item.time }}</div>
            <div class="alarm-label">{{ item.label }}</div>
            <div class="alarm-meta">
              <template v-if="weekdayState(item).days.length">
                <span v-for="day in weekdayState(item).days" :key="day" class="alarm-day is-on">{{ weekdayNames[day - 1] }}</span>
              </template>
              <template v-else-if="item.repeat === 'monthly'">
                <span v-for="day in item.monthDays" :key="day" class="alarm-date is-on">{{ day }}</span>
                <span v-if="item.monthEnd" class="alarm-date is-end">末</span>
              </template>
              <span class="alarm-tag">{{ weekdayState(item).text }}</span>
            </div>
          </button>
          <div class="alarm-actions">
            <button class="action-icon-btn" type="button" title="编辑" :aria-label="`编辑 ${item.label}`" @click="openEditor(item)">
              <CalendarClock :size="14"/>
            </button>
            <button class="action-icon-btn is-danger" type="button" title="删除" :aria-label="`删除 ${item.label}`" @click="remove(item)">
              <Trash2 :size="14"/>
            </button>
            <label class="switch" :title="item.enabled ? '暂停该提醒' : '开启该提醒'">
              <input type="checkbox" :checked="item.enabled" :aria-label="`开关提醒 ${item.label}`" @change="toggle(item)">
              <span class="switch-track"></span><span class="switch-thumb"></span>
            </label>
          </div>
        </article>
      </div>
      <p v-if="!visible.length" class="empty-state">{{ emptyHint }}</p>

    </div>

    <div v-if="draft" class="overlay" @click.self="closeEditor" @keydown.esc.stop="closeEditor">
      <form class="drawer" role="dialog" aria-modal="true" aria-label="编辑提醒" @submit.prevent="save">
        <header class="drawer-header">
          <h2>{{ draft.id ? '编辑' : '新建' }}提醒</h2>
          <button type="button" class="icon-btn" aria-label="关闭编辑" @click="closeEditor"><X :size="17"/></button>
        </header>
        <div class="drawer-body">
          <label class="field">提醒名称
            <input v-model="draft.label" v-focus maxlength="60" required placeholder="例如：晨间拉伸与喝水">
          </label>
          <label class="field">触发时间
            <input v-model="draft.time" type="time" required aria-label="触发时间">
          </label>
          <div class="field">重复方式
            <div class="repeat-row">
              <button type="button" class="filter-pill" :class="{ 'is-active': draft.repeat === 'daily' }" @click="setRepeat('daily')">按周</button>
              <button type="button" class="filter-pill" :class="{ 'is-active': draft.repeat === 'monthly' }" @click="setRepeat('monthly')">每月</button>
              <button type="button" class="filter-pill" :class="{ 'is-active': draft.repeat === 'once' }" @click="setRepeat('once')">仅一次</button>
            </div>
          </div>
          <template v-if="draft.repeat === 'daily'">
            <div class="field">重复星期
              <div class="choices">
                <button class="filter-pill" type="button" @click="draft.days=[1,2,3,4,5]">工作日</button>
                <button class="filter-pill" type="button" @click="draft.days=[1,2,3,4,5,6,7]">每天</button>
                <button class="filter-pill" type="button" @click="draft.days=[6,7]">周末</button>
              </div>
              <div class="day-picker">
                <button v-for="(name, index) in weekdayNames" :key="name" type="button"
                  class="alarm-day" :class="{ 'is-on': draft.days.includes(index + 1) }"
                  :aria-pressed="draft.days.includes(index + 1)"
                  :aria-label="weekdayFull[index]" @click="toggleDay(index + 1)">{{ name }}</button>
              </div>
            </div>
          </template>
          <div v-else-if="draft.repeat === 'monthly'" class="field">
            <span class="field-label">每月几号 <small>（可多选）</small></span>
            <p class="picker-hint" :class="{ 'is-warn': hasLongMonthDay }">{{ monthHint }}</p>
            <div class="month-picker">
              <button v-for="day in 31" :key="day" type="button"
                class="month-day" :class="{ 'is-on': draft.monthDays.includes(day) }"
                :aria-pressed="draft.monthDays.includes(day)"
                :aria-label="day + ' 号'" @click="toggleMonthDay(day)">{{ day }}</button>

              <button type="button" class="month-end" :class="{ 'is-on': draft.monthEnd }"
                :aria-pressed="draft.monthEnd" aria-label="每月最后一天"
                @click="draft.monthEnd = !draft.monthEnd"><span class="month-end-dot"></span>月末</button>
            </div>
            <div class="quick-pick">
              <button type="button" class="filter-pill" @click="quickPick('one')">每月 1 号</button>
              <button type="button" class="filter-pill" @click="quickPick('mid')">每月中旬</button>
              <button type="button" class="filter-pill" @click="quickPick('end')">月末</button>
              <button type="button" class="filter-pill" @click="quickPick('clear')">清空</button>
            </div>
          </div>
          <label v-else class="field">触发日期
            <input v-model="draft.date" type="date" :min="todayDate(clock)" required aria-label="触发日期">
          </label>
          <label class="setting-line">启用该提醒<input v-model="draft.enabled" class="todo-checkbox" type="checkbox"></label>
        </div>
        <p v-if="error" class="form-error" role="alert">{{ error }}</p>
        <div class="drawer-actions">
          <button type="button" class="secondary-btn" @click="closeEditor">取消</button>
          <small class="preview-time">{{preview ? '下次 · '+preview.text:'请选择有效时间和日期'}}</small>
          <button class="btn-primary" :disabled="!preview"><Check :size="14" style="margin-right:4px"/>保存</button>
        </div>
      </form>
    </div>
  </section>
</template>
