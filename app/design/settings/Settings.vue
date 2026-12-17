<script setup lang="ts">
import { computed, ref, watch, nextTick, toRaw } from 'vue'
import {
  Settings2, X, Sun, Moon, Monitor, Pin, PanelRightClose, Copy, Keyboard,
  GripVertical, ChevronUp, ChevronDown, RotateCcw, ShieldCheck, History,
  Folder, Archive, Check, StickyNote, Eye, EyeOff, Minus,
  Square, SquareCheck, ChevronRight
} from 'lucide-vue-next'
import { allPanels, tabSettings, type Theme } from '../../src/model'
import { useSorting } from '../../src/sorting'

const pages = ['常规', '页签', 'MCP', '数据']
const themes = [['system', '跟随系统', Monitor], ['light', '浅色', Sun], ['dark', '深色', Moon]] as const
const switches = [
  ['alwaysOnTop', '窗口置顶', Pin],
  ['dockEdgeHide', '贴边自动隐藏', PanelRightClose],
  ['autoHideAfterCopy', '复制后自动隐藏窗口', Copy]
] as const
const page = ref(0)
const opened = ref(true)
const saved = ref({
  theme: 'dark' as Theme, opacity: .75, alwaysOnTop: false, dockEdgeHide: true,
  autoHideAfterCopy: false, globalHotkey: 'Alt+Space', tabs: tabSettings(),
  dataDir: 'D:\\StickyTips'
})
const draft = ref(cloneSaved())
function cloneSaved(): typeof saved.value {
  return structuredClone(toRaw(saved.value))
}
const changes = computed(() => (Object.keys(saved.value) as (keyof typeof saved.value)[])
  .filter(key => JSON.stringify(saved.value[key]) !== JSON.stringify(draft.value[key])).length)
const message = ref('')
const body = ref<HTMLElement>()
watch(page, () => { body.value?.scrollTo(0, 0); message.value = '' })
watch(draft, () => message.value = '', { deep: true, flush: 'sync' })
function close() {
  if (changes.value && !confirm('放弃未保存的设置？')) return
  policy.value = clients.value.get(profile.value)?.slice() ?? modules.map(() => 0)
  message.value = ''
  draft.value = cloneSaved()
  opened.value = false
}
async function save() {
  if (!draft.value.globalHotkey.trim()) {
    page.value = 0
    await nextTick()
    body.value?.querySelector<HTMLInputElement>('input[type=text]')?.focus()
    return
  }
  if (draft.value.dataDir !== saved.value.dataDir) {
    if (!confirm('模拟切换数据目录。正式版会加载目标数据并重置 MCP 授权，继续吗？')) return
    clients.value.clear()
    policy.value.fill(0)
    history.value = []
  }
  saved.value = structuredClone(toRaw(draft.value))
  message.value = '已保存到本次预览'
}
const list = ref<HTMLElement | null>(null)
const titles = Object.fromEntries(allPanels.map(item => [item.id, item.title]))
const visible = computed(() => draft.value.tabs.filter(t => t.visible))
function move(from: number, to: number) {
  const tabs = draft.value.tabs
  tabs.splice(to, 0, ...tabs.splice(from, 1))
}
useSorting(list, move)

// 仅在内存中演示服务和授权的独立生命周期。
const enabled = ref(false)
const profile = ref('codex')
const modules = ['待办', '提示词', '指令', '网址', '提醒']
const levels = ['禁止', '只读', '读写', '读写和删除']
const clients = ref(new Map<string, number[]>())
const policy = ref(modules.map(() => 0))
const history = ref<string[]>([])
watch(profile, name => {
  policy.value = clients.value.get(name)?.slice() ?? modules.map(() => 0)
  message.value = ''
})
function authorize(remove = false) {
  const action = remove ? '撤销授权' : '确认授权'
  const name = profile.value
  const summary = modules.map((m,i) => m + ' · ' + levels[policy.value[i]]).join('\n')
  if (!confirm(action + ' · ' + name + (remove ? '' : '\n' + summary))) return
  if (remove) {
    clients.value.delete(name)
    policy.value.fill(0)
  } else clients.value.set(name, policy.value.slice())
  history.value.unshift(name + ' · ' + action)
  message.value = '已模拟' + action
}
</script>

