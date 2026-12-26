<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { HardDrive, BookOpenText, Braces, Layers, ListChecks, TextQuote, Globe, Terminal, Rocket, Bell, GitBranch, Folder, AlertCircle, Check, ChevronDown, Eye, GripVertical, Minus, Pin, Search, Settings, StickyNote, X } from 'lucide-vue-next'
import { invoke } from '@tauri-apps/api/core'
import { confirm, message } from '@tauri-apps/plugin-dialog'
import CharacterMark from './CharacterMark.vue'
import UsageMark from './UsageMark.vue'
import TodoPanel from './TodoPanel.vue'
import CopyPanel from './CopyPanel.vue'
import SymbolPanel from './SymbolPanel.vue'
import type { SymbolEntry } from './symbols'
import LaunchPanel from './LaunchPanel.vue'
import UsagePanel from './UsagePanel.vue'
import GitPanel from './GitPanel.vue'
import ReminderPanel from './ReminderPanel.vue'
import DiskPanel from './disk/DiskPanel.vue'
import ReadingPanel from './ReadingPanel.vue'
import { readingStore, browserPage, clipboardRead, clipboardWrite, changeDirectory, desktopMode, choosePath, revealPath, chooseDirectory, configure, currentHotkey, dragWindow, exitApp, hide, load, onQuit, openBookmark, pageMetadata, save, setCompactWindow, showWindow, accept, onChanges, readLatest, testReminderNotification } from './native'
import { copyPanelNames, libraryGroups, migrateLegacyReminders, type LibraryGroups, initialData, orderAfter, variables, webUrl, type AppData, type AppSettings, type BookmarkItem, type CopyPanelKind, type Panel, type SnippetItem } from './model'

type Item = SnippetItem | BookmarkItem
type Editor = { kind: CopyPanelKind, id?: string, title: string, content: string, url: string, category: string, notes: string, iconColor: string, pinned: boolean, faviconUrl?: string, lookup: boolean, editedUrl?: boolean, editedTitle?: boolean }
import SettingsDrawer from './SettingsDrawer.vue'
import { allPanels, tabSettings, tabShortcut } from './model'
const props = defineProps<{ initialPanel?: Panel }>()
const data = ref<AppData>(initialData())
const active = ref<Panel>('todo')
const icons = { todo:ListChecks, snippets:Layers, prompt:TextQuote, bookmark:Globe, command:Terminal,
  symbols:CharacterMark, launch:Rocket, reminder:Bell, git:GitBranch, path:Folder, usage:UsageMark, reading:BookOpenText, disk:HardDrive }
const tabMenuOpen = ref(false)
const tabMenu = ref<HTMLElement>()
const tabTrigger = ref<HTMLButtonElement>()
const libraries = ['prompt','command','path','bookmark'] as const
const snippetKind = ref<CopyPanelKind>('prompt')
const visitedSnippets = ref(new Set<CopyPanelKind>(['prompt']))
watch([snippetKind, () => data.value.settings.dataDir], ([kind, dir], [, previous]) => {
  if (dir !== previous) visitedSnippets.value.clear()
  visitedSnippets.value.add(kind)
})
const copyPanels = new Map<CopyPanelKind, InstanceType<typeof CopyPanel>>()
const variable = ref('')
const bodyInput = ref<HTMLTextAreaElement>()
const compact = ref(innerHeight < 100)
const shown = ref(true)
const pageVisible = ref(!document.hidden)
const workspaceVisible = computed(() => shown.value && pageVisible.value && !compact.value)
const readingPanel = ref<InstanceType<typeof ReadingPanel> | null>(null)
const readingFailed = computed(() => readingPanel.value?.status === 'error')
const todoPanel = ref<InstanceType<typeof TodoPanel> | null>(null)
const ready = ref(false)
const loadError = ref('')
const saveError = ref('')
const editor = ref<Editor | null>(null)
const settings = ref<AppSettings | null>(null)
const busySettings = ref(false)
const opacityPopover = ref(false)
const dialogError = ref('')
const copied = ref(new Set<string>())
const copyTimers = new Map<string, number>()
const iconAttempts = new Map<string, string>()
const toast = ref<{ text: string, undo?: () => void } | null>(null)
let toastTimer: number | undefined
let hideTimer: number | undefined
let quitListener: (() => void) | undefined
let quitting = false
let writeQueue = Promise.resolve()
const night = matchMedia('(prefers-color-scheme: dark)')
const panels = computed(() => tabSettings(data.value.settings.tabs)
  .filter(tab => tab.visible).map(tab => allPanels.find(panel => panel.id === tab.id)!))
// 首次进入才创建正文，切页保留草稿、筛选和滚动位置。换库后按新库重新开始。
const visited = ref(new Set<Panel>())
watch([ready, active, () => data.value.settings.dataDir], ([loaded, id, dir], [, , previous]) => {
  if (dir !== previous) visited.value.clear()
  if (loaded) visited.value.add(id)
})
watch(panels, list => {
  if (!list.some(panel => panel.id === active.value)) switchPanel(list[0].id)
})
const effectiveTheme = computed(() => settings.value?.theme ?? data.value.settings.theme)
const effectiveOpacity = computed(() => settings.value?.opacity ?? data.value.settings.opacity)

