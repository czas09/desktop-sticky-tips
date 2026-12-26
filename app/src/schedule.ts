/**
 * 统一的周期规则、离线农历（1900–2100）与中国法定节假日/调休表。
 * 规则与 Rust 侧 `app/src-tauri/src/schedule.rs` 保持一致。
 */

export type RepeatFreq = 'none' | 'daily' | 'weekly' | 'monthly' | 'yearly' | 'lunar'
export type HolidayRule = 'ignore' | 'cn_workday' | 'cn_restday' | 'shift_next' | 'shift_prev'
export type ShortMonthPolicy = 'last' | 'skip'
export type LeapMonthPolicy = 'main' | 'leap' | 'both'
export type LunarMode = 'monthly' | 'yearly'

export interface TodoRepeatRule {
  freq: RepeatFreq
  holiday: HolidayRule
  /** 按周重复：1=周一 … 7=周日 */
  weekDays: number[]
  /** 按月重复（公历）：1~31 */
  monthDays: number[]
  /** 按月重复：是否包含公历月末 */
  monthEnd: boolean
  /** 公历短月无该日（如 2 月 31）的策略 */
  shortMonth: ShortMonthPolicy
  /** 按年重复（公历）：MM-DD */
  yearDay: string
  /** 农历模式：monthly / yearly */
  lunarMode: LunarMode
  /** 农历每年：月份 1~12 */
  lunarMonth: number
  /** 农历每月：日期 1~30 */
  lunarDays: number[]
  /** 农历每年：日期 1~30 */
  lunarDay: number
  /** 农历每月：是否包含月末（小月为廿九，大月为三十） */
  lunarEnd: boolean
  /** 农历小月无三十的策略 */
  lunarShortMonth: ShortMonthPolicy
  /** 农历闰月策略 */
  leapPolicy: LeapMonthPolicy
}

export interface TodoAlarm {
  enabled: boolean
  /** 24 小时制 HH:mm */
  time: string
}

export interface TodoScheduleTarget {
  repeat?: TodoRepeatRule
  alarm?: TodoAlarm
  onceDate?: string
  completed?: boolean
  waitingNextAt?: string | null
}

export interface LunarDate {
  year: number
  month: number
  day: number
  isLeap: boolean
  monthLen: number
  monthName: string
  dayName: string
  isLast: boolean
}

export interface HolidayInfo {
  type: 'holiday' | 'workday'
  name: string
}

export interface OccurrencePreview {
  date: Date
  dateStr: string
  weekday: string
  lunar: LunarDate
  holiday: HolidayInfo | null
  shifted: '' | '顺延' | '提前'
}

export function defaultRepeatRule(): TodoRepeatRule {
  return {
    freq: 'none',
    holiday: 'ignore',
    weekDays: [1, 2, 3, 4, 5],
    monthDays: [1],
    monthEnd: false,
    shortMonth: 'last',
    yearDay: '01-01',
    lunarMode: 'monthly',
    lunarMonth: 1,
    lunarDays: [1],
    lunarDay: 1,
    lunarEnd: false,
    lunarShortMonth: 'last',
    leapPolicy: 'main',
  }
}

export function cloneRepeatRule(rule?: TodoRepeatRule): TodoRepeatRule {
  if (!rule) return defaultRepeatRule()
  return {
    ...defaultRepeatRule(),
    ...rule,
    weekDays: [...(rule.weekDays ?? [1, 2, 3, 4, 5])],
    monthDays: [...(rule.monthDays ?? [1])],
    lunarDays: [...(rule.lunarDays ?? [1])],
  }
}

