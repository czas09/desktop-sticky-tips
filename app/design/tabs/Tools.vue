<script setup lang="ts">
import { ref, computed } from 'vue'
import { Bell, CalendarDays, Play, ArrowUpRight, Layers, CodeXml, BookOpen, Boxes, GitBranch, GitCommitHorizontal, Check, ChevronRight, X } from 'lucide-vue-next'
import { nextOccurrenceDetail, monthlyHit, type Panel } from '../../src/model'
defineProps<{kind:Panel}>()
const emit=defineEmits<{copy:[value:string],notify:[text:string]}>()

const sets={
  '箭头':'← ↑ → ↓ ↔ ↕ ↖ ↗ ↘ ↙ ⇠ ⇡ ⇢ ⇣ ⇄ ⇅ ⇒ ⇐ ⇔ ↩ ↪ ↵ ⤴ ⤵',
  '数学':'± × ÷ ≠ ≈ ∞ ≤ ≥ ∑ ∫ √ ∆ ∈ ∩ ∪ ∅ ∀ ∃',
  '标记':'★ ☆ ● ○ ◎ ◆ ◇ □ ■ ▲ △ ▼ ✓ ✗ ※ ♡ ♥ ♧',
  '标点':'「 」 『 』 【 】 〈 〉 《 》 … ·'
}
const category=ref<keyof typeof sets>('箭头')
const glyph=ref('↗')
const recent=ref(['→','✓','★','±','∞','※'])
function useGlyph(g:string){
  glyph.value=g
  recent.value=[g,...recent.value.filter(v=>v!==g)].slice(0,6)
  emit('copy',g)
}
const projects=[
  ['组件预览','ui-kit',6006,Boxes],['设计手册','guide',5173,BookOpen],
  ['工作台','workspace',3000,Layers],['接口文档','api-docs',8080,CodeXml]
] as const
const state=ref(['已就绪','未启动','未启动','未启动'])
function launch(i:number){
  if(state.value[i]==='已就绪'){emit('notify','模拟打开 localhost:'+projects[i][2]);return}
  const first=state.value[i]==='未启动'
  state.value[i]='等待端口'
  setTimeout(()=>state.value[i]=i===2&&first?'端口占用，重试':'已就绪',1000)
}
const reminders=ref([
  {time:'09:30',label:'晨间站会',repeat:'工作日',on:true},
  {time:'14:00',label:'设计评审',repeat:'今天 · 仅一次',on:true},
  {time:'16:30',label:'起身活动',repeat:'每天',on:true},
  {time:'18:00',label:'整理项目周报',repeat:'每周三',on:false},
  {time:'19:30',label:'月度归档',repeat:'每月 · 月末',on:true}
])
const now=new Date(2026,11,16,10,15)
const calendar=ref<HTMLDialogElement>()
const rule=ref({monthDays:[] as number[],monthEnd:true})
const draft=ref({...rule.value})
const upcoming=computed(()=>reminders.value.find(r=>r.on&&r.time>'10:15'&&
  (r.time!=='19:30'||monthlyHit(rule.value,now))))
const preview=computed(()=>nextOccurrenceDetail({
  ...draft.value, id:'monthly',label:'月度归档',repeat:'monthly',days:[],date:'',
  enabled:true,time:'19:30',order:0,lastFiredAt:0,updatedAt:0
},now))
function editMonth(){
  draft.value={...rule.value,monthDays:[...rule.value.monthDays]}
  calendar.value?.showModal()
}
function applyMonth(){
  rule.value=draft.value
  const {monthDays,monthEnd}=rule.value
  reminders.value[4].repeat='每月 · '+[...monthDays.map(d=>d+' 号'),...(monthEnd?['月末']:[])].join('、')
  calendar.value?.close()
}
const commits=[
  ['合并导航改版','7ad1e20','今天 16:42','Tabs.vue','tabs.css'],
  ['完善键盘切换','ed302ca','今天 15:20','Tabs.vue'],
  ['调整窗口边距','804be23','昨天 18:06','desktop.css'],
  ['增加页签选择器','dc81b60','昨天 11:42','Tabs.vue','model.ts'],
  ['更新项目说明','249ac54','周一 09:30','README.md']
]
const current=ref(commits[0])
const detail=ref<HTMLDialogElement>()
</script>

