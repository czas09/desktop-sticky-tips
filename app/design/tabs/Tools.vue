<script setup lang="ts">
import GitDetail from "../../src/GitDetail.vue"
import { ref, computed, nextTick } from 'vue'
import { ArrowLeft, Play, ArrowUpRight, Layers, CodeXml, BookOpen, Boxes, GitBranch, GitCommitHorizontal, ChevronRight } from 'lucide-vue-next'
import { type Panel } from '../../src/model'
defineProps<{kind:Panel}>()
const emit=defineEmits<{copy:[value:string],notify:[text:string]}>()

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
const commits=[
  ['合并导航改版','7ad1e20','今天 16:42','Tabs.vue','tabs.css'],
  ['完善键盘切换','ed302ca','今天 15:20','Tabs.vue'],
  ['调整窗口边距','804be23','昨天 18:06','desktop.css'],
  ['增加页签选择器','dc81b60','昨天 11:42','Tabs.vue','model.ts'],
  ['更新项目说明','249ac54','周一 09:30','README.md']
]
const current=ref<string[]>()
const repo={root:'demo',branch:'dev',head:'',changes:[],tracking:'',main:null,trees:'',commits:[],more:false}
const commit=computed(()=>{
  const [title,id,date]=current.value!
  return {title,id:id.padEnd(40,'0'),date,author:'林夏',refs:id===commits[0][1]?'dev':'',parents:[]}
})
const summary=computed(()=>{
  const files=current.value!.slice(3)
  return {commit:[commit.value.title,...files.flatMap(f=>[':100644 100644 abc def M',f]),
    ...files.map(f=>'2\t1\t'+f)].join('\0')}
})
const back=ref<HTMLButtonElement>()
let previous:HTMLButtonElement
function inspect(row:string[],event:MouseEvent){
  previous=event.currentTarget as HTMLButtonElement
  current.value=row
  nextTick(()=>back.value?.focus())
}
function close(){
  current.value=undefined
  nextTick(()=>previous.focus())
}
</script>

<template>
  <section v-if="kind==='launch'" aria-label="启动">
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

  <section v-else-if="kind==='git'" aria-label="Git" @keydown.esc="current && close()">
    <template v-if="current">
      <button ref="back" class="accent" @click="close"><ArrowLeft/>返回泳道图</button>
      <GitDetail :repo="repo" :commit="commit" :summary="summary" @copy="emit('copy',$event)"/>
    </template>
    <div v-show="!current">
    <div class="inspect repo"><GitBranch/><div class="grow">desktop-sticky-tips<small>dev · 跟踪 origin/dev</small></div><b class="accent">↑ 2　↓ 0</b></div>
    <h2><GitCommitHorizontal/>本地历史 · 5 条</h2>
    <div class="group history">
      <svg width="46" height="300" aria-hidden="true">
        <path d="M14 30 V270" stroke="var(--accent)"/>
        <path d="M14 30 C14 59 34 50 34 90 V210 C34 245 14 234 14 270" stroke="var(--sub)"/>
        <circle v-for="(_,i) in commits" :key="i" :cx="i%2?34:14" :cy="30+i*60" r="4" :stroke="i%2?'var(--sub)':'var(--accent)'"/>
      </svg>
      <button v-for="(c,i) in commits" :key="c[1]" class="row" @click="inspect(c,$event)">
        <span class="grow">{{ c[0] }} <mark v-if="!i">dev</mark><mark v-if="i===2">main</mark><small>{{ c[1] }}　{{ c[2] }}</small></span><ChevronRight/>
      </button>
    </div>
    </div>
  </section>
</template>
