<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Copy, Search, ArrowUpRight, FolderOpen, Braces, X, Pin, ChevronDown, Plus } from 'lucide-vue-next'
import { variables, fillVariables, webUrl, copyPanelNames, type Panel, type CopyPanelKind } from '../../src/model'

const props=defineProps<{kind:Panel}>()
const emit=defineEmits<{copy:[value:string],notify:[text:string]}>()
const source=ref({
  prompt:[
    ['交互走查','设计','请以{{角色}}的视角走查{{页面}}，按操作顺序列出阻碍、影响和改进建议。'],
    ['整理会议纪要','写作','从以下记录提取结论、负责人和截止日期。将有争议的部分单独列出。'],
    ['界面文案精简','设计','将{{文案}}缩短到 14 字以内，保留操作结果和必要条件。'],
    ['代码评审','开发','检查边界条件与错误处理，并给出最小复现步骤。']
  ],
  bookmark:[
    ['Vue.js 中文文档','开发','https://cn.vuejs.org/guide/'],
    ['Figma 社区','设计','https://www.figma.com/community'],
    ['MDN Web Docs','开发','https://developer.mozilla.org/zh-CN/'],
    ['Lucide 图标库','设计','https://lucide.dev/icons/'],
    ['TypeScript 手册','开发','https://www.typescriptlang.org/docs/'],
    ['Web 平台动态','开发','https://web.dev/']
  ],
  command:[
    ['查看工作区状态','Git','git status --short --branch'],
    ['查看最近提交','Git','git log -8 --oneline --graph'],
    ['启动本地预览','前端','npm.cmd run dev -- --port 1437'],
    ['检查类型','前端','npx vue-tsc --noEmit'],
    ['生成发布包','前端','npm.cmd run build']
  ],
  path:[
    ['交互原型','项目','D:/studio/sticky/app/design/tabs'],
    ['桌面客户端','项目','D:/studio/sticky/app/src-tauri'],
    ['界面截图','素材','D:/studio/assets/screenshots'],
    ['图标源文件','素材','D:/studio/assets/icons'],
    ['版本归档','交付','D:/studio/releases/windows'],
    ['交付说明','交付','D:/studio/releases/docs']
  ].map(([a,b,c])=>[a,b,c.replaceAll('/','\\')])
})
const kind=computed(()=>Object.hasOwn(source.value,props.kind)?props.kind as CopyPanelKind:'prompt')
const rows=computed(()=>source.value[kind.value])
const query=ref(''), filter=ref('全部'), selected=ref<string[]>()
const values=ref<Record<string,string>>({})
const dialog=ref<HTMLDialogElement>()
const draft=ref(['','',''])
const error=ref('')
const result=computed(()=>rows.value.filter(r=>(filter.value==='全部'||r[1]===filter.value)&&r.join(' ').toLowerCase().includes(query.value.trim().toLowerCase())))
function reset(){query.value=''; filter.value='全部'; selected.value=undefined}
watch(kind,reset)
function expand(row:string[]){
  selected.value=selected.value===row?undefined:row
  values.value=Object.create(null)
}
function save(){
  const r=draft.value.map(v=>v.trim())
  if (r.some(v=>!v)){error.value='请填写所有字段';return}
  if(kind.value==='bookmark'&&!webUrl(r[2])){error.value='请输入完整的 HTTP 或 HTTPS 网址';return}
  rows.value.push(r)
  reset()
  dialog.value?.close()
}
</script>
<template>
  <section :key="kind" :aria-label="copyPanelNames[kind]">
    <div class="bar"><Search/><input type="search" v-model="query" :placeholder="'搜索'+copyPanelNames[kind]" aria-label="搜索">
      <button class="primary" title="新建" @click="draft=['','',''];error='';dialog?.showModal()"><Plus/></button>
    </div>
    <div class="filters">
      <button v-for="f in new Set(['全部',...rows.map(r=>r[1])])" :key="f" :aria-pressed="filter===f" @click="filter=f">{{ f }}</button>
    </div>
    <p v-if="!result.length">没有匹配项。<button @click="reset">清除搜索和筛选</button></p>
    <template v-for="(row,i) in result" :key="rows.indexOf(row)">
      <h2 v-if="!i||rows.indexOf(row)===1&&rows[0]===result[0]">
        <template v-if="!rows.indexOf(row)"><Pin/>置顶</template>
        <template v-else>{{ filter==='全部'?'其他'+copyPanelNames[kind]:filter }} · {{ result.length-Number(result.includes(rows[0])) }}</template>
      </h2>
      <article class="group entry" :class="kind">
        <div class="row">
          <button class="grow stack" :title="row[2]" @click="kind==='prompt' && $event.shiftKey && variables(row[2]).length ? expand(row) : emit('copy',row[2])">
            <b v-if="kind==='bookmark'" class="site">{{ row[0][0] }}</b>
            <span class="grow">{{ row[0] }}
              <small v-if="kind==='bookmark'||kind==='path'" class="cut">{{ row[2].replace('https://','') }}</small>
            </span>
          </button>
          <button v-if="kind==='prompt'&&variables(row[2]).length" :aria-expanded="selected===row" class="tag" @click="expand(row)"><Braces/>填变量<ChevronDown/></button>
          <button v-if="kind==='bookmark'||kind==='path'" :title="kind==='path'?'定位':'打开'" @click="emit('notify',kind==='path'?'模拟定位 · '+row[0]:'模拟打开 · '+row[0])">
            <FolderOpen v-if="kind==='path'"/><ArrowUpRight v-else/>
          </button>
          <button :title="'复制'+row[0]" @click="emit('copy',row[2])"><Copy/></button>
        </div>
        <button v-if="kind==='command'" class="code" @click="emit('copy',row[2])"><b>›</b>{{ row[2] }}</button>
        <template v-if="kind==='prompt'">
          <p><template v-for="(part,j) in row[2].split(/(\{\{[^{}]+\}\})/)" :key="j"><mark v-if="j%2">{{ selected===row && values[part.slice(2,-2).trim()] || part }}</mark><template v-else>{{ part }}</template></template></p>
          <form v-if="selected===row" @submit.prevent="emit('copy',fillVariables(row[2],values))">
            <label v-for="key in variables(row[2])" :key="key">{{ key }}<input required v-model="values[key]"></label>
            <button class="primary"><Copy/>复制填写结果</button>
          </form>
        </template>
      </article>
    </template>
    <dialog ref="dialog">
      <form @submit.prevent="save">
        <h2>新建{{ copyPanelNames[kind] }}<button type="button" title="关闭" @click="dialog?.close()"><X/></button></h2>
        <label v-for="(name,i) in ['标题','分类',kind==='bookmark'?'网址':'内容']" :key="name">{{ name }}<textarea v-if="i===2" v-model="draft[i]" required/><input v-else v-model="draft[i]" required></label>
        <p role="alert" v-if="error">{{ error }}</p>
        <button class="primary">保存到示例列表</button>
      </form>
    </dialog>
  </section>
</template>
