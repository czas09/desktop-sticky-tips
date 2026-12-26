<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { ArrowLeft, ChevronDown, Folder, MessageSquareText, ShieldCheck, TrendingUp, X } from 'lucide-vue-next'
import type { Schedule, Session, Snapshot } from './monitor'

defineProps<{ sample: Snapshot, rule: Schedule, session: Session }>()
defineEmits<{ back: [] }>()
const backButton = ref<HTMLButtonElement>()
const conversation = ref<HTMLDialogElement>()
onMounted(() => backButton.value?.focus())
</script>

<template>
  <div class="widget-toolbar report-heading">
    <button ref="backButton" class="icon-btn" title="返回磁盘占用 (Esc)" aria-label="返回磁盘占用" @click="$emit('back')">
      <ArrowLeft :size="18"/>
    </button>
    <h2>{{ sample.id }} 盘分析报告</h2>
    <button class="link-btn" aria-haspopup="dialog" @click="conversation?.showModal()">
      <MessageSquareText :size="15"/>查看会话
    </button>
  </div>
  <div class="widget-body disk-report">
    <div class="paper">
      <b><TrendingUp :size="16"/>近 7 天增长</b>
      <strong>+{{ sample.growth.toFixed(1) }} <span>GB</span></strong>
      <div class="report-stamp">今天 {{ session.time }} · 已用 {{ sample.percent }}% · {{ session.manual?'手动分析':'报警阈值 '+rule.threshold+'%' }}</div>
    </div>
    <div class="report-summary">
      <h3 class="section-title">Codex 分析 · 模拟</h3>
      <p>{{ sample.rows[0].name }} 占新增空间的 {{ Math.round(sample.rows[0].added / sample.growth * 100) }}%，建议先检查「{{ sample.rows[0].file }}」。其他两项需要核对用途再处理。</p>
    </div>
    <h3 class="section-title">目录增长排行 <span>按新增空间排序</span></h3>
    <div class="growth-list">
      <details v-for="(row, i) in sample.rows" :key="row.path" :open="i===0">
        <summary>
          <span class="growth-head">
            <Folder :size="15"/><b>{{ row.name }}</b>
            <span class="growth-action">{{ row.action }}</span>
            <strong>+{{ row.added.toFixed(1) }} GB</strong><ChevronDown :size="15"/>
          </span>
          <span class="growth-meta">
            <span class="bar"><i :style="{width: row.added / sample.rows[0].added * 100 + '%'}"></i></span>
            {{ row.before.toFixed(1) }} → {{ row.after.toFixed(1) }} GB
          </span>
        </summary>
        <div class="advice">
          <code>{{ row.path }}\{{ row.file }}</code>
          <p>{{ row.advice }}</p>
        </div>
      </details>
    </div>
    <p class="report-note"><ShieldCheck :size="15"/>增长量不等于可释放空间。未修改或删除文件。</p>
  </div>
  <dialog ref="conversation" class="panel-menu session-dialog" aria-labelledby="session-heading">
    <header class="drawer-header">
      <h2 id="session-heading">Codex 模拟会话</h2>
      <button class="icon-btn" aria-label="关闭" @click="conversation?.close()"><X :size="16"/></button>
    </header>
    <b>{{ session.title }}</b>
    <article><strong>小贴士 · {{ session.manual?'手动触发':'自动发送' }}</strong><p>{{ session.prompt }}</p></article>
    <article><strong>Codex</strong><p>{{ session.reply }}</p>
      <p v-for="row in sample.rows.slice(1)" :key="row.path">{{ row.name }} 新增 {{ row.added.toFixed(1) }} GB。{{ row.advice }}</p>
    </article>
    <small>仅展示示例对话，没有向 Codex 发送数据。</small>
  </dialog>
</template>

<style>
.disk {
  .report-heading { flex-direction:row; align-items:center; gap:6px; padding-bottom:9px }
  .report-heading h2 { font-size:16px; margin:0 auto 0 0 }
  .report-heading .link-btn { display:flex; align-items:center; gap:5px; min-height:30px }
  .disk-report { gap:10px }
  .disk-report .paper b,.disk-report .section-title,.report-note,.growth-head,.growth-meta { display:flex; align-items:center; gap:6px }
  .disk-report .paper strong { margin:3px 0 }
  .disk-report .paper strong span { font-size:16px }
  .report-stamp,.disk-report .section-title span,.report-note,.growth-meta,.session-dialog small { font-size:12px }
  .disk-report p,.session-dialog p { margin:4px 0 0; font-size:13px; line-height:1.65 }
  .report-summary { padding:2px 3px }
  .disk-report .section-title span { margin-left:auto; font-weight:400; color:var(--sub) }
  .growth-list,.session-dialog article { background:var(--paper-card); border-radius:10px }
  .growth-list details+details { border-top:1px solid var(--border-subtle) }
  .growth-list summary { cursor:pointer; list-style:none; padding:11px 12px; border-radius:9px; position:relative }
  .growth-list summary:hover { background:var(--surface-pill) }
  .growth-head strong { margin-left:auto; font-size:14px }
  .growth-head svg:last-child { color:var(--sub) }
  details[open] .growth-head svg:last-child { transform:rotate(180deg) }
  .growth-meta { margin-top:6px; color:var(--sub); gap:10px }
  .growth-meta .bar { flex:1 }
  .growth-action { color:var(--accent-primary); background:var(--soft); font-size:11px; border-radius:5px; padding:1px 5px }
  .advice { padding:0 12px 11px }
  .advice code { font-size:12px }
  .disk-report .report-note { color:var(--sub); font-size:12px; margin-top:0; align-items:baseline }
  .report-note svg { align-self:flex-start; margin-top:2px }
  .session-dialog article { padding:11px 12px; margin:10px 0 }
  .session-dialog strong { font-size:13px; color:var(--accent-primary) }
  .session-dialog small { color:var(--sub) }
}
</style>
