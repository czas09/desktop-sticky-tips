<script setup lang="ts">
import { ref, computed } from 'vue'
import { Bell, Plus, X, CalendarDays, Trash2 } from 'lucide-vue-next'
import { nextOccurrenceDetail, todayDate, weekdayFull, repeatLabel, type ReminderItem } from '../../src/model'

const emit=defineEmits<{notify:[text:string,undo:()=>void]}>()
// 固定演示时钟，确保截图可重复生成。
const now=new Date(2026,11,17,10,15)
function create(label='',time='15:00',options:Partial<ReminderItem>={}):ReminderItem {
  return {label,time,id:crypto.randomUUID(),repeat:'daily',days:[1,2,3,4,5],monthDays:[],monthEnd:false,
    date:todayDate(now),enabled:true,lastFiredAt:0,updatedAt:0,order:0,...options}
}
const reminders=ref([
  create('晨间站会','09:30'),create('设计评审','14:00',{repeat:'once'}),
  create('起身活动','16:30',{days:[1,2,3,4,5,6,7]}),
  create('整理项目周报','18:00',{days:[4],enabled:false}),
  create('月度归档','19:30',{repeat:'monthly',monthEnd:true})
])
function next(r:ReminderItem){
  if(r.repeat==='once'){
    const at=new Date(r.date+'T'+r.time).getTime()
    return at>now.getTime()?{at,text:r.date+' '+r.time}:null
  }
  return nextOccurrenceDetail(r,now)
}
function schedule(r:ReminderItem){
  return r.repeat==='daily'&&r.days.length===1?weekdayFull[r.days[0]-1]+'重复':repeatLabel(r)
}
const upcoming=computed(()=>reminders.value.filter(r=>r.enabled&&next(r))
  .sort((a,b)=>next(a)!.at-next(b)!.at)[0])
const dialog=ref<HTMLDialogElement>()
const draft=ref(create())
const editing=computed(()=>reminders.value.findIndex(r=>r.id===draft.value.id))
const preview=computed(()=>{
  const r=draft.value
  if(!r.time||r.repeat==='daily'&&!r.days.length) return null
  return next(r)
})
function edit(r=create()){
  draft.value={...r,days:[...r.days],monthDays:[...r.monthDays]}
  dialog.value?.showModal()
}
function save(){
  if(!preview.value||!draft.value.label.trim())return
  if(editing.value<0) reminders.value.push(draft.value)
  else reminders.value[editing.value]=draft.value
  dialog.value?.close()
}
function remove(){
  const i=editing.value
  const [old]=reminders.value.splice(i,1)
  dialog.value?.close()
  emit('notify','已删除提醒',()=>reminders.value.splice(i,0,old))
}
</script>
<template>
  <section aria-label="提醒">
    <div class="scene next">
      <b><Bell/>{{ upcoming?'下次提醒 · '+next(upcoming)?.text.split(' ')[0].replace(todayDate(now),'今天'):'没有待触发的提醒' }}</b>
      <div v-if="upcoming"><strong>{{ upcoming.time }}</strong><span class="grow">{{ upcoming.label }}</span></div>
    </div>
    <h2><CalendarDays/>提醒列表 · {{ reminders.length }}<button class="primary" @click="edit()"><Plus/>新建提醒</button></h2>
    <div class="group">
      <div class="row alarm" v-for="r in reminders" :key="r.id" :class="{nextup:r===upcoming}">
        <button class="grow" :title="'编辑'+r.label" @click="edit(r)">
          <b>{{ r.time }}</b><span class="grow">{{ r.label }}<small>{{ schedule(r) }}</small></span>
        </button>
        <button role="switch" :aria-label="r.label" :aria-checked="r.enabled" @click="r.enabled=!r.enabled"></button>
      </div>
    </div>
    <p>演示时间为 2026 年 12 月 17 日 10:15，点击提醒可修改周期。</p>
    <dialog ref="dialog">
      <form @submit.prevent="save">
        <h2>{{ editing<0?'新建提醒':'编辑提醒' }}<button type="button" title="关闭" @click="dialog?.close()"><X/></button></h2>
        <label>名称<input placeholder="例如 每周例会" v-model="draft.label" required maxlength="60"></label>
        <label>时间<input type="time" v-model="draft.time" required></label>
        <div class="filters">
          <button v-for="(name,key) in {daily:'按周',monthly:'每月',once:'仅一次'}" :key="key" type="button" :aria-pressed="draft.repeat===key" @click="draft.repeat=key">{{ name }}</button>
        </div>
        <div v-if="draft.repeat==='daily'">
          <div class="choices">
            <button type="button" @click="draft.days=[1,2,3,4,5]">工作日</button>
            <button type="button" @click="draft.days=[1,2,3,4,5,6,7]">每天</button>
            <button type="button" @click="draft.days=[6,7]">周末</button>
          </div>
          <div class="month week">
            <label v-for="(name,i) in weekdayFull" :key="i"><input type="checkbox" v-model="draft.days" :value="i+1">{{ name }}</label>
          </div>
        </div>
        <template v-else-if="draft.repeat==='monthly'">
          <div class="month">
            <label v-for="d in 31" :key="d"><input type="checkbox" v-model="draft.monthDays" :value="d">{{ d }}</label>
            <label><input type="checkbox" v-model="draft.monthEnd">月末</label>
          </div>
          <p>短月跳过不存在的日期。月末与所选日期重合时只提醒一次。</p>
        </template>
        <label v-else>日期<input type="date" :min="todayDate(now)" v-model="draft.date" required></label>
        <div class="row"><b class="grow">{{ preview?'下次 · '+preview.text:'请选择有效的未来时间和日期' }}</b>
          <button v-if="editing>=0" type="button" title="删除提醒" @click="remove"><Trash2/></button>
          <button class="primary" :disabled="!preview||!draft.label.trim()">保存</button>
        </div>
      </form>
    </dialog>
  </section>
</template>
