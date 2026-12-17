<script setup lang="ts">
import { ref, computed } from 'vue'
import { Check, Pin, Plus, CornerDownLeft, ListFilter } from 'lucide-vue-next'
const emit=defineEmits<{ notify:[text:string, undo:()=>void] }>()
const tasks=ref(['确认新版导航的键盘顺序','整理评审记录，标出待确认项','补齐深色模式截图','更新组件使用说明','预约周五的会议室','导出图标资源','检查空状态文案'].map((title,i)=>({
  title, pinned:i===0, completed:i>4, id:i, tag:['设计','评审','设计','文档','日程','设计','文档'][i]
})))
const draft=ref('')
const tag=ref('')
const done=computed(()=>tasks.value.filter(t=>t.completed).length)
const visible=computed(()=>tasks.value.filter(t=>!tag.value||tag.value===t.tag))
function add(){
  if (!draft.value.trim()) return
  tasks.value.unshift({title:draft.value.trim(),id:Date.now(),tag:tag.value,pinned:false,completed:false})
  draft.value=''
}
function toggle(t:typeof tasks.value[number]){
  t.completed=!t.completed
  emit('notify',t.completed?'已完成一项待办':'已移回待办',()=>t.completed=!t.completed)
}
</script>
<template>
  <section aria-label="待办清单">
    <div class="scene progress">
      <div><b>清单进度</b><strong>{{ done }} / {{ tasks.length }}</strong></div>
      <div class="ring" :style="{ '--task-ratio':done/tasks.length }"><Check/></div>
    </div>
    <form class="bar" @submit.prevent="add"><Plus/><input v-model="draft" placeholder="添加待办" aria-label="添加待办"><button title="添加" :disabled="!draft.trim()"><CornerDownLeft/></button></form>
    <button v-if="tag" class="accent" @click="tag=''"><ListFilter/>清除筛选 · #{{ tag }}</button>
    <template v-for="completed in [false,true]" :key="String(completed)">
      <h2>{{ completed?'已完成':'待处理' }} · {{ visible.filter(t=>t.completed===completed).length }}</h2>
      <TransitionGroup tag="div" name="sort" class="group">
        <div v-for="t in visible.filter(t=>t.completed===completed).sort((a,b)=>+b.pinned-+a.pinned)" :key="t.id" class="row">
          <button class="box" role="checkbox" :aria-label="t.title" :aria-checked="completed" @click="toggle(t)"><Check v-if="completed"/></button>
          <span class="grow" :class="{strike:completed}">{{ t.title }}</span>
          <button v-if="t.tag" class="tag" @click="tag=tag===t.tag?'':t.tag">#{{ t.tag }}</button>
          <button :title="t.pinned?'取消置顶':'置顶'" :aria-pressed="t.pinned" class="pin" @click="t.pinned=!t.pinned"><Pin/></button>
        </div>
      </TransitionGroup>
    </template>
  </section>
</template>
