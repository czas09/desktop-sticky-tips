import { onBeforeUnmount, ref } from 'vue'

export const agents = ['Codex', 'Antigravity'] as const
export type Agent = typeof agents[number]
export interface Session {
  agent: Agent
  id: string
  text: string
  start?: number
  end?: number
  top?: number
}
export interface Draft {
  key: string
  title: string
  group: string
  tags: string
  updated: number
  sessions: Session[]
}
interface Notebook {
  drafts: Draft[]
  editing: string
  expanded: number
  offset: number
}

export function tags(value: string) {
  return [...new Set(value.split(/[\s,，、#]+/).filter(Boolean))]
}

function examples(): Notebook {
  const ago = (minutes: number) => Date.now() - minutes * 60000
  return { editing:'', expanded:0, offset:0, drafts:[
    { key:'switch', title:'切回小贴士后，光标去了哪？', group:'桌面小贴士', tags:'交互 待验证', updated:ago(5),
      sessions:[
        { agent:'Codex', id:'019bf162-93d0-71eb-b60a-e21a706af482',
          text:`复现路径

在第二段选中一行，切回浏览器复制材料，再用 Alt + Space 唤回小贴士。文字还在，光标却跳到了末尾。

读到这里先记两个问题

1. 唤回窗口时，哪个控件先拿到焦点？
2. 编辑器是隐藏了，还是重新创建了？

下次试一下只切换页签。如果选区还在，就先看窗口唤回的代码。

还要拿一段很长的日志试一遍，确认滚动位置也能保留。` },
        { agent:'Antigravity', id:'5ed08ff1-88af-4167-b8bf-7b6c240efa31',
          text:'对照另一条思路，先记录当前选区和滚动位置。等输入框重新可见，再恢复选区，最后恢复滚动位置。' }
      ] },
    { key:'git', title:'Git 面板的长路径怎么显示', group:'桌面小贴士', tags:'界面', updated:ago(43),
      sessions:[{ agent:'Antigravity', id:'63992061-b324-4d72-ac4a-7e6559aa4b91',
        text:'先保留文件名和父目录，悬停再看完整路径。找两个同名文件试一下。' }] },
    { key:'queue', title:'队列里的任务为什么会重复执行', group:'源码阅读', tags:'并发 重试', updated:ago(130),
      sessions:[{ agent:'Codex', id:'019bf171-1287-7913-987a-24de86a03358',
        text:'超时只说明调用方没有收到回复。沿着入队和确认这两条路径，找一下任务 ID 在哪里生成。' }] },
    { key:'index', title:'再看一遍 SQLite 查询计划', group:'源码阅读', tags:'数据库', updated:ago(1500),
      sessions:[{ agent:'Codex', id:'019bf127-2869-7cfd-9801-54560fed95ea',
        text:'把两次 EXPLAIN 的结果贴在一起，比较排序那一步。' }] }
  ] }
}

export function useNotebook() {
  const key = 'sticky-tips.reading-preview.v1'
  const status = ref<'saved' | 'saving' | 'error'>('saved')
  function load(): Notebook {
    try {
      const value = localStorage.getItem(key)
      if (value) return JSON.parse(value)
    } catch { status.value = 'error' }
    return examples()
  }
  const book = ref(load())
  let timer = 0
  let dirty = false
  function save() {
    clearTimeout(timer)
    if (!dirty && status.value !== 'error') return
    try {
      localStorage.setItem(key, JSON.stringify(book.value))
      dirty = false
      status.value = 'saved'
    } catch { status.value = 'error' }
  }
  function queue(content = false) {
    dirty = true
    if (content && status.value !== 'error') status.value = 'saving'
    clearTimeout(timer)
    timer = window.setTimeout(save, 250)
  }
  function flushHidden() {
    if (document.hidden) save()
  }
  window.addEventListener('pagehide', save)
  window.addEventListener('blur', save)
  document.addEventListener('visibilitychange', flushHidden)
  onBeforeUnmount(() => {
    save()
    window.removeEventListener('pagehide', save)
    window.removeEventListener('blur', save)
    document.removeEventListener('visibilitychange', flushHidden)
  })
  return { book, status, queue, save }
}