<template>
  <section v-if="kind==='symbols'" aria-label="字符">
    <div class="inspect">
      <strong>{{ glyph }}</strong>
      <div class="grow">字符预览<small>U+{{ glyph.codePointAt(0)?.toString(16).toUpperCase().padStart(4,'0') }}</small></div>
      <button class="primary" @click="useGlyph(glyph)">复制</button>
    </div>
    <h2>最近使用</h2>
    <div class="keys"><button v-for="g in recent" :key="g" @click="useGlyph(g)" @focus="glyph=g" @mouseenter="glyph=g">{{ g }}</button></div>
    <div class="filters"><button v-for="(_,key) in sets" :key="key" :aria-pressed="category===key" @click="category=key;glyph=sets[key][0]">{{ key }}</button></div>
    <div class="keys" :key="category"><button v-for="g in sets[category].split(' ')" :key="g" :aria-pressed="glyph===g" @click="useGlyph(g)" @focus="glyph=g" @mouseenter="glyph=g">{{ g }}</button></div>
  </section>

  <section v-else-if="kind==='launch'" aria-label="启动">
    <div class="scene ports">
      <b>本地服务 · {{ state.filter(s=>s==='已就绪').length }} / 4 已就绪</b>
      <div><span v-for="(p,i) in projects" :key="p[1]" :class="{live:state[i]==='已就绪'}">{{ p[2] }}</span></div>
    </div>
    <h2>开发项目</h2>
    <div class="group">
      <button v-for="(p,i) in projects" :key="p[1]" class="row project" :disabled="state[i]==='等待端口'" @click="launch(i)">
        <component :is="p[3]"/><span class="grow">{{ p[0] }}<small>D:\studio\{{ p[1] }}</small></span>
        <span :class="{accent:state[i]==='已就绪'}">{{ state[i] }}</span>
        <ArrowUpRight v-if="state[i]==='已就绪'"/><Play v-else/>
      </button>
    </div>
    <p>点击项目启动服务。端口就绪后打开网页。</p>
  </section>

  <section v-else-if="kind==='reminder'" aria-label="提醒">
    <div class="scene next">
      <b><Bell/>{{ upcoming?'今天下一项':'今天没有更多提醒' }}</b>
      <div v-if="upcoming"><strong>{{ upcoming.time }}</strong>{{ upcoming.label }}</div>
    </div>
    <h2><CalendarDays/>12 月 16 日 · 周三</h2>
    <div class="group">
      <div class="row alarm" v-for="r in reminders" :key="r.time" :class="{nextup:r===upcoming}">
        <b>{{ r.time }}</b>
        <button v-if="r.time==='19:30'" class="grow" title="编辑月度周期" @click="editMonth">
          <span class="grow">{{ r.label }}<small class="cut">{{ r.repeat }}</small></span><ChevronRight/>
        </button>
        <span v-else class="grow">{{ r.label }}<small>{{ r.repeat }}</small></span>
        <button role="switch" :aria-label="r.label" :aria-checked="r.on" @click="r.on=!r.on"></button>
      </div>
    </div>
    <dialog ref="calendar" aria-label="月度归档">
      <h2>月度归档 · 每月<button title="关闭" @click="calendar?.close()"><X/></button></h2>
      <div class="month">
        <label v-for="d in 31" :key="d"><input type="checkbox" v-model="draft.monthDays" :value="d">{{ d }}</label>
        <label><input type="checkbox" v-model="draft.monthEnd">月末</label>
      </div>
      <p>短月跳过不存在的日期。月末与同一天只提醒一次。</p>
      <div class="row"><b class="grow">{{ preview?'下次 · '+preview.text:'至少选择一天' }}</b>
        <button class="primary" :disabled="!preview" @click="applyMonth">应用</button>
      </div>
    </dialog>
  </section>

  <section v-else-if="kind==='git'" aria-label="Git">
    <div class="inspect repo"><GitBranch/><div class="grow">desktop-sticky-tips<small>dev · 跟踪 origin/dev</small></div><b class="accent">↑ 2　↓ 0</b></div>
    <h2><GitCommitHorizontal/>本地历史 · 5 条</h2>
    <div class="group history">
      <svg width="46" height="300" aria-hidden="true">
        <path d="M14 30 V270" stroke="var(--accent)"/>
        <path d="M14 30 C14 59 34 50 34 90 V210 C34 245 14 234 14 270" stroke="var(--sub)"/>
        <circle v-for="(_,i) in commits" :key="i" :cx="i%2?34:14" :cy="30+i*60" r="4" :stroke="i%2?'var(--sub)':'var(--accent)'"/>
      </svg>
      <button v-for="(c,i) in commits" :key="c[1]" class="row" @click="current=c;detail?.showModal()">
        <span class="grow">{{ c[0] }} <mark v-if="!i">dev</mark><mark v-if="i===2">main</mark><small>{{ c[1] }}　{{ c[2] }}</small></span><ChevronRight/>
      </button>
    </div>
    <dialog ref="detail">
      <h2>{{ current[0] }}<button title="关闭" @click="detail?.close()"><X/></button></h2>
      <p>{{ current[1] }} · {{ current[2] }}</p>
      <h2>变更文件</h2>
      <div class="group"><div v-for="file in current.slice(3)" :key="file" class="row"><Check/>{{ file }}</div></div>
    </dialog>
  </section>
</template>