function resize() {
  compact.value = innerHeight < 100
}
function applyTheme() {
  const theme = effectiveTheme.value
  document.documentElement.dataset.theme = theme === 'system' ? (night.matches ? 'dark' : 'light') : theme
  // 桌面版由原生层裁剪窗口圆角，网页层不再自带圆角，避免两条弧之间露出材质层
  document.documentElement.dataset.shell = desktopMode ? 'native' : 'preview'
}
watch(effectiveTheme, applyTheme, { immediate: true })
// 计数立即显示，短时间连续复制共用一次写入。首击固定截止时间，连续操作也会定期落盘。
const copyRevision = ref(0)
let countTimer: number | undefined
function enqueueSave() {
  clearTimeout(countTimer)
  countTimer = undefined
  // 排到队首才取各行的不可变快照，慢写入期间不堆积整库副本。
  const source = data.value
  writeQueue = writeQueue.then(() => save(source)).then(() => { saveError.value = '' }, error => { saveError.value = String(error) })
  return writeQueue
}
function flushCounts() {
  if (countTimer !== undefined) void enqueueSave()
}
watch([data, copyRevision], ([, copies], [, previous]) => {
  if (!ready.value || busySettings.value) return
  if (copies !== previous && workspaceVisible.value && !quitting && !saveError.value) {
    countTimer ??= window.setTimeout(flushCounts, 750)
  } else void enqueueSave()
}, { deep: true })
watch(workspaceVisible, visible => { if (!visible) flushCounts() })

/** 立即弹一条测试通知，确认系统通知通道可用。 */
async function testNotification() {
  try {
    await testReminderNotification()
    showToast('已发送测试通知，请查看 Windows 通知中心')
  } catch (error) {
    showToast(String(error))
  }
}

async function flush() {
  flushCounts()
  await writeQueue
  if (ready.value && saveError.value) await enqueueSave()
  await readingPanel.value?.save()
}
function editingDraft() {
  return !!(editor.value || settings.value || document.querySelector('.overlay, .inline-edit, dialog[open], .tasks .input-row input:not(:placeholder-shown), .inline-fill textarea'))
}
async function quit(updating: boolean) {
  if (quitting) return
  if (busySettings.value) {
    await showWindow()
    showToast('设置正在保存，请稍后退出')
    return
  }
  quitting = true
  try {
    await nextTick()
    await flush()
    // 保存期间可能有后续编辑入队，只有最新一轮写入结束才允许退出。
    for (;;) {
      const pending = writeQueue
      await pending
      if (pending === writeQueue) break
    }
    if (updating && (!ready.value || busySettings.value || editingDraft())) {
      await showWindow()
      showToast('更新已暂停，请完成编辑后重试')
      return
    }
    if (saveError.value || readingFailed.value) {
      await showWindow()
      showToast('数据尚未保存，请检查数据目录后重试')
      return
    }
    await exitApp()
  } finally { quitting = false }
}
async function applyStoredSettings(next: AppSettings) {
  try { next.globalHotkey = await configure(next) }
  catch {
    const registered = await currentHotkey()
    if (registered) {
      next.globalHotkey = await configure({ ...next, globalHotkey: registered })
    } else {
      showToast('全局热键不可用，可从托盘呼出窗口，并在设置中修改热键')
    }
  }
}
async function initialize() {
  loadError.value = ''
  try {
    const snapshot = await load()
    data.value = snapshot.data ?? initialData(snapshot.dataDir)
    data.value.settings.dataDir = snapshot.dataDir
    migrateLegacyReminders(data.value)
    openInitialPanel(snapshot.resumeReading)
    await applyStoredSettings(data.value.settings)
    ready.value = true
    if (desktopMode || !snapshot.data) await enqueueSave()
  } catch (error) { loadError.value = String(error) }
}
// 外部写入通过事件通知。只有窗口内容可见时才低频补查，避免空闲时反复打开两个 SQLite 库。
const canRefresh = computed(() => desktopMode && ready.value && workspaceVisible.value &&
  !busySettings.value && !tabMenuOpen.value && !saveError.value)
