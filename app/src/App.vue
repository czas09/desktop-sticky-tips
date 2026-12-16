<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { AlertCircle, Check, ChevronDown, Eye, GripVertical, Minus, Pin, Search, Settings, StickyNote, X } from 'lucide-vue-next'
import { invoke } from '@tauri-apps/api/core'
import { confirm, message } from '@tauri-apps/plugin-dialog'
import TodoPanel from './TodoPanel.vue'
import CopyPanel from './CopyPanel.vue'
import SymbolPanel from './SymbolPanel.vue'
import LaunchPanel from './LaunchPanel.vue'
import GitPanel from './GitPanel.vue'
import ReminderPanel from './ReminderPanel.vue'
import { clipboardRead, clipboardWrite, changeDirectory, desktopMode, choosePath, revealPath, chooseDirectory, configure, currentHotkey, dragWindow, exitApp, hide, load, nextReminder, onQuit, onReminderFired, openBookmark, pageMetadata, save, setCompactWindow, showWindow, accept, onChanges, readLatest, testReminderNotification } from './native'
import { copyPanelNames, defaultGroups, fillVariables, initialData, nextReminderText as localNextReminderText, orderAfter, unique, variables, webUrl, type AppData, type AppSettings, type BookmarkItem, type CopyPanelKind, type Panel, type SnippetItem } from './model'

type Item = SnippetItem | BookmarkItem
type Editor = { kind: CopyPanelKind, id?: string, title: string, content: string, url: string, category: string, notes: string, iconColor: string, pinned: boolean, faviconUrl?: string, lookup: boolean }
import McpSettings from './McpSettings.vue'
import TabSettings from './TabSettings.vue'
import { allPanels, tabSettings } from './model'
const data = ref<AppData>(initialData())
const active = ref<Panel>('todo')
const wide = ref(innerWidth >= 720)
const compact = ref(innerHeight < 100)
const todoPanel = ref<InstanceType<typeof TodoPanel> | null>(null)
const promptPanel = ref<InstanceType<typeof CopyPanel> | null>(null)
const bookmarkPanel = ref<InstanceType<typeof CopyPanel> | null>(null)
const pathPanel = ref<InstanceType<typeof CopyPanel> | null>(null)
const commandPanel = ref<InstanceType<typeof CopyPanel> | null>(null)
const ready = ref(false)
const nextReminderText = ref<string | null>(null)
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
const fill = ref<{ item: SnippetItem, keys: string[], values: Record<string, string> } | null>(null)
const toast = ref<{ text: string, undo?: () => void } | null>(null)
let toastTimer: number | undefined
let hideTimer: number | undefined
let quitListener: (() => void) | undefined
let quitting = false
let writeQueue = Promise.resolve()
const night = matchMedia('(prefers-color-scheme: dark)')
const other = ref<Exclude<Panel, 'todo'>>('prompt')
const panels = computed(() => tabSettings(data.value.settings.tabs)
  .filter(tab => tab.visible).map(tab => allPanels.find(panel => panel.id === tab.id)!))
const rightPanel = computed(() => {
  if (active.value !== 'todo') return active.value
  return panels.value.find(panel => panel.id === other.value)?.id ?? panels.value.find(panel => panel.id !== 'todo')?.id
})
const split = computed(() => wide.value && panels.value.some(panel => panel.id === 'todo') && !!rightPanel.value)
watch(panels, list => {
  if (!list.some(panel => panel.id === active.value)) switchPanel(list[0].id)
})
const effectiveTheme = computed(() => settings.value?.theme ?? data.value.settings.theme)
const effectiveOpacity = computed(() => settings.value?.opacity ?? data.value.settings.opacity)

