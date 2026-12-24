import { invoke, isTauri } from '@tauri-apps/api/core'
import { toRaw } from 'vue'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { readText, writeHtml, writeText } from '@tauri-apps/plugin-clipboard-manager'
import { open } from '@tauri-apps/plugin-dialog'
import { sendNotification } from '@tauri-apps/plugin-notification'
import type { AppData, AppSettings, LaunchProject } from './model'
import { browserKey, browserReadingStore, type ReadingStore } from './reading'

import { extendSymbols, defaultSymbolGroups, grayCircle, grayCircleFilter, withSymbolDefaults } from './symbols'

const desktop = isTauri()
/** 浏览器预览模式下没有原生能力，一键启动不可用。 */
export const desktopMode = desktop
const previewKey = import.meta.env.MODE === 'usage-preview' ? 'sticky-tips-usage-preview' : 'sticky-tips-preview'
const readingKey = import.meta.env.MODE === 'usage-preview' ? browserKey + '.usage-preview' : browserKey
export type Snapshot = { resumeReading?: boolean, dataDir: string, data: AppData | null }
export type PageMetadata = { title: string | null, faviconUrl: string | null }
export type LaunchOutcome = { url: string, started: boolean }

type StoredSnapshot = { dataDir: string, data: (Omit<AppData, 'paths' | 'commands' | 'reminders' | 'symbolGroups' | 'launchProjects'> & Partial<Pick<AppData, 'paths' | 'commands' | 'reminders' | 'symbolGroups' | 'launchProjects'>>) | null }

function normalizeSnapshot({ dataDir, data }: StoredSnapshot): Snapshot {
  if (!data) return { dataDir, data: null }
  const groups = data.symbolGroups ? withSymbolDefaults(data.symbolGroups) : defaultSymbolGroups()
  const symbolGroups = data.settings.extendedSymbols || !groups.length ? groups : extendSymbols(groups)
  return { dataDir, data: { ...data, settings: { ...data.settings, extendedSymbols: true },
    launchProjects: data.launchProjects ?? [], paths: data.paths ?? [], commands: data.commands ?? [], reminders: data.reminders ?? [], symbolGroups } }
}

type Raw = StoredSnapshot & { resumeReading?: boolean, uid: string, seq: number, versions: Record<string, Record<string, number>> }
type Row = { kind: string, key: string, pos: number, body: string }
let uid = ''
let sequence = 0
let versions: Raw['versions'] = {}
let baseline = new Map<string, Row>()
function rows(data: StoredSnapshot['data']) {
  const result = new Map<string, Row>()
  if (data) for (const [kind, value] of Object.entries(data)) {
    if (kind === 'version' || value === undefined) continue
    if (Array.isArray(value)) value.forEach((item, pos) => result.set(kind + ':' + item.id, { kind, key: item.id, pos, body: JSON.stringify(item) }))
    else result.set(kind, { kind, key: '', pos: 0, body: JSON.stringify(value) })
  }
  return result
}
export function accept(raw: Raw) {
  uid = raw.uid
  sequence = raw.seq
  versions = raw.versions
  baseline = rows(raw.data)
  return { ...normalizeSnapshot(raw), resumeReading:raw.resumeReading }
}
export function readingStore(): ReadingStore {
  if (!desktop) return browserReadingStore(readingKey)
  // 绑定挂载时的数据目录，旧页签的延迟写入不能落到新库。
  const database = uid
  return {
    load: () => invoke('load_reading', {uid:database}),
    write: (changes, view) => invoke('save_reading', {uid:database, changes, view})
  }
}
export async function load(): Promise<Snapshot> {
  if (desktop) return accept(await invoke<Raw>('load_data'))
  const snapshot = normalizeSnapshot({ dataDir: '', data: JSON.parse(localStorage.getItem(previewKey) ?? 'null') })
  try { snapshot.resumeReading = JSON.parse(localStorage.getItem(readingKey) ?? 'null')?.view?.resume }
  catch { /* 草稿读取错误仅在进入页签时报告 */ }
  return snapshot
}
export const readLatest = async () => {
  if (await invoke<number>('data_sequence') === sequence) return null
  const raw = await invoke<Raw>('load_data')
  return raw.uid === uid && raw.seq !== sequence ? raw : null
}
export async function onChanges(fn: () => void, warn: () => void, visible: (shown:boolean) => void) {
  const changes = await listen<{ uid: string, seq: number | null }>('data-changed', ({ payload }) => {
    if (payload?.uid === uid && payload.seq === sequence) return
    fn()
  })
  const errors = await listen('schedule-error', warn)
  const visibility = await listen<boolean>('workspace-visible', event => visible(event.payload))
  return () => { changes(); errors(); visibility() }
}
export const save = async (data: AppData) => {
  if (!desktop) return localStorage.setItem(previewKey, JSON.stringify(data))
  const next = rows(toRaw(data))
  const changes = []
  for (const k of new Set([...baseline.keys(), ...next.keys()])) {
    const prev = baseline.get(k)
    const row = next.get(k)
    if (prev?.pos === row?.pos && prev?.body === row?.body) continue
    const { kind, key, pos } = (row ?? prev)!
    changes.push({ kind, key, pos, revision: versions[kind]?.[key] ?? 0, value: row ? JSON.parse(row.body) : null })
  }
  if (!changes.length) return
  const n = await invoke<number>('apply_changes', { uid, changes })
  if (n === sequence + 1) sequence = n
  for (const {kind, key, revision, value} of changes) {
    versions[kind] ??= {}
    versions[kind][key] = value === null ? 0 : revision + 1
  }
  baseline = next
}
export const configure = (settings: AppSettings): Promise<string> => desktop ? invoke('configure_window', {
  alwaysOnTop: settings.alwaysOnTop, dockEdgeHide: settings.dockEdgeHide,
  globalHotkey: settings.globalHotkey, theme: settings.theme,
}) : Promise.resolve(settings.globalHotkey)
export const currentHotkey = (): Promise<string | null> => desktop ? invoke('current_hotkey') : Promise.resolve('Alt+Space')
export const setCompactWindow = (compact: boolean) => desktop ? invoke<void>('set_compact_window', { compact }) : Promise.resolve()
export const onQuit = (handler: (updating: boolean) => void) => desktop
  ? listen<boolean>('save-before-quit', event => handler(event.payload === true))
  : Promise.resolve(() => {})