<template>
  <div class="prefs" :data-theme="draft.theme" @keydown.esc.stop="close">
    <button v-if="!opened" class="primary reopen" @click="opened=true">重新打开设置</button>
    <template v-else>
      <header><Settings2 :size="20"/>设置
        <button aria-label="关闭设置" @click="close"><X :size="18"/></button>
      </header>
      <nav aria-label="设置分类">
        <button v-for="(name,i) in pages" :key="name" :aria-pressed="page===i"
          @click="page=i">{{ name }}</button>
      </nav>
      <main ref="body">
        <section v-show="page===0">
          <h2>外观</h2>
          <div class="scene" aria-label="窗口效果预览">
            <div class="note" :style="{ '--alpha': draft.opacity }">
              <div><StickyNote :size="15"/>桌面小贴士<Pin :size="13" :fill="draft.alwaysOnTop?'currentColor':'none'"/><Minus :size="14"/></div>
              <div><Square :size="14"/>整理会议笔记</div>
              <div><SquareCheck :size="14"/><s>更新项目进度</s></div>
            </div>
          </div>
          <div class="options">
            <button v-for="[key,label,icon] in themes" :key="key" :aria-pressed="draft.theme===key"
              @click="draft.theme=key"><component :is="icon" :size="15"/>{{ label }}</button>
          </div>
          <label class="line range">窗口透明度
            <input v-model.number="draft.opacity" type="range" min=".6" max="1" step=".01">
            <strong>{{ Math.round(draft.opacity*100) }}%</strong>
          </label>
          <h2>窗口行为</h2>
          <div class="group">
            <label v-for="[key,label,icon] in switches" :key="key" class="line">
              <component :is="icon" :size="16"/>{{ label }}
              <input v-model="draft[key]" type="checkbox" role="switch">
            </label>
          </div>
          <h2>快捷键</h2>
          <label class="line group"><Keyboard :size="16"/>全局热键
            <input v-model="draft.globalHotkey" type="text" required aria-label="全局热键">
          </label>
          <p v-if="!draft.globalHotkey.trim()" role="alert">请输入全局热键</p>
          <p>在小贴士内按 Alt + 数字键，按顺序切换页签。</p>
        </section>
        <section v-show="page===1">
          <h2>显示与排序 · {{ visible.length }} / {{ draft.tabs.length }}
            <button @click="draft.tabs=tabSettings()"><RotateCcw :size="14"/>恢复默认</button>
          </h2>
          <p>拖动左侧手柄或点击箭头排序，至少保留一项。</p>
          <div ref="list" class="group">
            <div v-for="(tab,i) in draft.tabs" :key="tab.id" class="line sortable-item" :class="{ muted: !tab.visible }">
              <GripVertical class="drag-handle" :size="16"/>{{ titles[tab.id] }}
              <kbd v-if="tab.visible">Alt + {{ visible.indexOf(tab)+1 }}</kbd>
              <button :disabled="!i" :aria-label="'上移'+titles[tab.id]" @click="move(i,i-1)"><ChevronUp :size="16"/></button>
              <button :disabled="i===draft.tabs.length-1" :aria-label="'下移'+titles[tab.id]" @click="move(i,i+1)"><ChevronDown :size="16"/></button>
              <button :disabled="tab.visible && visible.length===1" :aria-pressed="tab.visible"
                :aria-label="'显示'+titles[tab.id]" @click="tab.visible=!tab.visible">
                <component :is="tab.visible?Eye:EyeOff" :size="16"/>
              </button>
            </div>
          </div>
        </section>
        <section v-show="page===2">
          <label class="line group"><ShieldCheck :size="17"/>启用 MCP 服务
            <input v-model="enabled" type="checkbox" role="switch">
          </label>
          <p>仅限本机。服务开关立即生效，只向可信客户端授权。同一系统账户下的进程可共享凭据。</p>
          <h2>客户端</h2>
          <div class="options">
            <button v-for="name in new Set(['codex','antigravity',...clients.keys()])" :key="name"
              :aria-pressed="profile===name" @click="profile=name">{{ name }}</button>
          </div>
          <input v-model.trim="profile" aria-label="客户端名称" placeholder="客户端名称" maxlength="48">
          <h2>模块权限</h2>
          <div class="group">
            <label v-for="(name,i) in modules" :key="name" class="line">{{ name }}
              <select v-model.number="policy[i]"><option v-for="(level,n) in levels" :key="n" :value="n">{{ level }}</option></select>
            </label>
          </div>
          <details><summary><History :size="15"/>操作历史与回收站</summary>
            <p v-for="(entry,i) in history" :key="i">{{ entry }}</p>
            <p>回收站为空。删除的记录可在 30 天内恢复。</p>
          </details>
        </section>
        <section v-show="page===3">
          <h2>本地数据目录</h2>
          <button class="line group" @click="draft.dataDir=draft.dataDir==='D:\\StickyTips'?'E:\\TipsBackup':'D:\\StickyTips'">
            <Folder :size="17"/>{{ draft.dataDir }}<ChevronRight :size="16"/>
          </button>
          <p>保存时将加载目标目录已有的数据，并重置 MCP 授权。</p>
          <h2>备份</h2>
          <button class="line group" @click="message='预览模式未写入文件'"><Archive :size="17"/>导出 SQLite 与旧版兼容备份<ChevronRight :size="16"/></button>
        </section>
      </main>
      <footer v-if="page===2">
        <small role="status">{{ message || '授权独立生效' }}</small>
        <button v-if="clients.has(profile)" @click="authorize(true)">撤销授权</button>
        <button class="primary" :disabled="!profile" @click="authorize()">{{ clients.has(profile)?'更新授权':'配对并授权' }}</button>
      </footer>
      <footer v-else>
        <small role="status">{{ message || (changes ? changes+' 项未保存' : '') }}</small>
        <button @click="close">取消</button>
        <button class="primary" :disabled="!changes" @click="save"><Check :size="16"/>保存设置</button>
      </footer>
    </template>
  </div>
</template>

<style scoped src="./settings.css"></style>
