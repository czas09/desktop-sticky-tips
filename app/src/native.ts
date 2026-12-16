import { invoke, isTauri } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { readText, writeHtml, writeText } from '@tauri-apps/plugin-clipboard-manager'
import { open } from '@tauri-apps/plugin-dialog'
import { sendNotification } from '@tauri-apps/plugin-notification'
import type { AppData, AppSettings, ReminderItem } from './model'

import { defaultSymbolGroups, grayCircle, grayCircleFilter, withSymbolDefaults } from './symbols'

const desktop = isTauri()
/** 浏览器预览模式下没有原生能力，一键启动不可用。 */
export const desktopMode = desktop
const previewKey = 'sticky-tips-preview'
export type Snapshot = { dataDir: string, data: AppData | null }
export type PageMetadata = { title: string | null, faviconUrl: string | null }
export type LaunchProject = { id: string, name: string, icon: string, directory: string, command: string, url: string }
export type LaunchOutcome = { url: string, started: boolean }

type StoredSnapshot = { dataDir: string, data: (Omit<AppData, 'paths' | 'commands' | 'reminders' | 'symbolGroups'> & Partial<Pick<AppData, 'paths' | 'commands' | 'reminders' | 'symbolGroups'>>) | null }

function normalizeSnapshot({ dataDir, data }: StoredSnapshot): Snapshot {
  return { dataDir, data: data ? { ...data, paths: data.paths ?? [], commands: data.commands ?? [], reminders: data.reminders ?? [], symbolGroups: data.symbolGroups ? withSymbolDefaults(data.symbolGroups) : defaultSymbolGroups() } : null }
}

export const load = async (): Promise<Snapshot> => normalizeSnapshot(desktop
  ? await invoke<StoredSnapshot>('load_data')
  : { dataDir: '', data: JSON.parse(localStorage.getItem(previewKey) ?? 'null') })
export const save = async (data: AppData) => {
  if (desktop) await invoke('save_data', { data })
  else localStorage.setItem(previewKey, JSON.stringify(data))
}
export const configure = (settings: AppSettings): Promise<string> => desktop ? invoke('configure_window', {
  alwaysOnTop: settings.alwaysOnTop, dockEdgeHide: settings.dockEdgeHide,
  globalHotkey: settings.globalHotkey, theme: settings.theme,
}) : Promise.resolve(settings.globalHotkey)
export const currentHotkey = (): Promise<string | null> => desktop ? invoke('current_hotkey') : Promise.resolve('Alt+Space')
export const setCompactWindow = (compact: boolean) => desktop ? invoke<void>('set_compact_window', { compact }) : Promise.resolve()
export const onQuit = (handler: () => void) => desktop ? listen('save-before-quit', handler) : Promise.resolve(() => {})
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
export const changeDirectory = async (directory: string, data: AppData): Promise<Snapshot> =>
  normalizeSnapshot(await invoke<StoredSnapshot>('change_data_directory', { directory, data }))
export const pageMetadata = (url: string, includeTitle: boolean): Promise<PageMetadata> => desktop
  ? invoke('page_metadata', { url, includeTitle }) : Promise.resolve({ title: null, faviconUrl: null })
export const listProjects = (): Promise<LaunchProject[]> => desktop ? invoke('list_projects') : Promise.resolve([])

export const launchProject = (id: string): Promise<LaunchOutcome> => desktop
  ? invoke('launch_project', { id })
  : Promise.reject(new Error('一键启动仅在桌面版中可用'))

export const openBookmark = async (url: string) => {
  if (desktop) await invoke('open_bookmark', { url })
  else window.open(url, '_blank', 'noopener,noreferrer')
}


/** 把提醒列表同步给 Rust 调度器。窗口隐藏时提醒依然会按时弹出。 */
export const syncReminders = (reminders: ReminderItem[]): Promise<void> =>
  desktop ? invoke<void>('sync_reminders', { reminders }) : Promise.resolve()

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
