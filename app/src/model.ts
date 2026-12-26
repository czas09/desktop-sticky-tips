import { extendSymbols, defaultSymbolGroups, type SymbolGroup } from './symbols'
import { defaultRepeatRule, type TodoAlarm, type TodoRepeatRule } from './schedule'

export type PriorityColor = 'red' | 'amber' | 'blue' | 'green' | 'purple' | null
export type CopyPanelKind = 'prompt' | 'bookmark' | 'command' | 'path'
export type Panel = 'todo' | 'snippets' | 'symbols' | 'launch' | 'reminder' | 'git' | 'usage' | 'reading' | 'disk'
export const tabShortcut = (index: number) => index >= 0 && index < 9 ? `Alt+${index + 1}` : undefined
export const copyPanelNames = { prompt: '提示词', bookmark: '网址', command: '指令', path: '路径' } satisfies Record<CopyPanelKind, string>
export const allPanels: { id: Panel, title: string }[] = [{ id: 'todo', title: '待办' }, { id: 'snippets', title: '片段' }, { id: 'symbols', title: '字符' }, { id: 'launch', title: '启动' }, { id: 'git', title: 'Git' }, { id: 'usage', title: '用量' }, { id: 'reading', title: '阅读草稿' }, { id: 'disk', title: '磁盘占用' }]
export interface TabSetting { id: Panel, visible: boolean }
const legacySnippetIds = new Set<string>(['prompt', 'bookmark', 'command', 'path'])
export function tabSettings(saved?: TabSetting[]): TabSetting[] {
  const remaining = new Set(allPanels.map(panel => panel.id))
  const tabs: TabSetting[] = []
  let legacyIndex = -1
  let legacyVisible = false
  if (Array.isArray(saved)) {
    for (const tab of saved) {
      if (legacySnippetIds.has(tab?.id)) {
        if (legacyIndex < 0 && remaining.delete('snippets')) {
          legacyIndex = tabs.length
          tabs.push({ id: 'snippets', visible: tab.visible !== false })
        }
        if (tab.visible !== false) legacyVisible = true
        continue
      }
      if (remaining.delete(tab?.id)) tabs.push({ id: tab.id, visible: tab.visible !== false })
    }
  }
  if (legacyIndex >= 0 && legacyVisible) tabs[legacyIndex].visible = true
  for (const id of remaining) tabs.push({ id, visible: true })
  if (!tabs.some(tab => tab.visible)) return tabSettings()
  return tabs
}

export type Theme = 'system' | 'light' | 'dark'
export interface TodoItem {
  id: string
  title: string
  note?: string
  completed: boolean
  color: PriorityColor
  tags: string[]
  pinned: boolean
  order: number
  createdAt: number
  updatedAt: number
  repeat?: TodoRepeatRule
  alarm?: TodoAlarm
  onceDate?: string
  /** 重复任务打卡后记录下次自动激活日期（YYYY-MM-DD），到达该日 00:00 后自动复位为未完成 */
  waitingNextAt?: string | null
  lastFiredAt?: number
  /** 由旧版「提醒」Tab 自动迁移时的原记录 ID（用于去重） */
  migratedFrom?: string
}

/** 将旧版独立 `reminders` 无损迁入 `todos`（幂等去重，不删除原表以免旧版本读取失败）。 */
export function migrateLegacyReminders(data: AppData): number {
  const existing = new Set(data.todos.map(item => item.migratedFrom).filter(Boolean))
  let added = 0
  const now = Date.now()
  let nextOrder = orderAfter(data.todos)
  for (const rem of data.reminders ?? []) {
    if (!rem?.id || existing.has(rem.id)) continue
    const rule = defaultRepeatRule()
    if (rem.repeat === 'once') {
      rule.freq = 'none'
    } else if (rem.repeat === 'monthly') {
      rule.freq = 'monthly'
      rule.monthDays = [...(rem.monthDays ?? [])]
      rule.monthEnd = Boolean(rem.monthEnd)
      rule.shortMonth = 'skip'
    } else {
      rule.freq = 'weekly'
      rule.weekDays = rem.days?.length ? [...rem.days] : [1, 2, 3, 4, 5, 6, 7]
    }
    data.todos.push({
      id: `rem-${rem.id}`,
      title: rem.label || '未命名提醒',
      note: '',
      completed: false,
      color: null,
      tags: ['提醒'],
      pinned: false,
      order: nextOrder++,
      createdAt: rem.updatedAt || now,
      updatedAt: now,
      repeat: rule,
      alarm: { enabled: Boolean(rem.enabled), time: rem.time || '09:00' },
      onceDate: rem.repeat === 'once' ? (rem.date || todayDate()) : undefined,
      lastFiredAt: rem.lastFiredAt || 0,
      migratedFrom: rem.id,
    })
    existing.add(rem.id)
    added++
  }
  return added
}
export interface SnippetItem {
  id: string
  title: string
  content: string
  category: string
  pinned: boolean
  useCount: number
  order: number
  updatedAt: number
}
export interface BookmarkItem {
  skipMetadata?: boolean
  id: string
  title: string
  url: string
  category: string
  notes?: string
  iconText?: string
  iconColor?: string
  faviconUrl?: string
  pinned: boolean
  order: number
  updatedAt: number
}

