<script setup lang="ts">
import { computed, ref, nextTick } from 'vue'
import { Copy, Search, ArrowUpRight, FolderOpen, Braces, X, Pencil, ChevronDown, Plus, Folders, Trash2 } from 'lucide-vue-next'
import { variables, fillVariables, webUrl, copyPanelNames, type CopyPanelKind } from '../../src/model'

const props=defineProps<{kind:CopyPanelKind}>()
const emit=defineEmits<{copy:[value:string],notify:[text:string]}>()
const examples={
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
    ['提交前检查','Git','git status --short --branch\ngit diff --stat\ngit diff --cached --check'],
    ['查看最近提交','Git','git log -8 --oneline --graph'],
    ['启动本地预览','前端','cd app\nnpm.cmd run dev -- --port 1437'],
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
}

const kind=props.kind
const hints={path:'例如 D:\\项目\\设计稿',bookmark:'https://example.com',command:'输入指令，每行一条',prompt:'输入正文，可在下方插入变量'}
const rows=ref(examples[kind]).value
const categories=ref([...new Set(rows.map(r=>r[1]))])
const folded=ref(new Set<string>())
const query=ref('')
const searchFolded=ref(new Set<string>())
const collapsed=computed(()=>query.value.trim()?searchFolded.value:folded.value)
const results=computed(()=>categories.value.map(name=>({name,items:rows.filter(r=>
  r[1]===name && r.join(' ').toLowerCase().includes(query.value.trim().toLowerCase()))}))
  .filter(g=>!query.value.trim()||g.items.length))