function resize() {
  wide.value = innerWidth >= 720
  compact.value = innerHeight < 100
}
function applyTheme() {
  const theme = effectiveTheme.value
  document.documentElement.dataset.theme = theme === 'system' ? (night.matches ? 'dark' : 'light') : theme
  // 桌面版由原生层裁剪窗口圆角，网页层不再自带圆角，避免两条弧之间露出材质层
  document.documentElement.dataset.shell = desktopMode ? 'native' : 'preview'
}
watch(effectiveTheme, applyTheme, { immediate: true })
function dataCopy() { return JSON.parse(JSON.stringify(data.value)) as AppData }
function enqueueSave() {
  const snapshot = dataCopy()
  writeQueue = writeQueue.then(() => save(snapshot)).then(() => { saveError.value = ''; if (desktopMode) void pushReminders() }, error => { saveError.value = String(error) })
  return writeQueue
}
watch(data, () => {
  if (ready.value && !busySettings.value) void enqueueSave()
}, { deep: true })
watch(() => data.value.reminders, () => {
  if (ready.value) void pushReminders()
}, { deep: true })

/** 把提醒列表同步给 Rust 调度器，并刷新「下一个提醒」的展示。 */
async function pushReminders() {
  try {

    // 原生调度器给出权威结果；浏览器预览模式下它不可用，改用前端计算。
    const native = await nextReminder()
    nextReminderText.value = native ?? localNextReminderText(data.value.reminders ?? [])
  } catch (error) {
    // 浏览器预览模式没有原生调度器，忽略即可。
    if (desktopMode) showToast(`提醒同步失败：${String(error)}`)
    else nextReminderText.value = localNextReminderText(data.value.reminders ?? [])
  }
}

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
  await writeQueue
  if (ready.value && saveError.value) await enqueueSave()
}
async function quit() {
  if (quitting) return
  if (busySettings.value) {
    await showWindow()
    showToast('设置正在保存，请稍后退出')
    return
  }
  quitting = true
  try {
    await flush()
    if (saveError.value) {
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
    switchPanel(panels.value[0].id)
    await applyStoredSettings(data.value.settings)
    ready.value = true
    await pushReminders()
    if (desktopMode || !snapshot.data) await enqueueSave()
  } catch (error) { loadError.value = String(error) }
}
let refreshing = false
let poll = 0
let stopUpdates: (() => void) | undefined
async function refreshExternal() {
  if (refreshing || !ready.value || busySettings.value || saveError.value || quitting) return
  refreshing = true
  try {
    await writeQueue
    const pending = writeQueue
    const raw = await readLatest()
    if (!raw || pending !== writeQueue || busySettings.value || saveError.value || document.querySelector('.overlay, .inline-edit')) return
    const latest = accept(raw)
    if (latest.data) {
      latest.data.settings.dataDir = latest.dataDir
      data.value = latest.data
      await nextTick()
      await pushReminders()
    }
  } catch (error) { showToast(String(error)) }
  finally { refreshing = false }
}
async function reloadAfterConflict() {
  if (await confirm('放弃本地未保存的修改并重新加载最新数据？')) location.reload()
}
onMounted(() => {
  if (desktopMode) {
    void onChanges(refreshExternal, () => showToast('已保存，提醒调度刷新失败，将在重新加载时重试')).then(stop => { stopUpdates = stop })
    poll = window.setInterval(refreshExternal, 5000)
  }
  window.addEventListener('resize', resize)
  window.addEventListener('keydown', panelShortcut)
  window.addEventListener('visibilitychange', flushWhenHidden)
  night.addEventListener('change', applyTheme)
  void onQuit(() => { void quit() }).then(unlisten => { quitListener = unlisten })
  void onReminderFired(() => { void pushReminders() })
  void initialize()
})
function flushWhenHidden() { if (document.hidden) void flush() }
onBeforeUnmount(() => {
  window.clearInterval(poll)
  stopUpdates?.()
  quitListener?.()
  window.removeEventListener('resize', resize)
  window.removeEventListener('keydown', panelShortcut)
  window.removeEventListener('visibilitychange', flushWhenHidden)
  night.removeEventListener('change', applyTheme)
})
function switchPanel(panel: Panel) {
  active.value = panel
  if (panel !== 'todo' && panel !== 'launch' && panel !== 'reminder' && panel !== 'git') other.value = panel
  opacityPopover.value = false
}
function focusSearch() {
  const panel = { todo: todoPanel, prompt: promptPanel, bookmark: bookmarkPanel, command: commandPanel, path: pathPanel, symbols: null, launch: null, reminder: null, git: null }[active.value]?.value
  panel?.focusSearch()
}
function panelShortcut(event: KeyboardEvent) {
  if (event.ctrlKey || event.shiftKey || event.metaKey || event.defaultPrevented || event.isComposing) return
  if (!ready.value || compact.value) return
  if (!event.altKey) {
    const target = event.target
    if (target instanceof HTMLElement && (target.isContentEditable || target.closest('input, textarea, select'))) return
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
  toastTimer = window.setTimeout(() => { toast.value = null }, undo ? 3000 : 4800)
}
function undoToast() {
  const callback = toast.value?.undo
  toast.value = null
  callback?.()
}
function clearCompleted() {
  const completed = data.value.todos.filter(item => item.completed)
  data.value.todos = data.value.todos.filter(item => !item.completed)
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
async function copy(item: Item, shift: boolean, kind: CopyPanelKind) {
  if ('url' in item) { await performCopy(item.url, item); return }
  const keys = kind === 'prompt' && shift ? variables(item.content) : []
  if (!keys.length) { await performCopy(item.content, item); return }
  dialogError.value = ''
  fill.value = { item, keys, values: Object.create(null) }
}
async function performCopy(text: string, item?: Item, color?: string) {
  try { await clipboardWrite(text, color) }
  catch { showToast('剪贴板暂不可用，请再试一次'); return false }
  if (item && 'useCount' in item) item.useCount++
  const key = item?.id ?? text
  copied.value.add(key)
  window.clearTimeout(copyTimers.get(key))
  copyTimers.set(key, window.setTimeout(() => { copied.value.delete(key); copyTimers.delete(key) }, 1400))
  if (data.value.settings.autoHideAfterCopy) {
    window.clearTimeout(hideTimer)
    hideTimer = window.setTimeout(() => { if (!editor.value && !settings.value && !fill.value) hideWindow() }, 180)
  }
  return true
}
async function submitFill() {
  const form = fill.value
  if (form && await performCopy(fillVariables(form.item.content, form.values), form.item)) fill.value = null
  else dialogError.value = '复制失败，请重试'
}
async function openUrl(item: BookmarkItem) {
  if (!webUrl(item.url)) { showToast('网址无效，请编辑后重试'); return }
  try { await openBookmark(item.url) } catch (error) { showToast(`无法打开网址：${String(error)}`) }
}
function makeEditor(kind: Editor['kind'], item?: Item) {
  const bookmark = item && 'url' in item ? item : undefined
  editor.value = { kind, id: item?.id, title: item?.title ?? '', content: item && 'content' in item ? item.content : '',
    category: item?.category ?? '', url: bookmark?.url ?? '', notes: bookmark?.notes ?? '', iconColor: bookmark?.iconColor ?? '#0f6cbd',
    pinned: item?.pinned ?? false, faviconUrl: bookmark?.faviconUrl, lookup: false }
  dialogError.value = ''
  return editor.value
}
async function create(kind: Editor['kind']) {
  const form = makeEditor(kind)
  if (kind !== 'bookmark') return
  try {
    const text = (await clipboardRead()).trim()
    if (editor.value !== form || form.url || !webUrl(text)) return
    form.url = text
    form.lookup = true
    const result = await pageMetadata(text, true)
    if (editor.value === form && form.url === text) {
      if (!form.title.trim() && result.title) form.title = result.title
      form.faviconUrl = result.faviconUrl ?? undefined
    }
  } catch { /* 剪贴板为空、无权限或站点不响应时保留手动录入。 */ }
  finally { form.lookup = false }
}
const categoryOptions = computed(() => {
  const kind = editor.value?.kind
  const items = kind && kind !== 'bookmark' ? snippets(kind) : data.value.bookmarks
  const defaults = kind === 'prompt' ? defaultGroups : []
  return unique([...defaults, ...items.map(item => item.category).filter(Boolean)])
})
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
  const fields = { title, category: form.category.trim(), pinned: form.pinned, updatedAt: Date.now() }
  if (form.kind !== 'bookmark') {
    if (!form.content.trim()) {
      dialogError.value = form.kind === 'command' ? '请填写指令内容' : '请填写提示词正文'
      return
    }
    const items = snippets(form.kind)
    const existing = items.find(item => item.id === form.id)
    const entry = { ...fields, content: form.content }
    if (existing) Object.assign(existing, entry)
    else items.push({ ...entry, id: crypto.randomUUID(), order: orderAfter(items), useCount: 0 })
  } else {
    const url = form.url.trim()
    if (!webUrl(url)) { dialogError.value = '请输入完整的 http:// 或 https:// 网址'; return }
    const existing = data.value.bookmarks.find(item => item.id === form.id)
    const entry = { ...fields, url, notes: form.notes.trim(), iconColor: form.iconColor,
      iconText: existing?.title === title ? existing.iconText : Array.from(title).slice(0, 2).join('').toUpperCase(), faviconUrl: form.faviconUrl }
    if (existing) Object.assign(existing, entry)
    else data.value.bookmarks.push({ ...entry, id: crypto.randomUUID(), order: orderAfter(data.value.bookmarks) })
  }
  editor.value = null
}
watch([ready, active, split, rightPanel], () => {
  if (ready.value && (active.value === 'bookmark' || (split.value && rightPanel.value === 'bookmark'))) {
    for (const item of data.value.bookmarks) if (!item.faviconUrl) void fetchIcon(item)
  }
})
watch(() => data.value.bookmarks.map(item => `${item.id}:${item.url}`).join('\n'), () => {
  if (ready.value && (active.value === 'bookmark' || (split.value && rightPanel.value === 'bookmark'))) {
    for (const item of data.value.bookmarks) if (!item.faviconUrl) void fetchIcon(item)
  }
})
async function fetchIcon(item: BookmarkItem) {
  const url = item.url
  if (item.skipMetadata || !webUrl(url) || iconAttempts.get(item.id) === url) return
  iconAttempts.set(item.id, url)
  try {
    const { faviconUrl } = await pageMetadata(url, false)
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
function closeSettings() { if (!busySettings.value) settings.value = null }
async function exportBackup() {
  try {
    const parent = await chooseDirectory()
    if (!parent) return
    await flush()
    if (saveError.value) throw new Error(saveError.value)
    const path = await invoke<string>('export_backup', {parent})
    await message('备份包含所有业务数据及旧版兼容副本，请妥善保管。保存位置为 ' + path)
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
      if (saveError.value) throw new Error(saveError.value)
      const summary = await invoke<string>('directory_summary', {directory:next.dataDir})
      if (!await confirm(summary + ' MCP 授权将重置。继续吗？')) throw new Error('已取消切换')
      const snapshot = await changeDirectory(next.dataDir)
      if (snapshot.data) {
        data.value = snapshot.data
        Object.assign(next, snapshot.data.settings)
        await applyStoredSettings(next)
        switchPanel(panels.value[0].id)
      }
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
  <main class="sticky-widget" :class="{ 'is-wide': wide, 'is-compact': compact }" :style="{ '--surface-alpha': effectiveOpacity }" aria-label="Windows 桌面小贴士">
    <header v-if="compact" class="compact-header" @mousedown="startWindowDrag">
      <span class="compact-grip" title="拖动窗口"><GripVertical :size="16" /></span>
      <button class="compact-restore" type="button" aria-label="展开桌面小贴士" title="展开桌面小贴士" @click="toggleCompact">
        <StickyNote :size="16" aria-hidden="true" />
        <span>桌面小贴士</span>
        <ChevronDown :size="17" aria-hidden="true" />
      </button>
    </header>
    <div v-show="!compact" class="full-window">
      <header class="widget-header" @mousedown="startWindowDrag">
        <nav class="tab-group" role="tablist" aria-label="小贴士功能">
          <button v-for="(panel, index) in panels" :title="`${panel.title} (Alt+${index + 1})`" :aria-keyshortcuts="`Alt+${index + 1}`" :id="`tab-${panel.id}`" :key="panel.id" class="tab-btn" :class="{ 'is-active': active === panel.id }" role="tab" :aria-selected="active === panel.id" :tabindex="active === panel.id ? 0 : -1" @click="switchPanel(panel.id)">{{ panel.title }}</button>
        </nav>
        <span class="drag-space" title="拖动窗口"></span>
        <div class="header-actions">
          <button v-if="active !== 'symbols' && active !== 'git'" class="icon-btn" title="搜索" aria-label="搜索" :disabled="active === 'launch' || active === 'reminder'" @click="focusSearch"><Search :size="15"/></button>
          <button class="icon-btn" :class="{ 'is-pinned': data.settings.alwaysOnTop }" title="置顶窗口" aria-label="置顶窗口" :aria-pressed="data.settings.alwaysOnTop" @click="pinWindow"><Pin :size="15"/></button>
          <button class="icon-btn" title="窗口透明度" aria-label="窗口透明度" :aria-expanded="opacityPopover" @click="opacityPopover = !opacityPopover"><Eye :size="16"/></button>
          <button class="icon-btn" title="设置" aria-label="设置" @click="openSettings"><Settings :size="15"/></button>
          <button class="icon-btn" title="最小化到桌面小窗" aria-label="最小化到桌面小窗" @click="toggleCompact"><Minus :size="16"/></button>
        </div>
      </header>

      <div v-if="opacityPopover" class="opacity-popover" @keydown.esc="opacityPopover = false">
        <label>窗口透明度 <input v-model.number="data.settings.opacity" type="range" min="0.6" max="1" step="0.01"> {{ Math.round(data.settings.opacity * 100) }}%</label>
        <button class="icon-btn" aria-label="关闭透明度面板" @click="opacityPopover = false"><X :size="14"/></button>
      </div>
      <div v-if="ready" class="workspace" :class="{ split }">
        <TodoPanel v-show="split || active === 'todo'" ref="todoPanel" :items="data.todos" @add="data.todos.push($event)" @undo="showToast" @clear="clearCompleted" />
        <CopyPanel v-show="split ? rightPanel === 'prompt' : active === 'prompt'" ref="promptPanel" kind="prompt" :items="data.prompts" :copied="copied" @create="create('prompt')" @edit="makeEditor('prompt', $event)" @remove="remove($event, 'prompt')" @copy="(item, shift) => copy(item, shift, 'prompt')" />
        <CopyPanel v-show="split ? rightPanel === 'bookmark' : active === 'bookmark'" ref="bookmarkPanel" kind="bookmark" :items="data.bookmarks" :copied="copied" @create="create('bookmark')" @edit="makeEditor('bookmark', $event)" @remove="remove($event, 'bookmark')" @copy="(item, shift) => copy(item, shift, 'bookmark')" @open="openUrl" />
        <CopyPanel v-show="split ? rightPanel === 'command' : active === 'command'" ref="commandPanel" kind="command" :items="data.commands" :copied="copied" @create="create('command')" @edit="makeEditor('command', $event)" @remove="remove($event, 'command')" @copy="(item, shift) => copy(item, shift, 'command')" />
        <CopyPanel v-show="split ? rightPanel === 'path' : active === 'path'" ref="pathPanel" kind="path" :items="data.paths" :copied="copied" @create="create('path')" @edit="makeEditor('path', $event)" @remove="remove($event, 'path')" @copy="(item, shift) => copy(item, shift, 'path')" @locate="locate" />
        <LaunchPanel v-show="split ? rightPanel === 'launch' : active === 'launch'" />
        <GitPanel :key="'git:' + data.settings.dataDir" v-show="rightPanel === 'git' && (split || active === 'git') && !compact" :visible="rightPanel === 'git' && (split || active === 'git') && !compact" v-model="data.git" @notify="showToast" />
        <ReminderPanel v-show="split ? rightPanel === 'reminder' : active === 'reminder'" :items="data.reminders" :next-reminder="nextReminderText" @notify="(text, undo) => showToast(text, undo)" @test-notification="testNotification" />
        <SymbolPanel v-show="split ? rightPanel === 'symbols' : active === 'symbols'" v-model:groups="data.symbolGroups" :key="data.settings.dataDir" :copied="copied" @copy="entry => performCopy(entry.value, undefined, entry.starColor ?? entry.circleColor)" />
      </div>
      <div v-else class="workspace load-state">
        <template v-if="loadError"><AlertCircle :size="20"/><strong>无法读取本地数据</strong><p>{{ loadError }}</p><button class="btn-primary" @click="initialize">重试</button><button v-if="desktopMode" class="secondary-btn" @click="recoverBackup">选择 SQLite 备份</button></template>
        <p v-else role="status">正在读取本地数据…</p>
      </div>

      <footer class="widget-footer">
        <template v-if="saveError"><AlertCircle :size="13"/><span :title="saveError">本地保存失败</span><button class="link-btn" @click="saveError.includes('CONFLICT') ? reloadAfterConflict() : flush()">{{ saveError.includes('CONFLICT') ? '放弃草稿并重载' : '重试' }}</button></template>
        <template v-else><kbd>{{ data.settings.globalHotkey }}</kbd><span>呼出 / 隐藏</span><span v-if="active !== 'todo'" class="footer-separator"></span><span v-if="active === 'prompt'">Shift + 点击填变量</span><span v-if="active === 'bookmark'">点击卡片复制网址</span><span v-if="active === 'command'">点击卡片复制指令</span><span v-if="active === 'path'">点击复制路径，点文件夹定位</span><span v-if="active === 'launch'">点击卡片启动并打开网页</span><span v-if="active === 'reminder'">到点弹出 Windows 系统通知</span><span v-if="active === 'symbols'">点击字符即可复制</span></template>
      </footer>
    </div>

    <Transition name="toast"><div v-if="toast" class="undo-toast" role="status"><Check v-if="toast.undo" :size="14"/><span>{{ toast.text }}</span><button v-if="toast.undo" class="link-btn" @click="undoToast">撤销</button><button class="icon-btn" aria-label="关闭消息" @click="toast = null"><X :size="14"/></button></div></Transition>

    <div v-if="editor" class="overlay" @click.self="editor = null" @keydown.esc.stop="editor = null">
      <form class="drawer" role="dialog" aria-modal="true" :aria-label="`${copyPanelNames[editor.kind]}编辑`" @submit.prevent="submitEditor">
        <header class="drawer-header"><h2>{{ editor.id ? '编辑' : '新建' }}{{ copyPanelNames[editor.kind] }}</h2><button type="button" class="icon-btn" aria-label="关闭编辑" @click="editor = null"><X :size="17"/></button></header>
        <div class="drawer-body">
          <label class="field">{{ editor.kind === 'prompt' ? '标题' : '名称' }}<input v-model="editor.title" v-focus maxlength="120" :required="editor.kind !== 'path'" :placeholder="editor.kind === 'path' ? '留空使用文件或文件夹名称' : editor.lookup ? '正在尝试读取网页标题…' : '输入名称'"></label>
          <template v-if="editor.kind === 'path'">
            <label class="field">本地路径<input v-model="editor.content" required placeholder="D:\项目\AGENTS.md"></label>
            <div v-if="desktopMode" class="directory-row">
              <button type="button" class="secondary-btn" @click="selectPath(false)">选择文件</button>
              <button type="button" class="secondary-btn" @click="selectPath(true)">选择文件夹</button>
            </div>
          </template>
          <label v-else-if="editor.kind !== 'bookmark'" class="field">{{ editor.kind === 'command' ? '指令内容' : '正文' }}<textarea v-model="editor.content" :class="{ 'command-text': editor.kind === 'command' }" rows="5" maxlength="30000" required :placeholder="editor.kind === 'command' ? '输入指令，支持多行' : '使用 {{变量}} 为可快速替换的文本留空'"></textarea></label>
          <label v-else class="field">网址<input v-model="editor.url" type="url" required placeholder="https://example.com" @input="editor.faviconUrl = undefined"></label>
          <label class="field">分组<input v-model="editor.category" list="category-list" maxlength="30" placeholder="输入或选择分组"><datalist id="category-list"><option v-for="group in categoryOptions" :key="group" :value="group" /></datalist></label>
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

    <div v-if="fill" class="overlay" @click.self="fill = null" @keydown.esc.stop="fill = null">
      <form class="drawer" role="dialog" aria-modal="true" aria-label="填写提示词变量" @submit.prevent="submitFill">
        <header class="drawer-header"><h2>填写变量</h2><button class="icon-btn" type="button" aria-label="关闭填写" @click="fill = null"><X :size="17"/></button></header>
        <div class="drawer-body"><label v-for="(key, index) in fill.keys" :key="key" class="field">{{ key }}<textarea v-if="index === 0" v-model="fill.values[key]" v-focus rows="2"></textarea><textarea v-else v-model="fill.values[key]" rows="2"></textarea></label></div>
        <p v-if="dialogError" class="form-error" role="alert">{{ dialogError }}</p>
        <div class="drawer-actions"><button type="button" class="secondary-btn" @click="fill = null">取消</button><button class="btn-primary">复制</button></div>
      </form>
    </div>

    <div v-if="settings" class="overlay" @click.self="closeSettings" @keydown.esc.stop="closeSettings">
      <form class="drawer" role="dialog" aria-modal="true" aria-label="窗口设置" @submit.prevent="submitSettings">
        <header class="drawer-header"><h2>设置</h2><button class="icon-btn" type="button" title="关闭设置" aria-label="关闭设置" @click="closeSettings"><X :size="17"/></button></header>
        <div class="drawer-body">
          <McpSettings v-if="desktopMode" />
          <TabSettings v-if="settings.tabs" v-model="settings.tabs" />
          <label class="setting-line">外观<select v-model="settings.theme" v-focus><option value="system">跟随系统</option><option value="light">浅色</option><option value="dark">深色</option></select></label>
          <label class="setting-line">窗口透明度 <input v-model.number="settings.opacity" type="range" min="0.6" max="1" step="0.01"><span>{{ Math.round(settings.opacity * 100) }}%</span></label>
          <label class="setting-line">窗口置顶<input v-model="settings.alwaysOnTop" type="checkbox" class="todo-checkbox"></label>
          <label class="setting-line">贴边自动隐藏<input v-model="settings.dockEdgeHide" type="checkbox" class="todo-checkbox"></label>
          <label class="setting-line">复制后自动隐藏窗口<input v-model="settings.autoHideAfterCopy" type="checkbox" class="todo-checkbox"></label>
          <label class="field">全局热键<input v-model="settings.globalHotkey" required placeholder="Alt+Space" aria-describedby="hotkey-hint"><small id="hotkey-hint">例如 Alt+Space 或 Ctrl+Shift+Space。窗口内按 Alt+数字键 按顺序切换页签。</small></label>
          <button v-if="desktopMode" type="button" class="secondary-btn" @click="exportBackup">导出 SQLite 与旧版兼容备份</button>
          <div class="field">本地数据目录<div class="directory-row"><code :title="settings.dataDir">{{ settings.dataDir || '预览模式' }}</code><button type="button" class="secondary-btn" @click="selectDirectory">选择</button></div><small>目标已有数据时会加载该文件夹中的数据。</small></div>
        </div>
        <p v-if="dialogError" class="form-error" role="alert">{{ dialogError }}</p>
        <div class="drawer-actions"><button class="secondary-btn" type="button" :disabled="busySettings" @click="closeSettings">取消</button><button class="btn-primary" :disabled="busySettings">{{ busySettings ? '正在保存…' : '保存设置' }}</button></div>
      </form>
    </div>
  </main>
</template>