export type ReminderRepeat = 'daily' | 'monthly' | 'once'

export interface ReminderItem {
  id: string
  /** 提醒标题，显示在系统通知正文与卡片副标题 */
  label: string
  /** 触发时刻，本地时间 24 小时制 HH:mm */
  time: string
  /** 重复的星期：1=周一 … 7=周日；repeat 为 'daily' 时使用 */
  days: number[]
  /** repeat 为 'monthly' 时使用：每月几号，1~31，可多选 */
  monthDays: number[]
  /** repeat 为 'monthly' 时使用：是否包含「月末」（每月最后一天） */
  monthEnd: boolean
  repeat: ReminderRepeat
  /** 仅一次时的目标日期 YYYY-MM-DD */
  date: string
  enabled: boolean
  /** 上次实际触发的时间戳（毫秒）；0 表示从未触发 */
  lastFiredAt: number
  /** 手动排序序号 */
  order: number
  updatedAt: number
}

export const weekdayNames = ['一', '二', '三', '四', '五', '六', '日'] as const
export const weekdayFull = ['周一', '周二', '周三', '周四', '周五', '周六', '周日'] as const

/** 概括重复规则，用于卡片上的标签 */
export function repeatLabel(item: Pick<ReminderItem, 'repeat' | 'days' | 'date' | 'monthDays' | 'monthEnd'>) {
  if (item.repeat === 'once') return item.date ? `仅一次 · ${item.date}` : '仅一次'
  if (item.repeat === 'monthly') {
    const count = item.monthDays.length + (item.monthEnd ? 1 : 0)
    if (!count) return '每月'
    if (count === 1) return item.monthEnd ? '每月 · 月末' : `每月 · ${item.monthDays[0]} 号`
    return `每月 · ${count} 次`
  }
  if (!item.days.length) return '每日'
  if (item.days.length === 7) return '每日'
  if (item.days.join() === '1,2,3,4,5') return '工作日'
  if (item.days.join() === '6,7') return '周末'
  return item.days.map(day => weekdayNames[day - 1] ?? '').join(' ')
}


/**
 * 某条提醒的下一次触发：返回展示文案与真实触发时刻。
 *
 * 与 Rust 侧 `occurrence` 的判定保持一致：
 * - 仅一次看日期
 * - 每天看星期
 * - 每月按真实日历逐日匹配（29/30/31 号在没有该日期的月份自动跳过，「月末」= 当月最后一天）
 *
 * 且今天该时刻已过时会继续往后找。
 */
export function nextOccurrenceDetail(item: Pick<ReminderItem, 'time'|'repeat'|'date'|'days'|'monthDays'|'monthEnd'>, now = new Date()): { text: string, at: number } | null {
  const [hour, minute] = item.time.split(':').map(part => Number(part))
  if (!Number.isInteger(hour) || !Number.isInteger(minute)) return null
  if (hour > 23 || minute > 59) return null
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate())
  const current = now.getHours() * 60 + now.getMinutes()
  if (item.repeat === 'once') {
    const date = new Date(item.date + 'T' + item.time)
    if (!Number.isFinite(date.getTime()) || date <= now || todayDate(date) !== item.date) return null
    const tomorrow = new Date(today)
    tomorrow.setDate(today.getDate() + 1)
    const day = item.date === todayDate(today) ? '今天' : item.date === todayDate(tomorrow) ? '明天' : item.date
    return { text: day + ' ' + item.time, at: date.getTime() }
  }
  // 月度提醒的搜索窗口要跨月，62 天足够覆盖两个月边界
  const span = item.repeat === 'monthly' ? 62 : 7
  for (let offset = 0; offset <= span; offset++) {
    const date = new Date(today)
    date.setDate(today.getDate() + offset)
    const weekday = date.getDay() === 0 ? 7 : date.getDay()
    const matches = item.repeat === 'monthly'
      ? monthlyHit(item, date)
      : !item.days.length || item.days.includes(weekday)
    if (!matches) continue
    if (offset === 0 && hour * 60 + minute <= current) continue
    const at = new Date(date.getFullYear(), date.getMonth(), date.getDate(), hour, minute).getTime()
    const text = item.repeat === 'monthly'
      ? `${monthLabel(date, today)} ${String(hour).padStart(2, '0')}:${String(minute).padStart(2, '0')}`
      : `${offset === 0 ? '今天' : offset === 1 ? '明天' : weekdayFull[weekday - 1]} ${String(hour).padStart(2, '0')}:${String(minute).padStart(2, '0')}`
    return { text, at }
  }
  return null
}

