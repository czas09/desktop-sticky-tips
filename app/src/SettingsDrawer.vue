<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { confirm } from '@tauri-apps/plugin-dialog'
import {
  Settings2, X, Sun, Moon, Monitor, Pin, PanelRightClose, Copy, Keyboard,
  Folder, Archive, Check, StickyNote, Minus, Square, SquareCheck, ChevronRight
} from 'lucide-vue-next'
import { desktopMode } from './native'
import type { AppSettings } from './model'
import TabSettings from './TabSettings.vue'
import McpSettings from './McpSettings.vue'
import './settings.css'

const draft = defineModel<AppSettings>({ required: true })
const props = defineProps<{ busy: boolean, error: string }>()
const emit = defineEmits<{ close: [], save: [], choose: [], backup: [] }>()
const pages = desktopMode ? ['常规', '页签', 'MCP', '数据'] : ['常规', '页签', '数据']
const themes = [['system', '跟随系统', Monitor], ['light', '浅色', Sun], ['dark', '深色', Moon]] as const
const switches = [
  ['alwaysOnTop', '窗口置顶', Pin],
  ['dockEdgeHide', '贴边自动隐藏', PanelRightClose],
  ['autoHideAfterCopy', '复制后自动隐藏窗口', Copy]
] as const

const page = ref('常规')
const drawer = ref<HTMLElement>()
const body = ref<HTMLElement>()
const hotkey = ref<HTMLInputElement>()
const mcp = ref<InstanceType<typeof McpSettings>>()
const visitedMcp = ref(false)
const asking = ref(false)
const confirmationError = ref('')
const locked = computed(() => props.busy || asking.value || mcp.value?.busy)
const initial = JSON.parse(JSON.stringify(draft.value)) as AppSettings
const changes = computed(() => (Object.keys(initial) as (keyof AppSettings)[])
  .filter(key => JSON.stringify(initial[key]) !== JSON.stringify(draft.value[key])).length)

function focusPage() {
  drawer.value?.querySelector<HTMLButtonElement>('nav [aria-pressed=true]')?.focus()
}
onMounted(focusPage)
watch(locked, async pending => {
  if (pending) return
  await nextTick()
  if (!drawer.value?.contains(document.activeElement)) focusPage()
})
watch(page, name => {
  if (name === 'MCP') visitedMcp.value = true
  body.value?.scrollTo(0, 0)
})

async function finish(save: boolean) {
  if (locked.value) return
  if (save && !draft.value.globalHotkey.trim()) {
    page.value = '常规'
    await nextTick()
    hotkey.value?.focus()
    return
  }
  const pending = []
  if (!save && changes.value) pending.push('未保存的设置')
  if (mcp.value?.dirty) pending.push('未提交的 MCP 权限')
  if (pending.length) {
    confirmationError.value = ''
    asking.value = true
    try {
      const question = '放弃' + pending.join('和') + (save ? '并保存其他设置？' : '？')
      if (!(desktopMode ? await confirm(question) : window.confirm(question))) return
    } catch (error) {
      confirmationError.value = String(error)
      return
    } finally { asking.value = false }
  }
  if (save) emit('save')
  else emit('close')
}

function cycleFocus(event: KeyboardEvent) {
  if (!drawer.value) return
  const nodes = Array.from(drawer.value.querySelectorAll<HTMLElement>(
    'button:enabled, input:enabled, select:enabled, summary'
  )).filter(node => node.getClientRects().length)
  const first = nodes[0]
  const last = nodes[nodes.length - 1]
  if (event.target === (event.shiftKey ? first : last)) {
    event.preventDefault()
    const destination = event.shiftKey ? last : first
    destination?.focus()
  }
}
</script>

<template>
  <div class="overlay" @click.self="finish(false)" @keydown.esc.stop="finish(false)" @keydown.tab="cycleFocus">
    <div ref="drawer" class="prefs" role="dialog" aria-modal="true" aria-label="窗口设置">
      <header><Settings2 :size="20"/>设置
        <button aria-label="关闭设置" :disabled="locked" @click="finish(false)"><X :size="18"/></button>
      </header>
      <nav aria-label="设置分类">
        <button v-for="name in pages" :key="name" :aria-pressed="page===name" :disabled="locked"
          @click="page=name">{{ name }}</button>
      </nav>
      <div v-show="page!=='MCP'" ref="body" class="prefs-body" :inert="busy">
        <section v-show="page==='常规'">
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
            <input ref="hotkey" v-model="draft.globalHotkey" @keydown.enter.prevent="changes && finish(true)" type="text" required placeholder="Alt+Space" aria-label="全局热键" aria-describedby="hotkey-hint">
          </label>
          <p v-if="!draft.globalHotkey.trim()" role="alert">请输入全局热键</p>
          <p id="hotkey-hint">按 Alt + 1 至 9 切换前九个可见页签。</p>
        </section>
        <section v-show="page==='页签'">
          <TabSettings v-if="draft.tabs" v-model="draft.tabs"/>
        </section>
        <section v-show="page==='数据'">
          <h2>本地数据目录</h2>
          <button class="line group directory" :disabled="!desktopMode" @click="emit('choose')" :title="draft.dataDir">
            <Folder :size="17"/><span>{{ draft.dataDir || '预览模式' }}</span><ChevronRight :size="16"/>
          </button>
          <p v-if="desktopMode">切换目录后将加载目标目录已有的数据，并重置 MCP 授权。</p>
          <p v-else>请在桌面版中选择目录或导出备份。</p>
          <template v-if="desktopMode">
            <h2>备份</h2>
            <button class="line group" @click="emit('backup')">
              <Archive :size="17"/>导出 SQLite 与旧版兼容备份<ChevronRight :size="16"/>
            </button>
            <p>阅读草稿只包含在 SQLite 备份中。</p>
          </template>
        </section>
      </div>
      <p v-if="confirmationError" class="failure" role="alert">{{ confirmationError }}</p>
      <template v-if="page!=='MCP'">
        <p v-if="error" class="failure" role="alert">{{ error }}</p>
        <footer>
          <small role="status">{{ changes ? changes+' 项未保存' : '' }}</small>
          <button :disabled="locked" @click="finish(false)">取消</button>
          <button class="primary" :disabled="locked || !changes" @click="finish(true)">
            <Check :size="16"/>{{ busy ? '正在保存…' : '保存设置' }}
          </button>
        </footer>
      </template>
      <McpSettings v-if="visitedMcp" v-show="page==='MCP'" ref="mcp"/>
    </div>
  </div>
</template>
