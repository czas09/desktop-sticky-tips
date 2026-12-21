<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watchEffect } from 'vue'
import { Bell, ChevronDown, CircleHelp, Folder, GitBranch, Globe, HardDrive, ListChecks,
  Maximize2, Minimize2, Minus, Moon, Rocket, StickyNote, Sun, Terminal, TextQuote, X } from 'lucide-vue-next'
import { allPanels, type Panel } from '../../src/model'
import CharacterMark from '../../src/CharacterMark.vue'
import Tasks from '../tabs/Tasks.vue'
import Library from '../tabs/Library.vue'
import SymbolPanel from '../../src/SymbolPanel.vue'
import { defaultSymbolGroups } from '../../src/symbols'
import Reminders from '../tabs/Reminders.vue'
import Tools from '../tabs/Tools.vue'
import '../tabs/tabs.css'
import DiskPanel from './DiskPanel.vue'

const tabs = [...allPanels, { id:'disk', title:'磁盘占用' } as const]
const icons = { todo:ListChecks, prompt:TextQuote, bookmark:Globe, command:Terminal,
  symbols:CharacterMark, launch:Rocket, reminder:Bell, git:GitBranch, path:Folder, disk:HardDrive }
const libraries = ['prompt','bookmark','command','path'] as const
const active = ref<Panel | 'disk'>('disk')
const index = computed(() => tabs.findIndex(t => t.id === active.value))
const theme = ref<'dark' | 'light'>('dark')
watchEffect(() => { document.documentElement.dataset.theme = theme.value })
const wide = ref(false)
const compact = ref(false)
const menu = ref<HTMLDialogElement>()
const help = ref<HTMLDialogElement>()
const background = ref(false)

function select(i: number) {
  menu.value?.close()
  active.value = tabs[i].id
  message.value = ''
  nextTick(() => document.getElementById('tab-' + active.value)?.focus())
}
function toggleCompact() {
  compact.value = !compact.value
  nextTick(() => document.querySelector<HTMLButtonElement>(compact.value ? '.compact-restore' : '#collapse')?.focus())
}
function shortcut(e: KeyboardEvent) {
  if (e.defaultPrevented || e.ctrlKey || e.metaKey || e.shiftKey || e.isComposing ||
    compact.value || document.querySelector('dialog[open]')) return
  const n = tabs.length
  if (e.altKey && /^[1-9]$/.test(e.key)) select(Number(e.key)-1)
  else if (!e.altKey && (e.target as Element)?.closest('.tab-group')) {
    const to = { Home:0, End:n-1, ArrowLeft:(index.value+n-1)%n, ArrowRight:(index.value+1)%n }
    if (!Object.hasOwn(to, e.key)) return
    select(to[e.key as keyof typeof to])
  } else return
  e.preventDefault()
}
const message = ref('')
const revert = ref<() => void>()
let timer = 0
function notify(text: string, undo?: () => void) {
  message.value = text
  revert.value = undo
  clearTimeout(timer)
  timer = window.setTimeout(() => message.value = '', undo ? 5000 : 3000)
}
const copied = ref(new Set<string>())
const groups = ref(defaultSymbolGroups())
async function copy(value: string) {
  try {
    await navigator.clipboard.writeText(value)
    copied.value = new Set([value])
    const snapshot = copied.value
    setTimeout(() => snapshot.clear(), 1400)
    notify('已复制')
    return true
  } catch { notify('剪贴板暂不可用，请再试一次'); return false }
}
onMounted(() => window.addEventListener('keydown', shortcut))
onBeforeUnmount(() => { window.removeEventListener('keydown', shortcut); clearTimeout(timer) })
</script>