/**
 * 某一天是否命中月度提醒。
 *
 * 按真实日历逐日匹配：29/30/31 号在短月里根本不会被遍历到，因此自动跳过；
 * 「月末」= 该月最后一天。与 31 号同时选中时指向同一天，只会产生一个候选。
 */
export function monthlyHit(item: Pick<ReminderItem, 'monthDays' | 'monthEnd'>, date: Date) {
  const day = date.getDate()
  const isLastDay = day === daysInMonth(date.getFullYear(), date.getMonth())
  return item.monthDays.includes(day) || (item.monthEnd && isLastDay)
}

/** 该月的天数。 */
export function daysInMonth(year: number, month: number) {
  return new Date(year, month + 1, 0).getDate()
}

/** 月度提醒的日期文案：今天 / 明天 / 同月「12月25日」 / 跨月「下月1日」 / 跨年。 */
function monthLabel(date: Date, today: Date) {
  if (date.getFullYear() === today.getFullYear() && date.getMonth() !== today.getMonth() + 1) {
    return `${date.getMonth() + 1}月${date.getDate()}日`
  }
  if (date.getFullYear() === today.getFullYear()) return `下月${date.getDate()}日`
  return `${date.getFullYear()}年${date.getMonth() + 1}月${date.getDate()}日`
}

/** 计算某条提醒的下一次触发描述，如「明天 07:30」。 */
export function nextOccurrence(item: ReminderItem, now = new Date()): string | null {
  return nextOccurrenceDetail(item, now)?.text ?? null
}

/**
 * 在全部已开启的提醒中挑出最近的一次。
 *
 * 按真实触发时刻排序，而不是按「时刻的分钟数」——月度的「12月15日」与
 * 「下月1日」无法用分钟数比较大小。
 */
export function nextReminderText(items: ReminderItem[], now = new Date()): string | null {
  let best: { text: string, at: number } | null = null
  for (const item of items) {
    if (!item.enabled) continue
    const detail = nextOccurrenceDetail(item, now)
    if (!detail) continue
    if (!best || detail.at < best.at) best = detail
  }
  return best?.text ?? null
}

export const isValidReminderTime = (value: string) => /^([01]\d|2[0-3]):[0-5]\d$/.test(value.trim())
export const todayDate = (date = new Date()) =>
  `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`

export interface LibraryGroups {
  names: string[]
  folded: string[]
}
export const categoryName = (item: {category:string}) => item.category?.trim() || '未分类'
export function libraryGroups(settings: AppSettings, kind: CopyPanelKind, items: {category:string}[]): LibraryGroups {
  const saved = settings.libraries?.[kind]
  const names = unique([...(saved?.names ?? []), ...items.map(categoryName)])
  return { names: names.length ? names : ['未分类'], folded: saved?.folded ?? [] }
}

export interface AppSettings {
  libraries?: Partial<Record<CopyPanelKind, LibraryGroups>>
  extendedSymbols?: boolean
  tabs?: TabSetting[]
  theme: Theme
  opacity: number
  alwaysOnTop: boolean
  dockEdgeHide: boolean
  globalHotkey: string
  autoHideAfterCopy: boolean
  dataDir: string
}
export interface LaunchProject {
  id: string
  name: string
  directory: string
  command: string
  ports: number[]
  icon?: string
}

export interface AppData {
  launchProjects: LaunchProject[]
  version: 1
  todos: TodoItem[]
  prompts: SnippetItem[]
  commands: SnippetItem[]
  paths: SnippetItem[]
  symbolGroups: SymbolGroup[]
  bookmarks: BookmarkItem[]
  git?: { paths: string[], current: string, worktrees?: string[], syncMinutes?: number }
  reminders: ReminderItem[]
  settings: AppSettings
}

export const colors = [
  { value: 'red', label: '紧急' }, { value: 'amber', label: '重要' },
  { value: 'blue', label: '今日' }, { value: 'green', label: '进行中' },
  { value: null, label: '无颜色' },
] as const
export const defaultGroups = ['写作', '代码', '翻译']
export const orderAfter = (items: { order: number }[]) => Math.max(-1, ...items.map(item => item.order)) + 1
export const unique = <T>(items: T[]) => [...new Set(items)]

