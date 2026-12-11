import { invoke, isTauri } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { readText, writeHtml, writeText } from '@tauri-apps/plugin-clipboard-manager'
import { open } from '@tauri-apps/plugin-dialog'
import type { AppData, AppSettings } from './model'

import { defaultSymbolGroups } from './symbols'

const desktop = isTauri()
const previewKey = 'sticky-tips-preview'
export type Snapshot = { dataDir: string, data: AppData | null }
export type PageMetadata = { title: string | null, faviconUrl: string | null }

type StoredSnapshot = { dataDir: string, data: (Omit<AppData, 'commands' | 'symbolGroups'> & Partial<Pick<AppData, 'commands' | 'symbolGroups'>>) | null }

function normalizeSnapshot({ dataDir, data }: StoredSnapshot): Snapshot {
  return { dataDir, data: data ? { ...data, commands: data.commands ?? [], symbolGroups: data.symbolGroups ?? defaultSymbolGroups() } : null }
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
export async function clipboardWrite(text: string, starColor?: string) {
  const write = async () => {
    if (starColor && /^#[0-9a-f]{6}$/i.test(starColor)) {
      const html = `<span style="color: ${starColor}">★</span>`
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
export const chooseDirectory = () => desktop ? open({ directory: true, multiple: false, title: '选择小贴士数据目录' }) : Promise.resolve(null)
export const changeDirectory = async (directory: string, data: AppData): Promise<Snapshot> =>
  normalizeSnapshot(await invoke<StoredSnapshot>('change_data_directory', { directory, data }))
export const pageMetadata = (url: string, includeTitle: boolean): Promise<PageMetadata> => desktop
  ? invoke('page_metadata', { url, includeTitle }) : Promise.resolve({ title: null, faviconUrl: null })
export const openBookmark = async (url: string) => {
  if (desktop) await invoke('open_bookmark', { url })
  else window.open(url, '_blank', 'noopener,noreferrer')
}