const manager=ref<HTMLDialogElement>()
const groupName=ref(''), original=ref(''), groupError=ref('')
function editGroup(name=''){
  original.value=groupName.value=name
  groupError.value=''
}
function saveGroup(){
  const name=groupName.value.trim(), old=original.value
  if(!name||name!==old&&categories.value.includes(name)){
    groupError.value='请输入不重复的分类名称';return
  }
  if(old){
    categories.value.splice(categories.value.indexOf(old),1,name)
    rows.filter(r=>r[1]===old).forEach(r=>r[1]=name)
    if(folded.value.delete(old)) folded.value.add(name)
  }else categories.value.push(name)
  editGroup()
}
function removeGroup(name:string){
  categories.value.splice(categories.value.indexOf(name),1)
  folded.value.delete(name)
  editGroup()
}
const selected=ref<string[]>()
const fills=new Map<string[],Record<string,string>>()
const values=ref<Record<string,string>>(Object.create(null))
function expand(row:string[]){
  if(selected.value===row){selected.value=undefined;return}
  selected.value=row
  if(!fills.has(row)) fills.set(row,Object.create(null))
  values.value=fills.get(row)!
}
const dialog=ref<HTMLDialogElement>()
const content=ref<HTMLTextAreaElement>()
const editing=ref<string[]>()
const draft=ref(['','',''])
const variable=ref(''), error=ref('')
function edit(row?:string[],category=categories.value[0]){
  editing.value=row
  draft.value=row?[...row]:['',category||'','']
  variable.value=error.value=''
  dialog.value?.showModal()
}
async function insert(name:string){
  const field=content.value!
  if(!name.trim()||/[{}\n]/.test(name)){error.value='变量名不能为空或包含大括号';return}
  field.setRangeText('{{'+name.trim()+'}}',field.selectionStart,field.selectionEnd,'end')
  draft.value[2]=field.value
  error.value=variable.value=''
  await nextTick()
  field.focus()
}
async function save(){
  const [title,category,body]=draft.value
  const r=[title.trim(),category.trim(),body]
  if(r.some(v=>!v.trim())){error.value='请填写所有字段';return}
  if(kind==='bookmark'&&!webUrl(body)){error.value='请输入完整的 HTTP 或 HTTPS 网址';return}
  if(kind==='prompt'&&variable.value.trim()){error.value='请先插入变量或清空变量名';return}
  if(!categories.value.includes(r[1])) categories.value.push(r[1])
  const index=editing.value?rows.indexOf(editing.value):rows.length
  if(editing.value) fills.delete(editing.value)
  rows.splice(index,editing.value?1:0,r)
  folded.value.delete(r[1])
  query.value=''
  dialog.value?.close()
  await nextTick()
  document.getElementById(kind+'-'+index)?.scrollIntoView({block:'nearest'})
}
</script>
<template>
  <section :aria-label="copyPanelNames[kind]">
    <div class="bar"><Search/><input type="search" v-model="query" @input="searchFolded.clear()" :placeholder="'搜索'+copyPanelNames[kind]" aria-label="搜索">
      <button title="管理分类" @click="editGroup();manager?.showModal()"><Folders/>分类</button>
      <button class="primary" title="新建" @click="edit()"><Plus/></button>
    </div>
    <p v-if="!results.length">没有匹配项。<button @click="query=''">清除搜索</button></p>
    <div v-for="{name,items} in results" :key="name" class="category">
      <h2>
        <button class="grow" :aria-expanded="!collapsed.has(name)" @click="collapsed.has(name)?collapsed.delete(name):collapsed.add(name)">
          <ChevronDown/>{{ name }} · {{ items.length }}
        </button>
        <button :title="'在'+name+'新建'" @click="edit(undefined,name)"><Plus/></button>
      </h2>
      <div v-show="!collapsed.has(name)">
        <article v-for="row in items" :key="rows.indexOf(row)" :id="kind+'-'+rows.indexOf(row)" class="group entry" :class="kind">
          <div class="row">
            <button class="grow stack" :title="row[2]" @click="kind==='prompt' && $event.shiftKey && variables(row[2]).length ? expand(row) : emit('copy',row[2])">
              <b v-if="kind==='bookmark'" class="site">{{ row[0][0] }}</b>
              <span class="grow">{{ row[0] }}
                <small v-if="kind==='bookmark'||kind==='path'" class="cut">{{ row[2].replace('https://','') }}</small>
              </span>
            </button>
            <button v-if="kind==='prompt'&&variables(row[2]).length" :aria-expanded="selected===row" class="tag" @click="expand(row)"><Braces/>填变量</button>
            <button v-if="kind==='bookmark'||kind==='path'" :title="kind==='path'?'定位':'打开'" @click="emit('notify',kind==='path'?'模拟定位 · '+row[0]:'模拟打开 · '+row[0])">
              <FolderOpen v-if="kind==='path'"/><ArrowUpRight v-else/>
            </button>
            <button :title="'编辑'+row[0]" @click="edit(row)"><Pencil/></button>
            <button :title="'复制'+row[0]" @click="emit('copy',row[2])"><Copy/>{{ kind==='command'?'全部':'' }}</button>
          </div>
          <div v-if="kind==='command'" class="lines">
            <button v-for="(line,j) in row[2].split(/\r?\n/)" :key="j" :disabled="!line.trim()" :title="'复制第 '+(j+1)+' 行'" class="code" @click="emit('copy',line)">
              <b>{{ j+1 }}</b><span class="grow">{{ line }}</span><Copy/>
            </button>
          </div>
          <template v-if="kind==='prompt'">
            <p><template v-for="(part,j) in row[2].split(/(\{\{[^{}\n]+\}\})/)" :key="j"><mark v-if="j%2">{{ selected===row && values[part.slice(2,-2).trim()] || part }}</mark><template v-else>{{ part }}</template></template></p>
            <form v-if="selected===row" @submit.prevent="emit('copy',fillVariables(row[2],values))">
              <label v-for="key in variables(row[2])" :key="key">{{ key }}<textarea rows="2" required v-model="values[key]"/></label>
              <button class="primary"><Copy/>复制填写结果</button>
            </form>
          </template>
        </article>
      </div>
    </div>
    <dialog ref="manager" aria-label="管理分类">
      <form @submit.prevent="saveGroup">
        <h2>管理分类<button type="button" title="关闭" @click="manager?.close()"><X/></button></h2>
        <div class="group">
          <div class="row" v-for="name in categories" :key="name">
            <span class="grow">{{ name }} · {{ rows.filter(r=>r[1]===name).length }}</span>
            <button type="button" :title="'重命名'+name" @click="editGroup(name)"><Pencil/></button>
            <button type="button" title="仅可移除空分类" :disabled="categories.length===1||rows.some(r=>r[1]===name)" @click="removeGroup(name)"><Trash2/></button>
          </div>
        </div>
        <label>分类名称<input required maxlength="30" v-model="groupName" placeholder="例如 研发工具"></label>
        <p v-if="groupError" role="alert">{{ groupError }}</p>
        <button class="primary">{{ original?'保存名称':'新建分类' }}</button>
        <button type="button" v-if="original" @click="editGroup()">取消重命名</button>
      </form>
    </dialog>
    <dialog ref="dialog">
      <form @submit.prevent="save">
        <h2>{{ editing?'编辑':'新建' }}{{ copyPanelNames[kind] }}<button type="button" title="关闭" @click="dialog?.close()"><X/></button></h2>
        <label>标题<input placeholder="输入便于查找的名称" v-model="draft[0]" required maxlength="120"></label>
        <label>分类<input placeholder="选择或输入分类" v-model="draft[1]" :list="kind+'-choices'" maxlength="30" required></label>
        <datalist :id="kind+'-choices'"><option v-for="c in categories" :key="c">{{ c }}</option></datalist>
        <div class="choices"><button v-for="c in categories" type="button" :key="c" :aria-pressed="draft[1]===c" @click="draft[1]=c">{{ c }}</button></div>
        <label class="vertical">{{ kind==='bookmark'?'网址':kind==='path'?'路径':kind==='command'?'指令内容':'正文' }}
          <textarea ref="content" :placeholder="hints[kind]" v-model="draft[2]" required :rows="kind==='prompt'||kind==='command'?5:2"/>
        </label>
        <template v-if="kind==='prompt'">
          <div class="bar"><Braces/><input v-model="variable" aria-label="变量名" placeholder="变量名，如原文" @keydown.enter.prevent="insert(variable)">
            <button type="button" class="accent" @click="insert(variable)">插入变量</button>
          </div>
          <p>在正文光标处插入 <mark v-text="'{{变量名}}'"/>。点下方名称可再次插入，使用时只需填一次。</p>
          <div class="choices"><button v-for="key in variables(draft[2])" :key="key" type="button" @click="insert(key)"><Braces/>{{ key }}</button></div>
        </template>
        <p v-if="kind==='command'">每行一条指令。保存后可点单行复制，或点「全部」保留换行复制整张卡片。</p>
        <p role="alert" v-if="error">{{ error }}</p>
        <button class="primary">保存</button>
      </form>
    </dialog>
  </section>
</template>