export function parseTodo(input: string) {
  const tags: string[] = []
  const title = input.replace(/(^|\s)[#＃]([^\s#＃，。、；,;]+)/gu, (_, prefix: string, tag: string) => {
    tags.push(tag)
    return prefix
  }).trim().replace(/[ \t]{2,}/g, ' ')
  return { title, tags: unique(tags) }
}

const placeholder = /\{\{\s*([^{}\n]+?)\s*\}\}/gu
export function variables(content: string) {
  return unique([...content.matchAll(placeholder)].map(match => match[1].trim()).filter(Boolean))
}
export function fillVariables(content: string, values: Record<string, string>) {
  return content.replace(placeholder, (token, key: string) => Object.hasOwn(values, key.trim()) ? values[key.trim()] : token)
}

export function webUrl(text: string) {
  const value = text.trim()
  if (!/^https?:\/\/[^\s]+$/iu.test(value)) return null
  try {
    const parsed = new URL(value)
    return parsed.hostname && !parsed.username && !parsed.password ? parsed : null
  } catch {
    return null
  }
}

export function moveItem<T extends { id: string, order: number }>(all: T[], visible: T[], from: number, to: number) {
  if (from === to || !visible[from] || !visible[to]) return
  const reordered = [...visible]
  reordered.splice(to, 0, ...reordered.splice(from, 1))
  const members = new Set(visible.map(item => item.id))
  let next = 0
  ;[...all].sort((a, b) => a.order - b.order).map(item => members.has(item.id) ? reordered[next++] : item)
    .forEach((item, index) => { item.order = index })
}

export function initialData(directory = ''): AppData {
  const now = Date.now()
  return {
    version: 1,
    settings: { extendedSymbols: true, theme: 'dark', opacity: 1, alwaysOnTop: true, dockEdgeHide: true, globalHotkey: 'Alt+Space', autoHideAfterCopy: false, dataDir: directory },
    todos: [
      ['整理 Q4 需求评审文档', 'red', ['工作', '紧急']], ['跟进设计稿走查意见', 'amber', ['跟进']],
      ['核对本周项目排期', 'blue', ['今天', '工作']], ['更新项目知识库', 'green', ['工作']],
      ['记录周会纪要', null, ['工作']],
    ].map(([title, color, tags], order) => ({ id: crypto.randomUUID(), title: title as string, color: color as PriorityColor,
      tags: tags as string[], order, createdAt: now - order, updatedAt: now, completed: order === 4, pinned: false })),
    prompts: [
      ['周报速写助手', '写作', '根据以下事实生成一份周报，按「本周完成」「下周计划」「风险与协助」整理。保留具体数字，不补写原文未提及的成果。\n\n{{本周记录}}'],
      ['代码走查', '代码', '请检查以下代码，优先指出可复现的缺陷、边界条件和回归风险。按影响从高到低列出问题，并说明触发条件。\n\n{{代码}}'],
      ['中英互译', '翻译', '将以下内容翻译为{{目标语言}}，保留段落、术语和 Markdown 格式。\n\n{{原文}}'],
    ].map(([title, category, content], order) => ({ id: crypto.randomUUID(), title, category, content, pinned: order === 0, order, useCount: 0, updatedAt: now })),
    commands: [],
    launchProjects: [],
    paths: [],
    reminders: [
      ['晨间拉伸与喝水', '07:30', [1, 2, 3, 4, 5, 6, 7], [] as number[], false],
      ['周会前整理进度', '10:00', [1, 2, 3, 4, 5], [] as number[], false],
      ['下班前写今日待办', '22:30', [1, 2, 3, 4, 5, 6, 7], [] as number[], false],
      ['月度结算', '09:30', [] as number[], [1, 15] as number[], true],
    ].map(([label, time, days, monthDays, monthEnd], order) => ({ id: crypto.randomUUID(), label: label as string,
      time: time as string, days: days as number[], monthDays: monthDays as number[], monthEnd: monthEnd as boolean,
      repeat: (monthDays as number[]).length || (monthEnd as boolean) ? 'monthly' as ReminderRepeat : 'daily' as ReminderRepeat,
      date: '', enabled: true, lastFiredAt: 0, order, updatedAt: now })),
    symbolGroups: extendSymbols(defaultSymbolGroups()),
    bookmarks: [
      ['Microsoft Learn', 'https://learn.microsoft.com/zh-cn/', '文档', 'MS', '#0f6cbd'],
      ['MDN Web 文档', 'https://developer.mozilla.org/zh-CN/', '开发', 'MDN', '#374785'],
      ['飞书文档', 'https://www.feishu.cn/product/docs', '工作', '飞', '#176bdb'],
    ].map(([title, url, category, iconText, iconColor], order) => ({ id: crypto.randomUUID(), title, url, category, iconText, iconColor, pinned: order === 0, order, updatedAt: now })),
  }
}
