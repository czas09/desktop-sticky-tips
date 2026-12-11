import { defaultSymbolGroups, type SymbolGroup } from './symbols'

export type PriorityColor = 'red' | 'amber' | 'blue' | 'green' | 'purple' | null
export type CopyPanelKind = 'prompt' | 'bookmark' | 'command'
export type Panel = 'todo' | CopyPanelKind | 'symbols'
export const copyPanelNames = { prompt: '提示词', bookmark: '网址', command: '指令' } satisfies Record<CopyPanelKind, string>
export type Theme = 'system' | 'light' | 'dark'
export interface TodoItem {
  id: string
  title: string
  completed: boolean
  color: PriorityColor
  tags: string[]
  pinned: boolean
  order: number
  createdAt: number
  updatedAt: number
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
export interface AppSettings {
  theme: Theme
  opacity: number
  alwaysOnTop: boolean
  dockEdgeHide: boolean
  globalHotkey: string
  autoHideAfterCopy: boolean
  dataDir: string
}
export interface AppData {
  version: 1
  todos: TodoItem[]
  prompts: SnippetItem[]
  commands: SnippetItem[]
  symbolGroups: SymbolGroup[]
  bookmarks: BookmarkItem[]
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
    settings: { theme: 'dark', opacity: 1, alwaysOnTop: true, dockEdgeHide: true, globalHotkey: 'Alt+Space', autoHideAfterCopy: false, dataDir: directory },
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
    symbolGroups: defaultSymbolGroups(),
    bookmarks: [
      ['Microsoft Learn', 'https://learn.microsoft.com/zh-cn/', '文档', 'MS', '#0f6cbd'],
      ['MDN Web 文档', 'https://developer.mozilla.org/zh-CN/', '开发', 'MDN', '#374785'],
      ['飞书文档', 'https://www.feishu.cn/product/docs', '工作', '飞', '#176bdb'],
    ].map(([title, url, category, iconText, iconColor], order) => ({ id: crypto.randomUUID(), title, url, category, iconText, iconColor, pinned: order === 0, order, updatedAt: now })),
  }
}