export const WEEK_LABELS = ['日', '一', '二', '三', '四', '五', '六'] as const
export const MON_WEEK_LABELS = ['一', '二', '三', '四', '五', '六', '日'] as const
export const LUNAR_MONTH_NAMES = ['正月', '二月', '三月', '四月', '五月', '六月', '七月', '八月', '九月', '十月', '冬月', '腊月'] as const
export const LUNAR_DAY_NAMES = [
  '初一', '初二', '初三', '初四', '初五', '初六', '初七', '初八', '初九', '初十',
  '十一', '十二', '十三', '十四', '十五', '十六', '十七', '十八', '十九', '二十',
  '廿一', '廿二', '廿三', '廿四', '廿五', '廿六', '廿七', '廿八', '廿九', '三十',
] as const

export const HOLIDAY_YEARS_COVERED = '2025–2027'

/**
 * 中国国务院法定节假日放假与调休补班表（2025、2026、2027）。
 * 2027 年按历年惯例预置，未收录年份自动按常规周一至周五工作日回退。
 */
const CN_HOLIDAYS: Record<string, HolidayInfo> = {
  // 2025
  '2025-01-01': { type: 'holiday', name: '元旦' },
  '2025-01-26': { type: 'workday', name: '春节调休' },
  '2025-01-28': { type: 'holiday', name: '春节' },
  '2025-01-29': { type: 'holiday', name: '春节' },
  '2025-01-30': { type: 'holiday', name: '春节' },
  '2025-01-31': { type: 'holiday', name: '春节' },
  '2025-02-01': { type: 'holiday', name: '春节' },
  '2025-02-02': { type: 'holiday', name: '春节' },
  '2025-02-03': { type: 'holiday', name: '春节' },
  '2025-02-04': { type: 'holiday', name: '春节' },
  '2025-02-08': { type: 'workday', name: '春节调休' },
  '2025-04-04': { type: 'holiday', name: '清明' },
  '2025-04-05': { type: 'holiday', name: '清明' },
  '2025-04-06': { type: 'holiday', name: '清明' },
  '2025-04-27': { type: 'workday', name: '劳动节调休' },
  '2025-05-01': { type: 'holiday', name: '劳动节' },
  '2025-05-02': { type: 'holiday', name: '劳动节' },
  '2025-05-03': { type: 'holiday', name: '劳动节' },
  '2025-05-04': { type: 'holiday', name: '劳动节' },
  '2025-05-05': { type: 'holiday', name: '劳动节' },
  '2025-05-31': { type: 'holiday', name: '端午' },
  '2025-06-01': { type: 'holiday', name: '端午' },
  '2025-06-02': { type: 'holiday', name: '端午' },
  '2025-09-28': { type: 'workday', name: '国庆调休' },
  '2025-10-01': { type: 'holiday', name: '国庆' },
  '2025-10-02': { type: 'holiday', name: '国庆' },
  '2025-10-03': { type: 'holiday', name: '国庆' },
  '2025-10-04': { type: 'holiday', name: '国庆' },
  '2025-10-05': { type: 'holiday', name: '国庆' },
  '2025-10-06': { type: 'holiday', name: '中秋' },
  '2025-10-07': { type: 'holiday', name: '国庆' },
  '2025-10-08': { type: 'holiday', name: '国庆' },
  '2025-10-11': { type: 'workday', name: '国庆调休' },
  // 2026
  '2026-01-01': { type: 'holiday', name: '元旦' },
  '2026-01-02': { type: 'holiday', name: '元旦' },
  '2026-01-03': { type: 'holiday', name: '元旦' },
  '2026-01-04': { type: 'workday', name: '元旦调休' },
  '2026-02-14': { type: 'workday', name: '春节调休' },
  '2026-02-15': { type: 'holiday', name: '春节' },
  '2026-02-16': { type: 'holiday', name: '春节' },
  '2026-02-17': { type: 'holiday', name: '春节' },
  '2026-02-18': { type: 'holiday', name: '春节' },
  '2026-02-19': { type: 'holiday', name: '春节' },
  '2026-02-20': { type: 'holiday', name: '春节' },
  '2026-02-21': { type: 'holiday', name: '春节' },
  '2026-02-22': { type: 'holiday', name: '春节' },
  '2026-02-23': { type: 'holiday', name: '春节' },
  '2026-02-28': { type: 'workday', name: '春节调休' },
  '2026-04-04': { type: 'holiday', name: '清明' },
  '2026-04-05': { type: 'holiday', name: '清明' },
  '2026-04-06': { type: 'holiday', name: '清明' },
  '2026-05-01': { type: 'holiday', name: '劳动节' },
  '2026-05-02': { type: 'holiday', name: '劳动节' },
  '2026-05-03': { type: 'holiday', name: '劳动节' },
  '2026-05-04': { type: 'holiday', name: '劳动节' },
  '2026-05-05': { type: 'holiday', name: '劳动节' },
  '2026-05-09': { type: 'workday', name: '劳动节调休' },
  '2026-06-19': { type: 'holiday', name: '端午' },
  '2026-06-20': { type: 'holiday', name: '端午' },
  '2026-06-21': { type: 'holiday', name: '端午' },
  '2026-09-20': { type: 'workday', name: '国庆调休' },
  '2026-09-25': { type: 'holiday', name: '中秋' },
  '2026-09-26': { type: 'holiday', name: '中秋' },
  '2026-09-27': { type: 'holiday', name: '中秋' },
  '2026-10-01': { type: 'holiday', name: '国庆' },
  '2026-10-02': { type: 'holiday', name: '国庆' },
  '2026-10-03': { type: 'holiday', name: '国庆' },
  '2026-10-04': { type: 'holiday', name: '国庆' },
  '2026-10-05': { type: 'holiday', name: '国庆' },
  '2026-10-06': { type: 'holiday', name: '国庆' },
  '2026-10-07': { type: 'holiday', name: '国庆' },
  '2026-10-10': { type: 'workday', name: '国庆调休' },
  // 2027（法定日按公农历锚定，调休随正式公告同步）
  '2027-01-01': { type: 'holiday', name: '元旦' },
  '2027-01-02': { type: 'holiday', name: '元旦' },
  '2027-01-03': { type: 'holiday', name: '元旦' },
  '2027-01-31': { type: 'workday', name: '春节调休' },
  '2027-02-05': { type: 'holiday', name: '春节' },
  '2027-02-06': { type: 'holiday', name: '春节' },
  '2027-02-07': { type: 'holiday', name: '春节' },
  '2027-02-08': { type: 'holiday', name: '春节' },
  '2027-02-09': { type: 'holiday', name: '春节' },
  '2027-02-10': { type: 'holiday', name: '春节' },
  '2027-02-11': { type: 'holiday', name: '春节' },
  '2027-02-14': { type: 'workday', name: '春节调休' },
  '2027-04-05': { type: 'holiday', name: '清明' },
  '2027-05-01': { type: 'holiday', name: '劳动节' },
  '2027-05-02': { type: 'holiday', name: '劳动节' },
  '2027-05-03': { type: 'holiday', name: '劳动节' },
  '2027-06-09': { type: 'holiday', name: '端午' },
  '2027-09-15': { type: 'holiday', name: '中秋' },
  '2027-10-01': { type: 'holiday', name: '国庆' },
  '2027-10-02': { type: 'holiday', name: '国庆' },
  '2027-10-03': { type: 'holiday', name: '国庆' },
  '2027-10-04': { type: 'holiday', name: '国庆' },
  '2027-10-05': { type: 'holiday', name: '国庆' },
  '2027-10-06': { type: 'holiday', name: '国庆' },
  '2027-10-07': { type: 'holiday', name: '国庆' },
}

