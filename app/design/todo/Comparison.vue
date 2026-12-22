<script setup lang="ts">
import { ref } from 'vue'
import { ArrowUpRight, RotateCcw } from 'lucide-vue-next'
import TaskRow from './TaskRow.vue'
import { sample, type Step, type Task } from './sample'
import { designs, type Variant } from './variants'

const examples = () => (Object.keys(designs) as Variant[]).map(key => ({ key, item: sample().tasks[0] }))
const cards = ref(examples())

// 试用区的完成项留在原位，方便反复比较。完整清单保留原来的归档行为。
function toggle(item: Task, step?: Step) {
  if (step) {
    step.completed = !step.completed
    item.completed = item.steps.every(child => child.completed)
  } else {
    item.completed = !item.completed
    item.steps.forEach(child => { child.completed = item.completed })
  }
}
function remove(item: Task, step: Step) {
  item.steps.splice(item.steps.indexOf(step), 1)
  item.completed = !!item.steps.length && item.steps.every(child => child.completed)
}
</script>

<template>
  <main class="comparison">
    <div class="board">
      <div class="intro">
        <div>
          <h1>子待办</h1>
          <p>直接勾选试用，点方案名称查看完整待办页。</p>
        </div>
        <button class="reset" @click="cards = examples()"><RotateCcw :size="14"/>重置示例</button>
      </div>
      <div class="variants">
        <section v-for="{ key, item } in cards" :key="item.id" :aria-label="key + ' ' + designs[key][0]">
          <a :href="'#' + key" target="_parent"><b>{{ key }}</b>{{ designs[key][0] }}<ArrowUpRight :size="16"/></a>
          <p>{{ designs[key][1] }}</p>
          <div class="sticky-widget">
            <div class="full-window tasks">
              <TaskRow :item="item" :variant="key" :groups="[]" :manual="false" :history="false" query="" demo
                @toggle="step => toggle(item, step)" @remove-step="step => remove(item, step)"/>
            </div>
          </div>
        </section>
      </div>
    </div>
  </main>
</template>

<style scoped>
:global(html.compare #app) { display:none }
.comparison {
  --page:#f3f4f6; --heading:#1d1e22; --hint:#61646c; --line:#d9dade; --dot:#d9dadd;
  height:100dvh; overflow:auto; padding:clamp(18px,4vh,44px) 16px 32px;
  font:14px/1.5 "Segoe UI","Microsoft YaHei UI",sans-serif; color:var(--heading);
  background:radial-gradient(var(--dot) .7px,transparent .9px) center / 18px 18px, var(--page);
}
[data-theme=dark] .comparison { --page:#17171a; --heading:#f5f5f6; --hint:#b4b4bb; --line:#38383d; --dot:#28282c }
.board { max-width:1120px; margin:0 auto }
.intro { display:flex; align-items:center; justify-content:space-between; gap:10px; padding-bottom:20px; border-bottom:1px solid var(--line) }
h1,p { margin:0 }
h1 { font-size:24px; letter-spacing:.03em }
p { color:var(--hint); font-size:13px; margin-top:5px }
.reset { display:flex; gap:6px; align-items:center; border-radius:8px; padding:7px 12px; font-size:13px; cursor:pointer;
  flex:none; background:var(--page); border:1px solid var(--line); color:inherit }
.reset:hover { border-color:var(--hint) }
.variants { display:flex; justify-content:center; flex-wrap:wrap; gap:34px 32px; margin-top:26px }
section { width:min(100%,352px) }
section a { display:inline-flex; gap:10px; align-items:center; text-decoration:none; color:inherit; font-weight:600; font-size:16px }
a b { display:grid; place-items:center; border-radius:7px; width:25px; height:25px; font:700 15px "Segoe UI",sans-serif;
  background:#ffda60; color:#302309 }
a svg { color:var(--hint) }
a:hover { text-decoration:underline; text-underline-offset:4px }
.comparison .sticky-widget { margin-top:14px; width:100%; height:auto; border-radius:12px; border:1px solid var(--line);
  background:var(--paper-card); box-shadow:0 5px 12px #0505150a; backdrop-filter:none }
@media(max-width:1151px) { .board { max-width:736px } }
@media(max-width:767px) { .board { max-width:352px } .intro { align-items:flex-start } }
</style>
