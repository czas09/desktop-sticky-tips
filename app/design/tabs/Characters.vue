<script setup lang="ts">
import { computed, ref } from 'vue'
import { History, Check } from 'lucide-vue-next'
import { defaultSymbolGroups, grayCircleFilter, type SymbolEntry, type SymbolGroup } from '../../src/symbols'
import SymbolPanel from '../../src/SymbolPanel.vue'

const props=defineProps<{copyText:(value:string)=>Promise<boolean>,copied:Set<string>}>()
const punctuation=[
  ['“”','双引号'],['‘’','单引号'],['「」','直角引号'],['『』','双直角引号'],
  ['《》','书名号'],['〈〉','单书名号'],
  ['（）','圆括号'],['【】','方头括号'],['〔〕','六角括号'],['()','半角圆括号'],
  ['[]','方括号'],['{}','花括号'],['""','半角双引号'],["''",'半角单引号'],
  ['<>','尖括号'],['……','省略号'],['·','间隔号'],['、','顿号']
]
const groups=ref<SymbolGroup[]>([
  {id:'punctuation',title:'标点',entries:punctuation.map(([value,label])=>({value,label}))},
  ...defaultSymbolGroups(),
  ...['箭头','数学','标记'].map((title,i)=>({
    id:'example-'+i,title,
    entries:Array.from(['←↑→↓↔↕↖↗↘↙⇠⇡⇢⇣⇄⇅⇒⇐⇔↩↪↵⤴⤵','±×÷≠≈∞≤≥∑∫√∆∈∩∪∅∀∃','★☆●○◎◆◇□■▲△▼✓✗※♡♥♧'][i],
      value=>({value,label:value}))
  }))
])
const history=ref<string[]>([])
const recent=computed(()=>{
  const entries=groups.value.flatMap(group=>group.entries)
  return history.value.flatMap(value=>entries.find(item=>item.value===value)??[])
})
async function use(entry:SymbolEntry){
  if(await props.copyText(entry.value)){
    history.value=[entry.value,...recent.value.map(e=>e.value).filter(v=>v!==entry.value)].slice(0,6)
    return true
  }
  return false
}
</script>

<template>
  <section class="characters" aria-label="字符">
    <div class="recent">
      <h2><History/>最近使用</h2>
      <div v-if="recent.length" class="symbol-grid">
        <button v-for="entry in recent" :key="entry.value" class="symbol-key"
          :title="entry.label" :aria-label="'再次复制 '+entry.label" @click="use(entry)">
          <span :style="{ color: entry.starColor, filter: entry.circleColor ? grayCircleFilter : undefined }">{{ entry.starColor ? '★' : entry.value }}</span>
          <Check v-if="copied.has(entry.value)" class="key-mark"/>
        </button>
      </div>
      <p v-else>单击字符即可复制，最近使用的字符会显示在这里。</p>
    </div>
    <SymbolPanel v-model:groups="groups" :copied="copied" :copy-entry="use"/>
  </section>
</template>