<template>
  <main class="sticky-widget preview" :class="{ wide, 'is-compact':compact }">
    <header v-if="compact" class="compact-header">
      <button class="compact-restore" aria-label="展开桌面小贴士" @click="toggleCompact">
        <StickyNote :size="16"/>{{ background ? '磁盘扫描中' : '桌面小贴士' }}<ChevronDown :size="16"/>
      </button>
    </header>
    <div v-show="!compact" class="full-window">
      <header class="widget-header">
        <button class="current-panel" aria-label="全部页签" aria-haspopup="dialog" @click="menu?.showModal()">
          <component :is="icons[active]" :size="20"/>{{ tabs[index].title }}<ChevronDown :size="15"/>
        </button>
        <span class="drag-space"></span>
        <div class="header-actions">
          <button class="sample-note" aria-haspopup="dialog" @click="help?.showModal()">示例数据<CircleHelp :size="13"/></button>
          <button class="icon-btn" aria-label="切换主题" title="切换主题" @click="theme=theme==='dark'?'light':'dark'">
            <Sun v-if="theme==='dark'" :size="16"/><Moon v-else :size="16"/>
          </button>
          <button class="icon-btn resize" title="切换预览宽度" aria-label="切换预览宽度" @click="wide=!wide">
            <Minimize2 v-if="wide" :size="15"/><Maximize2 v-else :size="15"/>
          </button>
          <button id="collapse" class="icon-btn" title="收起到小窗" aria-label="收起到小窗" @click="toggleCompact"><Minus :size="16"/></button>
        </div>
      </header>
      <nav class="tab-group" role="tablist" aria-label="小贴士功能" :style="{ '--count':tabs.length, '--index':index }">
        <button v-for="(tab,i) in tabs" :id="'tab-'+tab.id" :key="tab.id" class="tab-btn" role="tab"
          :aria-label="tab.title" :title="tab.title+(i<9?' (Alt+'+(i+1)+')':'')" :aria-selected="active===tab.id"
          :tabindex="active===tab.id ? 0 : -1" @click="select(i)"><component :is="icons[tab.id]" :size="17"/></button>
        <div class="tab-highlight" aria-hidden="true">
          <span v-for="tab in tabs" :key="tab.id"><component :is="icons[tab.id]" :size="17"/></span>
        </div>
      </nav>
      <div class="workspace">
        <DiskPanel v-show="active==='disk'" :visible="active==='disk' && !compact"
          @background="background=$event" @copy="copy"/>
        <SymbolPanel v-show="active==='symbols'" v-model:groups="groups" :copied="copied" :copy-entry="entry=>copy(entry.value)"/>
        <div v-show="active!=='disk' && active!=='symbols'" class="desk other-tabs" :data-theme="theme">
          <div class="panes">
            <Tasks v-show="active==='todo'" @notify="notify"/>
            <Library v-for="kind in libraries" v-show="active===kind" :key="kind" :kind="kind" @copy="copy" @notify="notify"/>
            <Reminders v-show="active==='reminder'" @notify="notify"/>
            <Tools v-if="active==='git'||active==='launch'" :kind="active" @copy="copy" @notify="notify"/>
          </div>
        </div>
      </div>
      <button v-if="background && active!=='disk'" class="secondary-btn" @click="select(tabs.length-1)">本次磁盘扫描中 · 返回查看</button>
      <div v-if="message" role="status" class="undo-toast">{{ message }}
        <button v-if="revert" class="link-btn" @click="revert(); message=''">撤销</button>
      </div>
      <dialog ref="menu" class="panel-menu" aria-label="全部页签">
        <header class="drawer-header"><h2>全部页签</h2><button class="icon-btn" aria-label="关闭" @click="menu?.close()"><X :size="16"/></button></header>
        <button v-for="(tab,i) in tabs" :key="tab.id" class="panel-option" :aria-pressed="active===tab.id" @click="select(i)">
          <component :is="icons[tab.id]" :size="17"/>{{ tab.title }}<kbd v-if="i<9">Alt + {{ i+1 }}</kbd>
        </button>
      </dialog>
      <dialog ref="help" class="panel-menu" aria-label="原型说明">
        <header class="drawer-header"><h2>磁盘占用 · 交互原型</h2><button class="icon-btn" aria-label="关闭" @click="help?.close()"><X :size="16"/></button></header>
        <p>点黄色区域的盘符，切到 C 盘体验首次扫描，或只扫描「下载」。D 盘预置了一份扫描结果。</p>
        <p>扫描时试试切换页签或收起小窗。默认会停止扫描，勾选「仅本次允许后台完成」后可继续。</p>
        <p>数据、扫描耗时和文件定位均为模拟。不会访问本机文件。复制会写入剪贴板，刷新后恢复示例。</p>
      </dialog>
    </div>
  </main>
</template>

<style>
body { background:#101013 }
html[data-theme=light] body { background:#edece8 }
#app { display:grid; place-items:center }
.preview { width:min(100%,380px); height:min(100dvh,820px); border-radius:10px; backdrop-filter:none }
.preview.wide { width:min(100%,950px) }
.preview.is-compact { width:272px; height:50px }
.preview .sample-note {
  display:flex; align-items:center; gap:4px; color:var(--sub); border:none; cursor:pointer;
  font-size:12px; border-radius:7px; background:none; padding:5px;
}
.preview .sample-note:hover { background:var(--surface-pill) }
.preview .other-tabs { width:100%; height:100%; border:none; border-radius:0; background:none }
.preview .other-tabs .panes { margin:0 }
.preview .panel-menu p { color:var(--sub); font-size:13px; line-height:1.7 }
@media (width<=380px) {
  .preview .resize { display:none }
  .preview:not(.is-compact) { border:none; border-radius:0; height:100dvh }
}
</style>