/** 1900–2100 年农历压缩数据表（每项高 4 位闰月大小，中 12 位月大小，低 4 位闰月序号） */
const LUNAR_INFO: number[] = [
  0x04bd8,0x04ae0,0x0a570,0x054d5,0x0d260,0x0d950,0x16554,0x056a0,0x09ad0,0x055d2,
  0x04ae0,0x0a5b6,0x0a4d0,0x0d250,0x1d255,0x0b540,0x0d6a0,0x0ada2,0x095b0,0x14977,
  0x04970,0x0a4b0,0x0b4b5,0x06a50,0x06d40,0x1ab54,0x02b60,0x09570,0x052f2,0x04970,
  0x06566,0x0d4a0,0x0ea50,0x06e95,0x05ad0,0x02b60,0x186e3,0x092e0,0x1c8d7,0x0c950,
  0x0d4a0,0x1d8a6,0x0b550,0x056a0,0x1a5b4,0x025d0,0x092d0,0x0d2b2,0x0a950,0x0b557,
  0x06ca0,0x0b550,0x15355,0x04da0,0x0a5d0,0x14573,0x052d0,0x0a9a8,0x0e950,0x06aa0,
  0x0aea6,0x0ab50,0x04b60,0x0aae4,0x0a570,0x05260,0x0f263,0x0d950,0x05b57,0x056a0,
  0x096d0,0x04dd5,0x04ad0,0x0a4d0,0x0d4d4,0x0d250,0x0d558,0x0b540,0x0b5a0,0x195a6,
  0x095b0,0x049b0,0x0a974,0x0a4b0,0x0b27a,0x06a50,0x06d40,0x0af46,0x0ab60,0x09570,
  0x04af5,0x04970,0x064b0,0x074a3,0x0ea50,0x06b58,0x055c0,0x0ab60,0x096d5,0x092e0,
  0x0c960,0x0d954,0x0d4a0,0x0da50,0x07552,0x056a0,0x0abb7,0x025d0,0x092d0,0x0cab5,
  0x0a950,0x0b4a0,0x0baa4,0x0ad50,0x055d9,0x04ba0,0x0a5b0,0x15176,0x052b0,0x0a930,
  0x07954,0x06aa0,0x0ad50,0x05b52,0x04b60,0x0a6e6,0x0a4e0,0x0d260,0x0ea65,0x0d530,
  0x05aa0,0x076a3,0x096d0,0x04bd7,0x04ad0,0x0a4d0,0x1d0b6,0x0d250,0x0d520,0x0dd45,
  0x0b5a0,0x056d0,0x055b2,0x049b0,0x0a577,0x0a4b0,0x0aa50,0x1b255,0x06d20,0x0ada0,
  0x14b63,0x09370,0x049f8,0x04970,0x064b0,0x168a6,0x0ea50,0x06b20,0x1a6c4,0x0aae0,
  0x0a2e0,0x0d2e3,0x0c960,0x0d557,0x0d4a0,0x0da50,0x05d55,0x056a0,0x0a6d0,0x055d4,
  0x052d0,0x0a9b8,0x0a950,0x0b4a0,0x0b6a6,0x0ad50,0x055a0,0x0aba4,0x0a5b0,0x052b0,
  0x0b273,0x06930,0x07337,0x06aa0,0x0ad50,0x14b55,0x04b60,0x0a570,0x054e4,0x0d160,
  0x0e968,0x0d520,0x0daa0,0x16aa6,0x056d0,0x04ae0,0x0a9d4,0x0a2d0,0x0d150,0x0f252,
  0x0d520,
]

