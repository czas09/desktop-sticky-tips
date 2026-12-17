<script setup lang="ts">
import { ref, nextTick, onMounted, onUnmounted } from 'vue'
import { ListChecks, TextQuote, Globe, Terminal, CaseSensitive, Rocket, Bell, GitBranch,
  Folder, Sun, Moon, ChevronDown, X } from 'lucide-vue-next'
import { allPanels, type Panel } from '../../src/model'
import { defaultSymbolGroups } from '../../src/symbols'
import SymbolPanel from '../../src/SymbolPanel.vue'
import Reminders from './Reminders.vue'
import Tasks from './Tasks.vue'
import Library from './Library.vue'
import Tools from './Tools.vue'
import '../../src/desktop.css'
import './tabs.css'

const icons = { todo:ListChecks, prompt:TextQuote, bookmark:Globe, command:Terminal,
  symbols:CaseSensitive, launch:Rocket, reminder:Bell, git:GitBranch, path:Folder }
const libraries=['prompt','bookmark','command','path'] as const
const active = ref<Panel>('todo')
const dark = ref(true)
const groups = ref([
  ...defaultSymbolGroups(),
  ...['箭头','数学','标记','标点'].map((title,i)=>({
    id:'example-'+i,title,
    entries:Array.from(['←↑→↓↔↕↖↗↘↙⇠⇡⇢⇣⇄⇅⇒⇐⇔↩↪↵⤴⤵','±×÷≠≈∞≤≥∑∫√∆∈∩∪∅∀∃','★☆●○◎◆◇□■▲△▼✓✗※♡♥♧','「」『』【】〈〉《》…·'][i],
      value=>({value,label:value}))
  }))
])
const copied = ref(new Set<string>())
const menu = ref<HTMLDialogElement>()
const message = ref('')
const undo = ref<(()=>void)>()
let timer = 0
function notify(text:string, revert?:()=>void) {
  clearTimeout(timer)
  message.value = text
  undo.value = revert
  timer = window.setTimeout(()=>message.value='',revert ? 5000 : 1800)
}
async function copy(value:string) {
  try { await navigator.clipboard.writeText(value)
    copied.value=new Set([value])
    window.setTimeout(()=>copied.value.delete(value),1400)
    notify('已复制到剪贴板') }
  catch { notify('剪贴板不可用，请检查浏览器权限') }
}
function select(id:Panel, focus=false) {
  menu.value?.close()
  message.value=''
  active.value=id
  if (focus) nextTick(()=>document.getElementById('nav-'+id)?.focus())
}
function shortcuts(e:KeyboardEvent) {
  if (document.querySelector('dialog[open]')) return
  const index=allPanels.findIndex(p=>p.id===active.value)
  if (e.altKey && /^[1-9]$/.test(e.key)) select(allPanels[+e.key-1].id,true)
  else if ((e.target as Element)?.closest('nav') && ['ArrowLeft','ArrowRight','Home','End'].includes(e.key)) {
    const i=({Home:0,End:8,ArrowLeft:index+8,ArrowRight:index+1} as Record<string,number>)[e.key]
    select(allPanels[i%9].id,true)
  } else return
  e.preventDefault()
}
onMounted(()=>window.addEventListener('keydown',shortcuts))
onUnmounted(()=>{clearTimeout(timer); window.removeEventListener('keydown',shortcuts)})
</script>

<template>
  <main class="desk" :data-theme="dark?'dark':'light'">
    <header>
      <button class="title" title="全部页签" @click="menu?.showModal()">
        <component :is="icons[active]"/>{{ allPanels.find(p=>p.id===active)?.title }}<ChevronDown/>
      </button>
      <button title="切换主题" @click="dark=!dark"><Sun v-if="dark"/><Moon v-else/></button>
    </header>
    <nav aria-label="业务页签" :style="{ '--index': allPanels.findIndex(p=>p.id===active) }">
      <button v-for="(p,i) in allPanels" :key="p.id" :id="'nav-'+p.id"
        :aria-label="p.title" :title="p.title+' (Alt+'+(i+1)+')'" :aria-pressed="active===p.id"
        :tabindex="active===p.id?0:-1" @click="select(p.id)"><component :is="icons[p.id]"/></button>
    </nav>
    <div class="panes">
      <Tasks v-show="active==='todo'" @notify="notify"/>
      <Library v-for="kind in libraries" :key="kind" v-show="active===kind" :kind="kind" @copy="copy" @notify="notify"/>
      <SymbolPanel v-show="active==='symbols'" v-model:groups="groups" :copied="copied" @copy="copy($event.value)"/>
      <Reminders v-show="active==='reminder'" @notify="notify"/>
      <Tools v-show="active==='git'||active==='launch'" :kind="active" @copy="copy" @notify="notify"/>
    </div>
    <dialog ref="menu" aria-label="全部页签">
      <h2>全部页签<button title="关闭" @click="menu?.close()"><X/></button></h2>
      <div class="group">
        <button class="row" v-for="(p,i) in allPanels" :key="p.id" @click="select(p.id,true)">
          <component :is="icons[p.id]"/>{{ p.title }}<kbd>Alt + {{ i+1 }}</kbd>
        </button>
      </div>
    </dialog>
    <aside v-if="message" role="status">{{ message }}<button v-if="undo" @click="undo();message=''">撤销</button></aside>
  </main>
</template>
