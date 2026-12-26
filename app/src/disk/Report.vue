<script setup lang="ts">
import { ref, onMounted } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { ArrowLeft, ChevronDown, FolderOpen, MessagesSquare, ShieldCheck } from 'lucide-vue-next'
import { nameOf, size, stamp, type Report } from './types'

defineProps<{ report:Report, path:string }>()
const emit = defineEmits<{ back:[], notify:[message:string], locate:[path:string], copy:[text:string] }>()
const back = ref<HTMLButtonElement>()
onMounted(() => back.value?.focus())
async function open(thread:string) {
  try { await invoke('disk_thread',{thread}) }
  catch (e) { emit('notify',String(e)) }
}
</script>

<template>
  <div class="widget-toolbar report-top">
    <button ref="back" class="icon-btn" aria-label="返回磁盘占用" @click="emit('back')"><ArrowLeft :size="17"/></button>
    <h2>分析报告</h2>
    <button v-if="report.thread" class="link-btn" @click="open(report.thread)"><MessagesSquare :size="15"/>打开 Codex 会话</button>
  </div>
  <div class="widget-body report-page">
    <div class="paper">
      <b>{{ report.manual?'手动分析':'自动分析' }} · {{ stamp(report.at) }} · 整盘已用 {{ report.percent }}%</b>
      <div class="report-path">{{ path }}</div>
      <div>{{ report.base ? '对比 '+stamp(report.base)+' 的扫描结果' : '首次扫描或近 7 天无基线，仅列当前占用' }}</div>
    </div>
    <div class="report-text">
      <h3 class="section-title">Codex 建议</h3>
      <p v-if="report.error" class="form-error">{{ report.error }}</p>
      <p v-else>{{ report.text }}</p>
    </div>
    <h3 class="section-title">{{ report.base?'目录变化 · 增长优先':'大目录' }}</h3>
    <div class="entries">
      <details v-for="(row,i) in report.rows" :key="row.path" :open="i===0">
        <summary>
          <b>[{{ i+1 }}]</b><span>{{ nameOf(row.path) }}</span>
          <strong v-if="row.before!==null">{{ row.size>row.before?'+':'' }}{{ size(row.size-row.before) }}</strong>
          <strong v-else>{{ size(row.size) }}</strong>
          <ChevronDown :size="15"/>
        </summary>
        <div class="report-item">
          <div>{{ row.kind }} · {{ row.before===null?'无可比记录':size(row.before) }} → {{ size(row.size) }}</div>
          <code>{{ row.path }}</code>
          <div>
            <button class="link-btn" @click="emit('locate',row.path)"><FolderOpen :size="14"/>定位</button>
            <button class="link-btn" @click="emit('copy',row.path)">复制路径</button>
          </div>
        </div>
      </details>
      <p v-if="!report.rows.length">没有可比较的子目录。</p>
    </div>
    <button v-if="report.thread" class="link-btn" @click="emit('copy',report.thread)">复制会话 ID</button>
    <small><ShieldCheck :size="14"/>仅提供建议，增长量不代表可释放空间。</small>
  </div>
</template>

<style>
.disk .report-top { flex-direction:row; align-items:center; gap:6px; margin-bottom:5px }
.disk .report-top h2 { margin:0 auto 0 0; font-size:16px }
.disk .report-top .link-btn,.report-item .link-btn,.disk .report-page small { display:inline-flex; align-items:center; gap:5px }
.disk .report-page {
  user-select:text;
  .paper { font-size:12px }
  .report-path { font-size:15px; font-weight:600; margin:5px 0; overflow-wrap:anywhere }
  .report-text,.report-item { padding:10px 12px; background:var(--paper-card); border-radius:10px }
  p { white-space:pre-wrap; overflow-wrap:anywhere; margin:6px 0; font-size:13px; line-height:1.7 }
  summary { cursor:pointer; padding:11px; display:flex; align-items:center; gap:6px; font-size:13px }
  summary:hover { background:var(--surface-pill) }
  summary span { flex:1; overflow-wrap:anywhere }
  summary strong { white-space:nowrap }
  details+details { border-top:1px solid var(--border-subtle) }
  details[open] summary svg { transform:rotate(180deg) }
  .report-item { display:grid; gap:5px; padding-top:0; font-size:12px }
  .report-item .link-btn { margin-right:15px }
  small { color:var(--sub) }
}
</style>
