import { onBeforeUnmount, ref } from 'vue'

export type Session = { key:string, agent:'Codex'|'Antigravity', id:string, name:string }
export type Draft = {
  key:string, session:string|null, title:string, text:string, group:string, tags:string,
  updated:number, start?:number, end?:number, top?:number
}
export type Topic = { key:string, name:string, sessions:Session[], drafts:Draft[] }
interface Library {
  topics:Topic[]
  topic:string
  draft:string
  expanded:(string|null)[]
}

function sample(): Library {
  const now = Date.now()
  function draft(key:string, session:string|null, title:string, group:string, tags:string, text:string, minutes:number): Draft {
    return {key, session, title, text, group, tags, updated:now - minutes*60000}
  }
  return {topic:'window', draft:'', expanded:['focus', null], topics:[
    {key:'window',name:'小贴士唤回与焦点恢复',sessions:[
      {key:'focus',agent:'Codex',name:'窗口切换时的焦点',id:'019bf162-93d0-71eb-b60a-e21a706af482'},
      {key:'scroll',agent:'Antigravity',name:'长文滚动位置',id:'5ed08ff1-88af-4167-b8bf-7b6c240efa31'}
    ], drafts:[
      draft('steps','focus','复现光标跳到末尾的问题','现象','待验证',
        '在第二段选中一行，切到浏览器复制材料，再用 Alt + Space 唤回。文字还在，光标却跳到了末尾。\n\n先看窗口显示时，哪个控件拿到了焦点。',5),
      draft('alternative','focus','只切页签会怎样？','思路','对照',
        '先切到待办，再切回来。如果选区还在，就去看窗口唤回的代码。',24),
      draft('restore','scroll','先恢复选区，再还原滚动','方案','长文本',
        '光标不一定在当前视口里。选完一段继续往下读，唤回时应该回到最后阅读的位置。',52),
      draft('todo',null,'下次拿真实日志再试一遍','随记','',
        '准备一份包含空行和缩进的长日志，分别在小窗和宽窗口里测。',18)
    ]},
    {key:'sql',name:'SQLite 查询计划',sessions:[
      {key:'idx',agent:'Codex',name:'索引与排序',id:'019bf127-2869-7cfd-9801-54560fed95ea'}
    ],drafts:[draft('compare','idx','对比两次查询计划','实验','数据库','加上联合索引以后，再看排序那一步有没有变化。',220)]},
    {key:'ideas',name:'下个版本的想法',sessions:[],drafts:[
      draft('keyboard',null,'键盘操作清单','随记','交互','记一下哪些地方需要鼠标才能操作。',820)
    ]}
  ]}
}

export function useLibrary() {
  const key = 'sticky-tips.reading-topics.preview.v1'
  const status = ref<'saved'|'pending'|'failed'>('saved')
  function load(): Library {
    try {
      const raw = localStorage.getItem(key)
      if (raw) return JSON.parse(raw)
    } catch { status.value = 'failed' }
    return sample()
  }
  const data = ref(load())
  let timer = 0
  let dirty = false
  function save() {
    clearTimeout(timer)
    if (!dirty && status.value !== 'failed') return
    try {
      localStorage.setItem(key, JSON.stringify(data.value))
      status.value = 'saved'
      dirty = false
    } catch { status.value = 'failed' }
  }
  function queue(edited = true) {
    dirty = true
    if (edited && status.value !== 'failed') status.value = 'pending'
    clearTimeout(timer)
    timer = window.setTimeout(save,250)
  }
  window.addEventListener('pagehide',save)
  window.addEventListener('blur',save)
  onBeforeUnmount(() => {
    save()
    window.removeEventListener('pagehide',save)
    window.removeEventListener('blur',save)
  })
  return {data,status,queue,save}
}