let refreshing = false
let refreshPending = false
let lastCheck = 0
let editorObserver: MutationObserver | undefined
let stopUpdates: (() => void) | undefined
function requestRefresh() {
  refreshPending = true
  void refreshExternal()
}
function editing() {
  return !!document.querySelector('.overlay, .inline-edit, dialog[open]')
}
async function refreshExternal() {
  if (refreshing || !refreshPending || !canRefresh.value || quitting) return
  if (editing()) {
    // 收到变更时若正在编辑，等编辑结束再处理，避免覆盖草稿或等到下一次补查。
    if (!editorObserver) {
      editorObserver = new MutationObserver(() => {
        if (editing()) return
        editorObserver?.disconnect()
        editorObserver = undefined
        void refreshExternal()
      })
      editorObserver.observe(document.body, { subtree:true, childList:true, attributeFilter:['open'] })
    }
    return
  }
  refreshing = true
  try {
    flushCounts()
    const pending = writeQueue
    await pending
    if (pending !== writeQueue || countTimer !== undefined || !canRefresh.value || editing() || quitting) return
    refreshPending = false
    lastCheck = Date.now()
    const raw = await readLatest()
    if (!raw) return
    if (pending !== writeQueue || countTimer !== undefined || !canRefresh.value || editing() || quitting) {
      refreshPending = true
      return
    }
    const latest = accept(raw)
    if (latest.data) {
      latest.data.settings.dataDir = latest.dataDir
      migrateLegacyReminders(latest.data)
      data.value = latest.data
      await nextTick()
    }
  } catch (error) { showToast(String(error)) }
  finally {
    refreshing = false
    // 读取期间到达的事件合并成一次后续检查。
    if (refreshPending) void refreshExternal()
  }
}
watch(canRefresh, (enabled, _, cleanup) => {
  if (!enabled) return
  if (!lastCheck) lastCheck = Date.now()
  if (Date.now() - lastCheck >= 10000) refreshPending = true
  void refreshExternal()
  const poll = window.setInterval(requestRefresh, 60000)
  cleanup(() => window.clearInterval(poll))
})
async function reloadAfterConflict() {
  if (!await confirm('放弃本地未保存的修改并重新加载最新数据？')) return
  if (await readingPanel.value?.save() === false) return showToast('阅读草稿尚未保存，暂时无法重载')
  location.reload()
}
onMounted(() => {
  if (desktopMode) {
    void onChanges(requestRefresh, () => showToast('已保存，提醒调度刷新失败，将在重新加载时重试'),
      visible => { shown.value = visible }).then(stop => { stopUpdates = stop })
  }
  window.addEventListener('resize', resize)
  window.addEventListener('blur', closeTabMenu)
  window.addEventListener('keydown', panelShortcut)
  window.addEventListener('visibilitychange', flushWhenHidden)
  night.addEventListener('change', applyTheme)
  void onQuit(updating => { void quit(updating) }).then(unlisten => { quitListener = unlisten })
  void initialize()
})
function flushWhenHidden() {
  pageVisible.value = !document.hidden
  if (document.hidden) void flush()
}
onBeforeUnmount(() => {
  flushCounts()
  editorObserver?.disconnect()
  stopUpdates?.()
  quitListener?.()
  window.removeEventListener('resize', resize)
  window.removeEventListener('blur', closeTabMenu)
  window.removeEventListener('keydown', panelShortcut)
  window.removeEventListener('visibilitychange', flushWhenHidden)
  night.removeEventListener('change', applyTheme)
})
function openInitialPanel(resumeReading = false) {
  const restore = resumeReading && panels.value.some(p => p.id === 'reading')
  const initial = panels.value.find(p => p.id === props.initialPanel)
  switchPanel(initial?.id ?? (restore ? 'reading' : panels.value[0].id))
}
function closeTabMenu() {
  tabMenuOpen.value = false
}
function onPickerFocusOut(event: FocusEvent) {
  const picker = event.currentTarget as HTMLElement
  if (!(event.relatedTarget instanceof Node && picker.contains(event.relatedTarget))) closeTabMenu()
}
async function openTabMenu() {
  opacityPopover.value = false
  tabMenuOpen.value = true
  await nextTick()
  tabMenu.value?.querySelector<HTMLButtonElement>('[aria-checked=true]')?.focus()
}
function tabMenuKeys(event: KeyboardEvent, index: number) {
  if (event.isComposing || event.altKey || event.ctrlKey || event.metaKey) return
  if (event.key === 'Escape' || event.key === 'Tab') {
    if (event.key === 'Escape') event.preventDefault()
    closeTabMenu()
    tabTrigger.value?.focus()
    return
  }
  const count = panels.value.length
  const next = ({ ArrowUp: (index + count - 1) % count, ArrowDown: (index + 1) % count, Home: 0, End: count - 1 })[event.key]
  if (next == null) return
  event.preventDefault()
  tabMenu.value?.querySelectorAll('button')[next]?.focus()
}
function switchPanel(panel: Panel) {
  active.value = panel
  closeTabMenu()
  opacityPopover.value = false
}
function focusSearch() {
  if (active.value === 'reading') return readingPanel.value?.focusSearch()
  const panel = active.value === 'todo' ? todoPanel.value
    : active.value === 'snippets' ? copyPanels.get(snippetKind.value) : undefined
  panel?.focusSearch()
}
function panelShortcut(event: KeyboardEvent) {
  if (event.ctrlKey || event.shiftKey || event.metaKey || event.defaultPrevented || event.isComposing) return
  if (!ready.value || compact.value || document.querySelector("dialog[open]")) return
  if (!event.altKey) {
    const target = event.target
    if (target instanceof HTMLElement && (target.isContentEditable || target.closest('input, textarea, select, [role=slider], [role=menu]'))) return
    const arrow = event.key === 'ArrowLeft' || event.key === 'ArrowRight'
    const onTabs = target instanceof Element && target.closest('[role="tablist"]')
    if (!arrow && !(onTabs && (event.key === 'Home' || event.key === 'End'))) return
    if (!document.querySelector('.overlay')) tabKeys(event)
    return
  }
  if (!/^Digit[1-9]$/.test(event.code) || document.querySelector('.overlay')) return
  const panel = panels.value[Number(event.code.slice(-1)) - 1]
  if (!panel) return
  event.preventDefault()
  if (!event.repeat) focusPanel(panel.id)
}
function focusPanel(id: Panel) {
  switchPanel(id)
  void nextTick(() => document.getElementById(`tab-${id}`)?.focus())
}
function tabKeys(event: KeyboardEvent) {
  const index = panels.value.findIndex(panel => panel.id === active.value)
  const count = panels.value.length
  const next = ({ ArrowLeft: (index + count - 1) % count, ArrowRight: (index + 1) % count, Home: 0, End: count - 1 })[event.key]
  if (next == null) return
  event.preventDefault()
  focusPanel(panels.value[next].id)
}
function showToast(text: string, undo?: () => void) {
  window.clearTimeout(toastTimer)
  toast.value = { text, undo }
  toastTimer = window.setTimeout(() => { toast.value = null }, undo ? 5000 : 3200)
}
function undoToast() {
  const callback = toast.value?.undo
  toast.value = null
  callback?.()
}
function clearCompleted() {
  const isOneOffDone = (item: AppData['todos'][number]) => item.completed && (!item.repeat || item.repeat.freq === 'none')
  const completed = data.value.todos.filter(isOneOffDone)
  data.value.todos = data.value.todos.filter(item => !isOneOffDone(item))
  showToast(`已清空 ${completed.length} 项已完成待办`, () => data.value.todos.push(...completed))
}
function removeFrom<T extends Item>(items: T[], item: T) {
  const index = items.findIndex(entry => entry.id === item.id)
  if (index < 0) return
  items.splice(index, 1)
  showToast(`已删除「${item.title}」`, () => items.splice(index, 0, item))
}
function snippets(kind: CopyPanelKind) {
  return kind === 'path' ? data.value.paths : kind === 'command' ? data.value.commands : data.value.prompts
}
function remove(item: Item, kind: CopyPanelKind) {
  if ('url' in item) removeFrom(data.value.bookmarks, item)
  else removeFrom(snippets(kind), item)
}
function itemsFor(kind: CopyPanelKind) {
  return kind === 'bookmark' ? data.value.bookmarks : snippets(kind)
}
function groupsFor(kind: CopyPanelKind) {
  return libraryGroups(data.value.settings, kind, itemsFor(kind))
}
// 仅展示使用缓存。编辑器仍通过 groupsFor 取得独立副本，提交前不改动列表。
const libraryViews = libraries.map(kind => ({ kind, groups: computed(() => groupsFor(kind)) }))
const visitedLibraries = computed(() => libraryViews.filter(({ kind }) => visitedSnippets.value.has(kind)))
function saveGroups(kind: CopyPanelKind, next: LibraryGroups) {
  const settings = data.value.settings
  settings.libraries = { ...settings.libraries, [kind]: next }
}
async function performCopy(text: string, item?: Item, color?: string) {
  try { await clipboardWrite(text, color) }
  catch { showToast('剪贴板暂不可用，请再试一次'); return false }
  if (item && 'useCount' in item) {
    item.useCount++
    if (desktopMode) copyRevision.value++
  }
  const key = item?.id ?? text
  copied.value.add(key)
  window.clearTimeout(copyTimers.get(key))
  copyTimers.set(key, window.setTimeout(() => { copied.value.delete(key); copyTimers.delete(key) }, 1400))
  if (data.value.settings.autoHideAfterCopy) {
    window.clearTimeout(hideTimer)
    hideTimer = window.setTimeout(() => { if (!editor.value && !settings.value && !document.querySelector('.overlay, dialog[open]')) hideWindow() }, 180)
  }
  return true
}
async function copyDiskText(value: string) {
  if (await performCopy(value)) showToast('已复制到剪贴板')
}
async function copySessionId(id: string) {
  if (await performCopy(id)) showToast('已复制会话 ID')
}
function copySymbol(entry: SymbolEntry) {
  return performCopy(entry.value, undefined, entry.starColor ?? entry.circleColor)
}
async function openUrl(item: BookmarkItem) {
  if (!webUrl(item.url)) { showToast('网址无效，请编辑后重试'); return }
  try { await openBookmark(item.url) } catch (error) { showToast(`无法打开网址：${String(error)}`) }
}
function makeEditor(kind: Editor['kind'], item?: Item) {
  variable.value = ''
  const bookmark = item && 'url' in item ? item : undefined
  editor.value = { kind, id: item?.id, title: item?.title ?? '', content: item && 'content' in item ? item.content : '',
    category: item ? item.category?.trim() || '未分类' : groupsFor(kind).names[0], url: bookmark?.url ?? '', notes: bookmark?.notes ?? '', iconColor: bookmark?.iconColor ?? '#0f6cbd',
    pinned: item?.pinned ?? false, faviconUrl: bookmark?.faviconUrl, lookup: false }
  dialogError.value = ''
  return editor.value
}
async function create(kind: Editor['kind'], category?: string) {
  const form = makeEditor(kind)
  if (category) form.category = category
  if (kind !== 'bookmark') return
  form.lookup = true
  try {
    const page = await browserPage()
    if (editor.value !== form || form.url || form.editedUrl) return
    if (page && webUrl(page.url)) {
      form.url = page.url
      if (!form.title.trim() && !form.editedTitle) form.title = page.title.trim().slice(0, 120)
      // 保存后由 fetchIcon 获取图标，取消时不请求当前网页。
      return
    }
    const text = (await clipboardRead()).trim()
    if (editor.value !== form || form.url || form.editedUrl || !webUrl(text)) return
    // 剪贴板可能是一次性链接。预填只读本地文本，不请求网页。
    form.url = text
  } catch { /* 剪贴板为空或无权限时保留手动录入。 */ }
  finally { form.lookup = false }
}
const categoryOptions = computed(() => editor.value ? groupsFor(editor.value.kind).names : [])
function insertVariable(name: string) {
  const field = bodyInput.value
  if (!field || !editor.value) return
  name = name.trim()
  if (!name || /[{}]/.test(name)) { dialogError.value = '请填写不含大括号的变量名'; return }
  const token = '{{' + name + '}}'
  if (field.value.length + token.length - (field.selectionEnd - field.selectionStart) > field.maxLength) {
    dialogError.value = '正文已达到字数上限'
    return
  }
  field.setRangeText(token, field.selectionStart, field.selectionEnd, 'end')
  editor.value.content = field.value
  variable.value = dialogError.value = ''
  field.focus()
}
async function selectPath(directory: boolean) {
  const form = editor.value
  if (!form) return
  try {
    const path = await choosePath(directory)
    if (path && editor.value === form) {
      form.content = path
      dialogError.value = ''
    }
  } catch (error) { if (editor.value === form) dialogError.value = String(error) }
}
async function locate(path: string) {
  try { await revealPath(path) } catch (error) { showToast(String(error)) }
}
function submitEditor() {
  const form = editor.value
  if (!form) return
  let title = form.title.trim()
  if (form.kind === 'path') {
    const path = form.content.trim().replace(/^"(.+)"$/, '$1').replaceAll('/', '\\')
    if (!/^[a-z]:\\[^:*?"<>|\x00-\x1f]*$/i.test(path)) {
      dialogError.value = '请输入带盘符的完整文件或文件夹路径'
      return
    }
    form.content = path
    title ||= path.split('\\').filter(Boolean).pop() || path
  }
  if (!title) { dialogError.value = '请填写名称'; return }
  if (form.kind === 'prompt' && variable.value.trim()) { dialogError.value = '请先插入变量或清空变量名'; return }
  const groups = groupsFor(form.kind)
  const fields = { title, category: form.category.trim() || '未分类', pinned: form.pinned, updatedAt: Date.now() }
  if (form.kind !== 'bookmark') {
    if (!form.content.trim()) {
      dialogError.value = form.kind === 'command' ? '请填写指令内容' : '请填写提示词正文'
      return
    }
    const items = snippets(form.kind)
    const existing = items.find(item => item.id === form.id)
    const entry = { ...fields, content: form.content }
    if (existing) {
      Object.assign(existing, entry)
      if (form.kind === 'prompt') copyPanels.get('prompt')?.forget(existing.id)
    }
    else items.push({ ...entry, id: crypto.randomUUID(), order: orderAfter(items), useCount: 0 })
  } else {
    const url = form.url.trim()
    if (!webUrl(url)) { dialogError.value = '请输入完整的 http:// 或 https:// 网址'; return }
    const existing = data.value.bookmarks.find(item => item.id === form.id)
    const entry = { ...fields, url, notes: form.notes.trim(), iconColor: form.iconColor,
      iconText: existing?.title === title ? existing.iconText : Array.from(title).slice(0, 2).join('').toUpperCase(), faviconUrl: form.faviconUrl }
    let saved: BookmarkItem
    if (existing) {
      if (existing.url !== url) delete existing.skipMetadata
      Object.assign(existing, entry)
      saved = existing
    } else {
      saved = { ...entry, id: crypto.randomUUID(), order: orderAfter(data.value.bookmarks) }
      data.value.bookmarks.push(saved)
    }
    if (!saved.faviconUrl && desktopMode) {
      iconAttempts.delete(saved.id)
      const directory = data.value.settings.dataDir
      void nextTick(() => writeQueue.then(() => {
        if (saveError.value || data.value.settings.dataDir !== directory) return
        const current = data.value.bookmarks.find(item => item.id === saved.id && item.url === saved.url)
        if (current && !current.faviconUrl) void fetchIcon(current)
      }))
    }
  }
  if (!groups.names.includes(fields.category)) groups.names = [...groups.names, fields.category]
  groups.folded = groups.folded.filter(name => name !== fields.category)
  saveGroups(form.kind, groups)
  const items = itemsFor(form.kind)
  copyPanels.get(form.kind)?.reveal(form.id ?? items[items.length-1].id)
  editor.value = null
}
watch(() => data.value.settings.dataDir, () => iconAttempts.clear())
watch([ready, active, snippetKind, saveError, () => data.value.settings.dataDir,
  () => data.value.bookmarks.map(item => item.id + ':' + item.url).join('\n')],
async (_, __, onCleanup) => {
  if (!desktopMode || !ready.value || active.value !== 'snippets' || snippetKind.value !== 'bookmark' || saveError.value) return
  // 等当前编辑已进入保存队列且写入成功。换库、切页或再次改址后只处理最新一轮。
  let stale = false
  onCleanup(() => { stale = true })
  await writeQueue
  if (stale || saveError.value) return
  for (const item of data.value.bookmarks) if (!item.faviconUrl) void fetchIcon(item)
}, { flush: 'post' })
async function fetchIcon(item: BookmarkItem) {
  const url = item.url
  if (item.skipMetadata || !webUrl(url) || iconAttempts.get(item.id) === url) return
  const directory = data.value.settings.dataDir
  iconAttempts.set(item.id, url)
  try {
    const { faviconUrl } = await pageMetadata(url, false)
    if (data.value.settings.dataDir !== directory) return
    const current = data.value.bookmarks.find(bookmark => bookmark.id === item.id && bookmark.url === url)
    if (current && faviconUrl) current.faviconUrl = faviconUrl
  } catch { /* 彩色首字徽章继续使用。 */ }
}
async function pinWindow() {
  const next = { ...data.value.settings, alwaysOnTop: !data.value.settings.alwaysOnTop }
  try { next.globalHotkey = await configure(next); data.value.settings = next }
  catch (error) { showToast(String(error)) }
}
function openSettings() { settings.value = { ...data.value.settings, tabs: tabSettings(data.value.settings.tabs) }; dialogError.value = ''; opacityPopover.value = false }
const settingsTrigger = ref<HTMLButtonElement>()
watch(() => settings.value?.globalHotkey, () => {
  if (settings.value) dialogError.value = ''
})
watch(settings, value => {
  if (!value) void nextTick(() => settingsTrigger.value?.focus())
})
async function exportBackup() {
  dialogError.value = ''
  try {
    const parent = await chooseDirectory()
    if (!parent) return
    await flush()
    if (saveError.value || readingFailed.value) throw new Error(saveError.value || '请先重试保存阅读草稿')
    const path = await invoke<string>('export_backup', {parent})
    await message('SQLite 备份包含所有业务数据，旧版 JSON 副本不含阅读草稿。请妥善保管。保存位置为 ' + path)
  } catch (error) { dialogError.value = String(error) }
}
async function recoverBackup() {
  try {
    const directory = await chooseDirectory()
    if (directory && await confirm('将选择的数据库设为活动库并重置 MCP 授权，原库将保留。继续吗？')) {
      await invoke('recover_data', {directory})
      location.reload()
    }
  } catch (error) { loadError.value = String(error) }
}
async function selectDirectory() {
  dialogError.value = ''
  try {
    const selected = await chooseDirectory()
    if (settings.value && typeof selected === 'string') settings.value.dataDir = selected
  } catch (error) { dialogError.value = String(error) }
}
async function submitSettings() {
  if (!settings.value || busySettings.value) return
  dialogError.value = ''
  busySettings.value = true
  const previous = { ...data.value.settings }
  try {
    const next = { ...settings.value, globalHotkey: settings.value.globalHotkey.trim() }
    if (!next.globalHotkey) throw new Error('请输入全局热键')
    next.globalHotkey = await configure(next)
    if (next.dataDir !== previous.dataDir) {
      await flush()
      if (saveError.value || readingFailed.value) throw new Error(saveError.value || '请先重试保存阅读草稿')
      const summary = await invoke<string>('directory_summary', {directory:next.dataDir})
      if (!await confirm(summary + ' MCP 授权将重置。继续吗？')) throw new Error('已取消切换')
      const snapshot = await changeDirectory(next.dataDir)
      if (snapshot.data) {
        data.value = snapshot.data
        Object.assign(next, snapshot.data.settings)
        await applyStoredSettings(next)
        openInitialPanel(snapshot.resumeReading)
      }
      toast.value = null
      next.dataDir = snapshot.dataDir
    }
    data.value.settings = next
    settings.value = null
    await enqueueSave()
  } catch (error) {
    try { await configure(previous) } catch { /* 原状态由原生层维护。 */ }
    dialogError.value = error instanceof Error ? error.message : String(error)
  } finally { busySettings.value = false }
}
function startWindowDrag(event: MouseEvent) {
  if (event.button === 0 && !(event.target as Element).closest('button, .tab-group, .header-actions')) void dragWindow().catch(() => {})
}
function hideWindow() { void flush(); void hide().catch(error => showToast(String(error))) }
async function toggleCompact() {
  const next = !compact.value
  opacityPopover.value = false
  if (next) void flush()
  try { await setCompactWindow(next) }
  catch (error) { showToast(String(error)) }
}
</script>

<template>
  <main class="sticky-widget" :class="{ 'is-compact': compact }" :style="{ '--surface-alpha': effectiveOpacity }" aria-label="Windows 桌面小贴士">
    <header v-if="compact" class="compact-header" @mousedown="startWindowDrag">
      <span class="compact-grip" title="拖动窗口"><GripVertical :size="16" /></span>
      <button class="compact-restore" type="button" aria-label="展开桌面小贴士" title="展开桌面小贴士" @click="toggleCompact">
        <StickyNote :size="16" aria-hidden="true" />
        <span>桌面小贴士</span>
        <ChevronDown :size="17" aria-hidden="true" />
      </button>
    </header>
    <div v-show="!compact" class="full-window" :inert="!!settings || !!editor">
      <header class="widget-header" @mousedown="startWindowDrag">
        <div class="tab-picker" @mousedown.stop @focusout="onPickerFocusOut">
          <button ref="tabTrigger" class="current-panel" aria-label="全部页签" aria-haspopup="menu"
            :aria-expanded="tabMenuOpen" aria-controls="tab-menu" @click="tabMenuOpen ? closeTabMenu() : openTabMenu()"
            @keydown.down.prevent="openTabMenu" @keydown.up.prevent="openTabMenu">
            <component :is="icons[active]" :size="20"/>{{ allPanels.find(p => p.id === active)?.title }}<ChevronDown class="tab-chevron" :size="15"/>
          </button>
          <div v-show="tabMenuOpen" ref="tabMenu" id="tab-menu" class="tab-menu" role="menu" aria-label="全部页签" @mousedown.self.prevent>
            <button v-for="(p,i) in panels" :key="p.id" class="panel-option" role="menuitemradio" tabindex="-1"
              :aria-checked="active===p.id" :aria-keyshortcuts="tabShortcut(i)" @keydown="tabMenuKeys($event, i)" @click="focusPanel(p.id)">
              <component :is="icons[p.id]" :size="17"/>{{ p.title }}<Check v-if="active===p.id" :size="14" aria-hidden="true"/>
              <kbd v-if="tabShortcut(i)" aria-hidden="true">Alt + {{ i+1 }}</kbd>
            </button>
          </div>
        </div>
        <span class="drag-space" title="拖动窗口"></span>
        <div class="header-actions">
          <button v-if="active !== 'symbols' && active !== 'git' && active !== 'usage' && active !== 'disk' && !(active === 'reading' && readingPanel?.editing)" class="icon-btn" title="搜索" aria-label="搜索" :disabled="active === 'launch' || active === 'reminder'" @click="focusSearch"><Search :size="15"/></button>
          <button class="icon-btn" :class="{ 'is-pinned': data.settings.alwaysOnTop }" title="置顶窗口" aria-label="置顶窗口" :aria-pressed="data.settings.alwaysOnTop" @click="pinWindow"><Pin :size="15"/></button>
          <button class="icon-btn" title="窗口透明度" aria-label="窗口透明度" :aria-expanded="opacityPopover" @click="opacityPopover = !opacityPopover"><Eye :size="16"/></button>
          <button ref="settingsTrigger" class="icon-btn" title="设置" aria-label="设置" @click="openSettings"><Settings :size="15"/></button>
          <button class="icon-btn" title="最小化到桌面小窗" aria-label="最小化到桌面小窗" @click="toggleCompact"><Minus :size="16"/></button>
        </div>
      </header>

      <nav class="tab-group" role="tablist" aria-label="小贴士功能" :style="{ '--count': panels.length, '--index': panels.findIndex(p=>p.id===active) }">
        <button v-for="(panel, index) in panels" :title="tabShortcut(index) ? `${panel.title} (${tabShortcut(index)})` : panel.title" :aria-label="panel.title" :aria-keyshortcuts="tabShortcut(index)" :id="`tab-${panel.id}`"
          :key="panel.id" class="tab-btn" :class="{ 'is-active': active === panel.id }" role="tab" :aria-selected="active === panel.id"
          :tabindex="active === panel.id ? 0 : -1" @click="switchPanel(panel.id)"><component :is="icons[panel.id]" :size="17"/></button>
        <div class="tab-highlight" aria-hidden="true">
          <span v-for="panel in panels" :key="panel.id"><component :is="icons[panel.id]" :size="17"/></span>
        </div>
      </nav>
      <div v-if="opacityPopover" class="opacity-popover" @keydown.esc="opacityPopover = false">
        <label>窗口透明度 <input v-model.number="data.settings.opacity" type="range" min="0.6" max="1" step="0.01"> {{ Math.round(data.settings.opacity * 100) }}%</label>
        <button class="icon-btn" aria-label="关闭透明度面板" @click="opacityPopover = false"><X :size="14"/></button>
      </div>
      <div v-if="ready" class="workspace" :key="data.settings.dataDir">
        <TodoPanel v-if="visited.has('todo')" v-show="active === 'todo'" ref="todoPanel" :items="data.todos" @add="data.todos.push($event)" @undo="showToast" @notify="showToast" @clear="clearCompleted" />
        <section v-if="visited.has('snippets')" v-show="active === 'snippets'" class="pane snippets-pane" aria-label="片段">
          <div class="snippet-tabs" role="tablist" aria-label="片段类型">
            <button v-for="kind in libraries" :key="kind" type="button" role="tab"
              :aria-selected="snippetKind === kind" :class="{ 'is-active': snippetKind === kind }"
              @click="snippetKind = kind">
              {{ copyPanelNames[kind] }}<span>{{ itemsFor(kind).length }}</span>
            </button>
          </div>
          <CopyPanel v-for="{ kind, groups } in visitedLibraries" :key="kind" v-show="snippetKind === kind" :kind="kind"
            :ref="el => el ? copyPanels.set(kind,el as InstanceType<typeof CopyPanel>) : copyPanels.delete(kind)"
            :items="itemsFor(kind)" :copied="copied" :groups="groups.value" @groups="saveGroups(kind,$event)"
            @create="create(kind,$event)" @edit="makeEditor(kind,$event)" @remove="remove($event,kind)"
            @copy="(item,value) => performCopy(value,item)" @open="openUrl" @locate="locate"/>
        </section>
        <LaunchPanel v-if="visited.has('launch')" v-show="active === 'launch'" :projects="data.launchProjects" :flush="flush" @notify="showToast" />
        <slot v-if="visited.has('usage')" name="usage" :visible="active === 'usage' && !compact">
          <UsagePanel :visible="active === 'usage' && !compact" />
        </slot>
        <!-- 已配置的 Git 定时同步独立于是否访问过该页。 -->
        <GitPanel v-if="visited.has('git') || data.git?.paths?.length" :key="'git:' + data.settings.dataDir" v-show="active === 'git' && !compact" :visible="active === 'git' && !compact" :workspace-visible="workspaceVisible" v-model="data.git" @notify="showToast" />
        <DiskPanel v-if="visited.has('disk')" v-show="active === 'disk'" :visible="active === 'disk' && workspaceVisible"
          @notify="showToast" @copy="copyDiskText" @locate="locate"/>
        <ReadingPanel v-if="visited.has('reading')" v-show="active === 'reading'" ref="readingPanel"
          :store="readingStore" :active="active === 'reading'" :visible="active === 'reading' && workspaceVisible"
          @collapse="toggleCompact" @notify="showToast" @copy="copySessionId" />
        <ReminderPanel v-if="visited.has('reminder')" v-show="active === 'reminder'" :active="active === 'reminder' && workspaceVisible" :items="data.reminders" @notify="(text, undo) => showToast(text, undo)" @test-notification="testNotification" />
        <SymbolPanel v-if="visited.has('symbols')" v-show="active === 'symbols'" v-model:groups="data.symbolGroups" :key="data.settings.dataDir" :copied="copied" :copy-entry="copySymbol" />
      </div>
      <div v-else class="workspace load-state">
        <template v-if="loadError"><AlertCircle :size="20"/><strong>无法读取本地数据</strong><p>{{ loadError }}</p><button class="btn-primary" @click="initialize">重试</button><button v-if="desktopMode" class="secondary-btn" @click="recoverBackup">选择 SQLite 备份</button></template>
        <p v-else role="status">正在读取本地数据…</p>
      </div>

      <footer v-if="active !== 'reading' || saveError" class="widget-footer">
        <template v-if="saveError"><AlertCircle :size="13"/><span :title="saveError">本地保存失败</span><button class="link-btn" @click="saveError.includes('CONFLICT') ? reloadAfterConflict() : flush()">{{ saveError.includes('CONFLICT') ? '放弃草稿并重载' : '重试' }}</button></template>
        <template v-else-if="readingFailed"><AlertCircle :size="13"/>阅读草稿保存失败<button class="link-btn" @click="flush">重试</button></template>
        <template v-else><kbd>{{ data.settings.globalHotkey }}</kbd><span>呼出 / 隐藏</span><span v-if="active !== 'todo'" class="footer-separator"></span><span v-if="active === 'snippets' && snippetKind === 'prompt'">Shift + 点击填变量</span><span v-if="active === 'snippets' && snippetKind === 'bookmark'">点击卡片复制网址</span><span v-if="active === 'snippets' && snippetKind === 'command'">点行复制单行，点全部复制整组</span><span v-if="active === 'snippets' && snippetKind === 'path'">点击复制路径，点文件夹定位</span><span v-if="active === 'launch'">点击卡片启动并打开网页</span><span v-if="active === 'reminder'">到点弹出 Windows 系统通知</span><span v-if="active === 'symbols'">点击字符即可复制</span><span v-if="active === 'disk'">仅提供清理建议，不自动删除</span><span v-if="active === 'usage'">点会话看明细，Esc 返回</span></template>
      </footer>
    </div>

    <Transition name="toast"><div v-if="toast" class="undo-toast" role="status"><Check v-if="toast.undo" :size="14"/><span>{{ toast.text }}</span><button v-if="toast.undo" class="link-btn" @click="undoToast">撤销</button><button class="icon-btn" aria-label="关闭消息" @click="toast = null"><X :size="14"/></button></div></Transition>

    <div v-if="editor" class="overlay" @click.self="editor = null" @keydown.esc.stop="editor = null">
      <form class="drawer" role="dialog" aria-modal="true" :aria-label="`${copyPanelNames[editor.kind]}编辑`" @submit.prevent="submitEditor">
        <header class="drawer-header"><h2>{{ editor.id ? '编辑' : '新建' }}{{ copyPanelNames[editor.kind] }}</h2><button type="button" class="icon-btn" aria-label="关闭编辑" @click="editor = null"><X :size="17"/></button></header>
        <div class="drawer-body">
          <label class="field">{{ editor.kind === 'prompt' ? '标题' : '名称' }}<input v-model="editor.title" @input="editor.editedTitle = true" v-focus maxlength="120" :required="editor.kind !== 'path'" :placeholder="editor.kind === 'path' ? '留空使用文件或文件夹名称' : editor.lookup ? '正在尝试读取网页标题…' : '输入名称'"></label>
          <template v-if="editor.kind === 'path'">
            <label class="field">本地路径<input v-model="editor.content" required placeholder="D:\项目\AGENTS.md"></label>
            <div v-if="desktopMode" class="directory-row">
              <button type="button" class="secondary-btn" @click="selectPath(false)">选择文件</button>
              <button type="button" class="secondary-btn" @click="selectPath(true)">选择文件夹</button>
            </div>
          </template>
          <label v-else-if="editor.kind !== 'bookmark'" class="field">{{ editor.kind === 'command' ? '指令内容' : '正文' }}<textarea ref="bodyInput" v-model="editor.content" :class="{ 'command-text': editor.kind === 'command' }" rows="5" maxlength="30000" required :placeholder="editor.kind === 'command' ? '输入指令，支持多行' : '使用 {{变量}} 为可快速替换的文本留空'"></textarea></label>
          <label v-else class="field">网址<input v-model="editor.url" type="url" required placeholder="https://example.com" @input="editor.editedUrl = true; editor.faviconUrl = undefined"></label>
          <template v-if="editor.kind === 'prompt'">
            <div class="tag-entry variable-entry">
              <input v-model="variable" placeholder="变量名，如原文" aria-label="变量名" maxlength="100" @keydown.enter.prevent="!$event.isComposing && insertVariable(variable)">
              <button type="button" class="secondary-btn" @click="insertVariable(variable)"><Braces :size="15"/> 插入变量</button>
            </div>
            <small>在正文光标处插入 <mark v-text="'{{变量名}}'"/>。点击下方名称可再次插入，同名变量只需填写一次。</small>
            <div v-if="variables(editor.content).length" class="choices"><button v-for="key in variables(editor.content)" :key="key" type="button" class="filter-pill" @click="insertVariable(key)">{{key}}</button></div>
          </template>
          <small v-if="editor.kind === 'command'">每行一条指令。点击单行复制，或点击「全部」保留换行复制整组。</small>
          <label class="field">分类<input v-model="editor.category" list="category-list" maxlength="30" placeholder="选择或输入新分类"><datalist id="category-list"><option v-for="group in categoryOptions" :key="group" :value="group" /></datalist></label>
          <div class="choices"><button v-for="category in categoryOptions" :key="category" type="button" class="filter-pill" :class="{ 'is-active': editor.category === category }" @click="editor.category=category">{{category}}</button></div>
          <template v-if="editor.kind === 'bookmark'">
            <label class="field">备注<textarea v-model="editor.notes" rows="2" maxlength="1000" placeholder="可选"></textarea></label>
            <label class="setting-line">图标备用颜色<input v-model="editor.iconColor" type="color"></label>
          </template>
          <label class="setting-line">置顶此条目<input v-model="editor.pinned" class="todo-checkbox" type="checkbox"></label>
        </div>
        <p v-if="dialogError" class="form-error" role="alert">{{ dialogError }}</p>
        <div class="drawer-actions"><button type="button" class="secondary-btn" @click="editor = null">取消</button><button class="btn-primary">保存</button></div>
      </form>
    </div>

    <SettingsDrawer v-if="settings" v-model="settings" :busy="busySettings" :error="dialogError"
      @close="settings = null" @save="submitSettings" @choose="selectDirectory" @backup="exportBackup" />
  </main>
</template>