function leapMonth(y: number): number {
  return LUNAR_INFO[y - 1900] & 0xf
}
function leapDays(y: number): number {
  if (!leapMonth(y)) return 0
  return (LUNAR_INFO[y - 1900] & 0x10000) ? 30 : 29
}
function monthDaysLunar(y: number, m: number): number {
  return (LUNAR_INFO[y - 1900] & (0x10000 >> m)) ? 30 : 29
}
function lYearDays(y: number): number {
  let sum = 348
  const info = LUNAR_INFO[y - 1900]
  for (let i = 0x8000; i > 0x8; i >>= 1) sum += (info & i) ? 1 : 0
  return sum + leapDays(y)
}

export function solarToLunar(date: Date): LunarDate {
  const y0 = date.getFullYear()
  if (y0 < 1900 || y0 > 2100) {
    return { year: y0, month: 1, day: 1, isLeap: false, monthLen: 30, monthName: '正月', dayName: '初一', isLast: false }
  }
  const baseUtc = Date.UTC(1900, 0, 31)
  const targetUtc = Date.UTC(date.getFullYear(), date.getMonth(), date.getDate())
  let offset = Math.round((targetUtc - baseUtc) / 86400000)

  let year = 1900
  let daysOfYear = 0
  for (; year < 2101 && offset > 0; year++) {
    daysOfYear = lYearDays(year)
    offset -= daysOfYear
  }
  if (offset < 0) {
    offset += daysOfYear
    year--
  }

  const leap = leapMonth(year)
  let isLeap = false
  let month = 1
  let daysOfMonth = 0
  for (; month < 13 && offset > 0; month++) {
    if (leap > 0 && month === leap + 1 && !isLeap) {
      --month
      isLeap = true
      daysOfMonth = leapDays(year)
    } else {
      daysOfMonth = monthDaysLunar(year, month)
    }
    if (isLeap && month === leap + 1) isLeap = false
    offset -= daysOfMonth
  }
  if (offset === 0 && leap > 0 && month === leap + 1) {
    if (isLeap) isLeap = false
    else { isLeap = true; --month }
  }
  if (offset < 0) {
    offset += daysOfMonth
    --month
  }
  const day = offset + 1
  const monthLen = isLeap ? leapDays(year) : monthDaysLunar(year, month)
  const monthName = `${isLeap ? '闰' : ''}${LUNAR_MONTH_NAMES[month - 1] ?? '正月'}`
  const dayName = LUNAR_DAY_NAMES[day - 1] ?? `${day}`
  return { year, month, day, isLeap, monthLen, monthName, dayName, isLast: day === monthLen }
}

