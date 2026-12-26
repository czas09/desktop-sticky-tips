<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { BellRing, Clock3, ShieldCheck, SquareTerminal, X } from 'lucide-vue-next'
import type { DriveId, Schedule } from './monitor'

const props = defineProps<{ drive: DriveId, rule: Schedule, simulated: boolean }>()
const emit = defineEmits<{ close: [], save: [rule: Schedule] }>()
const dialog = ref<HTMLDialogElement>()
const draft = ref({ ...props.rule })
const error = computed(() => {
  const { morning, afternoon, threshold } = draft.value
  if (!morning || morning >= '12:00') return '请选择上午的检查时间。'
  if (!afternoon || afternoon < '12:00') return '请选择下午的检查时间。'
  if (!Number.isInteger(threshold) || threshold < 1 || threshold > 100) return '报警阈值请填 1 到 100 的整数。'
  return ''
})
function submit() {
  if (draft.value.enabled && error.value) return
  const rule = draft.value.enabled ? { ...draft.value } : { ...props.rule, enabled: false }
  dialog.value?.close()
  emit('save', rule)
}
onMounted(() => dialog.value?.showModal())
</script>

<template>
  <dialog ref="dialog" class="panel-menu monitor-dialog" aria-labelledby="monitor-title" @close="emit('close')">
    <form novalidate @submit.prevent="submit">
      <header class="drawer-header">
        <h2 id="monitor-title">{{ drive }} 盘监控设置</h2>
        <button type="button" class="icon-btn" aria-label="关闭" @click="dialog?.close()"><X :size="16"/></button>
      </header>
      <div class="drawer-body">
        <label class="monitor-option">
          <BellRing :size="17"/>启用容量监控
          <span class="switch">
            <input v-model="draft.enabled" role="switch" type="checkbox">
            <span class="switch-track"></span><span class="switch-thumb"></span>
          </span>
        </label>
        <template v-if="draft.enabled">
          <div class="schedule-group">
            <h3 class="section-title"><Clock3 :size="15"/>每天检查两次</h3>
            <div class="check-times">
              <label class="field">上午<input v-model="draft.morning" type="time" max="11:59" required></label>
              <label class="field">下午<input v-model="draft.afternoon" type="time" min="12:00" required></label>
            </div>
            <label class="field limit-field">报警阈值
              <input v-model.number="draft.threshold" type="number" min="1" max="100" required>%
            </label>
          </div>
          <div class="schedule-group">
            <label class="monitor-option">
              <SquareTerminal :size="17"/>超限自动触发 Codex
              <span class="switch">
                <input v-model="draft.auto" role="switch" type="checkbox">
                <span class="switch-track"></span><span class="switch-thumb"></span>
              </span>
            </label>
            <p>{{ draft.auto ? '达到阈值时自动创建会话，对比近 7 天的目录快照，生成清理建议。' : '达到阈值时只报警，不创建会话。' }}</p>
          </div>
        </template>
        <p v-else>关闭后，{{ drive }} 盘停止定时检查和报警。仍可手动扫描。</p>
        <small><ShieldCheck :size="15"/>仅模拟检查和会话，不读取磁盘或消耗额度。{{ simulated ? '更改设置将重置本盘演示。' : '' }}</small>
      </div>
      <div v-if="draft.enabled && error" role="alert" class="form-error">{{ error }}</div>
      <div class="drawer-actions">
        <button type="button" class="secondary-btn" @click="dialog?.close()">取消</button>
        <button type="submit" class="btn-primary" :disabled="draft.enabled && !!error">保存设置</button>
      </div>
    </form>
  </dialog>
</template>

<style>
.disk .monitor-dialog {
  width:min(360px,92%); padding:0; max-height:94dvh; overflow:hidden;
  form { display:flex; flex-direction:column; max-height:min(93dvh,750px); padding:15px }
  .drawer-body { gap:10px }
  .monitor-option,.section-title,small { display:flex; align-items:center; gap:7px }
  .monitor-option { min-height:32px; cursor:pointer; font-weight:600 }
  .monitor-option svg { color:var(--accent-primary) }
  .switch { margin-left:auto }
  .switch input:checked ~ .switch-thumb { background:#332812 }
  .schedule-group { background:var(--paper-card); padding:10px 12px; border-radius:10px }
  .check-times { display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); gap:10px }
  .field { margin-top:9px; font-size:13px }
  input:not([type=checkbox]) { width:100%; font:500 14px "Segoe UI",sans-serif }
  .limit-field { grid-template-columns:1fr 78px auto; align-items:center; gap:6px; padding-top:10px; border-top:1px solid var(--border-subtle) }
  small { font-size:12px; align-items:start; line-height:1.6 }
  small svg { margin-top:2px }
  p { margin:4px 0 0 }
  .drawer-actions button { height:36px; min-width:76px }
  .form-error { font-size:13px }
}
</style>