export const exitApp = () => invoke('exit_app')
export const showWindow = () => invoke('show_window')
export const hide = () => desktop ? invoke('hide_window') : Promise.resolve()
export const dragWindow = () => desktop ? getCurrentWindow().startDragging() : Promise.resolve()
export const clipboardRead = () => desktop ? readText() : navigator.clipboard.readText()
export async function clipboardWrite(text: string, color?: string) {
  const write = async () => {
    if (color && /^#[0-9a-f]{6}$/i.test(color)) {
      const html = text === grayCircle
        ? `<span style="filter: ${grayCircleFilter}">${grayCircle}</span>`
        : `<span style="color: ${color}">★</span>`
      if (desktop) return writeHtml(html, text)
      if (typeof ClipboardItem !== 'undefined' && navigator.clipboard.write) {
        return navigator.clipboard.write([new ClipboardItem({
          'text/plain': new Blob([text], { type: 'text/plain' }),
          'text/html': new Blob([html], { type: 'text/html' }),
        })])
      }
    }
    return desktop ? writeText(text) : navigator.clipboard.writeText(text)
  }
  try { await write() } catch {
    await new Promise(resolve => setTimeout(resolve, 50))
    await write()
  }
}
export const choosePath = (directory: boolean) => open({ directory, multiple: false, title: directory ? '选择文件夹' : '选择文件' })
export const revealPath = (path: string) => desktop
  ? invoke<void>('reveal_path', { path })
  : Promise.reject(new Error('请在桌面版中定位路径'))
export const chooseDirectory = () => desktop ? open({ directory: true, multiple: false, title: '选择小贴士数据目录' }) : Promise.resolve(null)
export const changeDirectory = async (directory: string): Promise<Snapshot> =>
  accept(await invoke<Raw>('change_data_directory', { directory, uid }))
export const browserPage = async () => {
  if (!desktop) return null
  let timer: number | undefined
  try {
    return await Promise.race([
      invoke<{ url: string, title: string } | null>('browser_page'),
      new Promise<null>(resolve => { timer = window.setTimeout(() => resolve(null), 2300) }),
    ])
  } catch { return null }
  finally { window.clearTimeout(timer) }
}
export const pageMetadata = (url: string, includeTitle: boolean): Promise<PageMetadata> => desktop
  ? invoke('page_metadata', { url, includeTitle }) : Promise.resolve({ title: null, faviconUrl: null })
export async function launchProject(project: LaunchProject): Promise<LaunchOutcome> {
  if (!desktop) throw new Error('一键启动仅在桌面版中可用')
  const { id } = project
  const revision = versions.launchProjects?.[id]
  if (!revision || baseline.get('launchProjects:' + id)?.body !== JSON.stringify(project)) {
    throw new Error('项目尚未保存，请在保存完成后重试')
  }
  return invoke('launch_project', { uid, id, revision })
}

export const openBookmark = async (url: string) => {
  if (desktop) await invoke('open_bookmark', { url })
  else window.open(url, '_blank', 'noopener,noreferrer')
}


/** 查询下一次提醒的展示文本，如「明天 07:30」。 */
export const nextReminder = (): Promise<string | null> =>
  desktop ? invoke<string | null>('next_reminder') : Promise.resolve(null)

/** 立即弹一条测试通知，用于确认系统通知通道是否可用。 */
export const testReminderNotification = (): Promise<void> =>
  desktop ? invoke<void>('test_reminder') : Promise.reject(new Error('系统通知仅在桌面版中可用'))

/** 提醒触发时 Rust 会推送该事件，载荷为提醒 id。 */
export const onReminderFired = (handler: (id: string) => void) =>
  desktop ? listen<string>('reminder-fired', event => handler(event.payload))
    : Promise.resolve(() => {})