export function fmtDate(date: Date): string {
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`
}

export function parseLocalDate(str: string): Date | null {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(str.trim())
  if (!match) return null
  const y = Number(match[1])
  const m = Number(match[2])
  const d = Number(match[3])
  const dt = new Date(y, m - 1, d)
  if (dt.getFullYear() !== y || dt.getMonth() !== m - 1 || dt.getDate() !== d) return null
  return dt
}

export function addDays(date: Date, delta: number): Date {
  const copy = new Date(date.getFullYear(), date.getMonth(), date.getDate())
  copy.setDate(copy.getDate() + delta)
  return copy
}

export function getHolidayInfo(date: Date): HolidayInfo | null {
  return CN_HOLIDAYS[fmtDate(date)] ?? null
}

/** 是否为中国法定工作日（含调休补班，排除法定放假日） */
export function isCnWorkday(date: Date): boolean {
  const info = getHolidayInfo(date)
  if (info) return info.type === 'workday'
  const day = date.getDay()
  return day >= 1 && day <= 5
}

function isoWeekday(date: Date): number {
  const d = date.getDay()
  return d === 0 ? 7 : d
}

function matchesBaseRule(date: Date, rule: TodoRepeatRule): boolean {
  if (rule.freq === 'daily') return true
  if (rule.freq === 'weekly') {
    return !rule.weekDays.length || rule.weekDays.includes(isoWeekday(date))
  }
  if (rule.freq === 'monthly') {
    const dom = date.getDate()
    const lastDay = new Date(date.getFullYear(), date.getMonth() + 1, 0).getDate()
    if (rule.monthEnd && dom === lastDay) return true
    if (rule.monthDays.includes(dom)) return true
    if (rule.shortMonth === 'last' && dom === lastDay && rule.monthDays.some(d => d > lastDay)) return true
    return false
  }
  if (rule.freq === 'yearly') {
    const mmdd = `${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`
    if (mmdd === rule.yearDay) return true
    // 平年 02-29 兜底
    if (rule.yearDay === '02-29' && rule.shortMonth === 'last' && date.getMonth() === 1 && date.getDate() === 28) {
      const next = addDays(date, 1)
      return next.getMonth() === 2
    }
    return false
  }
  if (rule.freq === 'lunar') {
    const lunar = solarToLunar(date)
    if (rule.leapPolicy === 'main' && lunar.isLeap) return false
    if (rule.leapPolicy === 'leap' && !lunar.isLeap) return false
    if (rule.lunarMode === 'yearly') {
      if (lunar.month !== rule.lunarMonth) return false
      if (lunar.day === rule.lunarDay) return true
      if (rule.lunarShortMonth === 'last' && lunar.isLast && rule.lunarDay > lunar.monthLen) return true
      return false
    }
    if (rule.lunarEnd && lunar.isLast) return true
    if (rule.lunarDays.includes(lunar.day)) return true
    if (rule.lunarShortMonth === 'last' && lunar.isLast && rule.lunarDays.some(d => d > lunar.monthLen)) return true
    return false
  }
  return false
}

function applyHolidayShift(date: Date, rule: HolidayRule): { date: Date, shifted: '' | '顺延' | '提前' } {
  if (rule === 'shift_next') {
    let cur = date
    let guard = 0
    while (!isCnWorkday(cur) && guard < 30) {
      cur = addDays(cur, 1)
      guard++
    }
    return { date: cur, shifted: guard > 0 ? '顺延' : '' }
  }
  if (rule === 'shift_prev') {
    let cur = date
    let guard = 0
    while (!isCnWorkday(cur) && guard < 30) {
      cur = addDays(cur, -1)
      guard++
    }
    return { date: cur, shifted: guard > 0 ? '提前' : '' }
  }
  return { date, shifted: '' }
}

/** 计算给定规则接下来 N 次激活日期（不含时间，按 00:00 计）。 */
export function nextOccurrences(
  target: Pick<TodoScheduleTarget, 'repeat' | 'onceDate'>,
  fromDate = new Date(),
  count = 3,
  strictlyAfter = false,
): OccurrencePreview[] {
  const today = new Date(fromDate.getFullYear(), fromDate.getMonth(), fromDate.getDate())
  const todayStr = fmtDate(today)
  const rule = target.repeat
  if (!rule || rule.freq === 'none') {
    if (!target.onceDate) return []
    const dt = parseLocalDate(target.onceDate)
    if (!dt) return []
    return [{
      date: dt,
      dateStr: fmtDate(dt),
      weekday: `周${WEEK_LABELS[dt.getDay()]}`,
      lunar: solarToLunar(dt),
      holiday: getHolidayInfo(dt),
      shifted: '',
    }]
  }
  const out: OccurrencePreview[] = []
  const seen = new Set<string>()
  const maxSpan = rule.freq === 'yearly' || (rule.freq === 'lunar' && rule.lunarMode === 'yearly') ? 1100 : 400
  const startOffset = strictlyAfter ? 1 : 0
  for (let offset = startOffset; offset <= maxSpan && out.length < count; offset++) {
    const raw = addDays(today, offset)
    if (!matchesBaseRule(raw, rule)) continue
    if (rule.holiday === 'cn_workday' && !isCnWorkday(raw)) continue
    if (rule.holiday === 'cn_restday' && isCnWorkday(raw)) continue
    const shifted = applyHolidayShift(raw, rule.holiday)
    const key = fmtDate(shifted.date)
    if (seen.has(key)) continue
    if (strictlyAfter && key <= todayStr) continue
    if (!strictlyAfter && key < todayStr) continue
    seen.add(key)
    out.push({
      date: shifted.date,
      dateStr: key,
      weekday: `周${WEEK_LABELS[shifted.date.getDay()]}`,
      lunar: solarToLunar(shifted.date),
      holiday: getHolidayInfo(shifted.date),
      shifted: shifted.shifted,
    })
  }
  return out
}

export function isValidTime(value: string): boolean {
  return /^([01]\d|2[0-3]):[0-5]\d$/.test(value.trim())
}

/** 计算一条带定时提醒待办的下一次触发时刻（含今天已过时间的顺延）。 */
export function nextAlarmOccurrence(
  target: TodoScheduleTarget,
  now = new Date(),
): { text: string, at: number, dateStr: string } | null {
  if (!target.alarm?.enabled || !isValidTime(target.alarm.time)) return null
  if (target.completed && (!target.repeat || target.repeat.freq === 'none')) return null
  const [hour, minute] = target.alarm.time.trim().split(':').map(Number)
  const todayStr = fmtDate(now)
  const candidates = (!target.repeat || target.repeat.freq === 'none')
    ? nextOccurrences({ repeat: undefined, onceDate: target.onceDate || todayStr }, now, 1, false)
    : nextOccurrences(target, now, 4, Boolean(target.completed))

  for (const item of candidates) {
    const slot = new Date(item.date.getFullYear(), item.date.getMonth(), item.date.getDate(), hour, minute, 0, 0)
    if (slot.getTime() <= now.getTime()) continue
    const tomorrowStr = fmtDate(addDays(now, 1))
    const dayLabel = item.dateStr === todayStr ? '今天'
      : item.dateStr === tomorrowStr ? '明天'
      : `${item.date.getMonth() + 1}月${item.date.getDate()}日`
    return {
      text: `${dayLabel} ${String(hour).padStart(2, '0')}:${String(minute).padStart(2, '0')}`,
      at: slot.getTime(),
      dateStr: item.dateStr,
    }
  }
  return null
}

/** 生成卡片徽章用的简短周期描述。 */
export function repeatSummary(rule?: TodoRepeatRule): string {
  if (!rule || rule.freq === 'none') return ''
  let base = ''
  if (rule.freq === 'daily') {
    base = '每天'
  } else if (rule.freq === 'weekly') {
    const days = [...rule.weekDays].sort((a, b) => a - b)
    if (!days.length || days.length === 7) base = '每天'
    else if (days.join(',') === '1,2,3,4,5') base = '工作日'
    else if (days.join(',') === '6,7') base = '周末'
    else base = '每周' + days.map(d => MON_WEEK_LABELS[d - 1] ?? '').join('')
  } else if (rule.freq === 'monthly') {
    const parts = [...rule.monthDays].sort((a, b) => a - b).map(d => `${d}日`)
    if (rule.monthEnd) parts.push('月末')
    base = parts.length ? `每月${parts.join('/')}` : '每月'
  } else if (rule.freq === 'yearly') {
    base = `每年 ${rule.yearDay || '01-01'}`
  } else if (rule.freq === 'lunar') {
    if (rule.lunarMode === 'yearly') {
      base = `农历${LUNAR_MONTH_NAMES[rule.lunarMonth - 1] ?? '正月'}${LUNAR_DAY_NAMES[rule.lunarDay - 1] ?? '初一'}`
    } else {
      const parts: string[] = [...rule.lunarDays].sort((a, b) => a - b).map(d => LUNAR_DAY_NAMES[d - 1] ?? `${d}`)
      if (rule.lunarEnd) parts.push('月末')
      base = parts.length ? `农历每月${parts.join('/')}` : '农历每月'
    }
  }
  if (rule.holiday === 'cn_workday') base += ' · 工作日'
  else if (rule.holiday === 'cn_restday') base += ' · 休息日'
  else if (rule.holiday === 'shift_next') base += ' · 顺延'
  else if (rule.holiday === 'shift_prev') base += ' · 提前'
  return base
}

/** 重复任务是否已到达下一轮周期起点，应自动复位回「待处理」。 */
export function isDueToRevive(item: TodoScheduleTarget, now = new Date()): boolean {
  if (!item.completed || !item.repeat || item.repeat.freq === 'none') return false
  if (!item.waitingNextAt) return false
  return item.waitingNextAt <= fmtDate(now)
}
