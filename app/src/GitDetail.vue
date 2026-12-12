<script setup lang="ts">
import { computed, nextTick, ref, shallowRef, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { ChevronRight, Copy, GitBranch, GitCommitHorizontal, WrapText } from 'lucide-vue-next'
import type { Commit, Snapshot } from './gitGraph'

const props = defineProps<{ repo: Snapshot, commit: Commit, summary: Record<string,string> }>()
defineEmits<{ copy: [text: string] }>()
const local = props.commit.id === 'working'
const message = computed(() => props.summary.commit?.split('\0', 1)[0].trim())
const labels: Record<string,string> = { A:'新增', D:'删除', M:'修改', T:'类型变化', U:'冲突', '?':'未跟踪' }
const groupNames: Record<string,string> = { staged:'已暂存', unstaged:'工作区', commit:'变更文件', other:'未跟踪' }
function item(path: string, status: string, group: string) {
  const split = path.lastIndexOf('/', path.length - 2) + 1
  return { path, status, group, name:path.slice(split), dir:path.slice(0,split), plus:0, minus:0, binary:false }
}
type FileChange = ReturnType<typeof item>
// --raw --numstat -z supplies status records followed by counts keyed by literal path.
function filesFor(group: string) {
  if (group === 'other') return props.repo.changes.filter(c => c.startsWith('? ')).map(c => item(c.slice(2),'?',group))
  const fields = (props.summary[group] ?? '').split('\0')
  const files = new Map<string,FileChange>()
  for (let i = group === 'commit' ? 1 : 0; i < fields.length; i++) {
    const field = fields[i].trimStart()
    if (field.startsWith(':')) {
      const path = fields[++i]
      if (path) files.set(path,item(path,field.slice(-1),group))
    } else {
      const [add, del, ...parts] = field.split('\t')
      const file = files.get(parts.join('\t'))
      if (file) Object.assign(file,{ plus:Number(add)||0, minus:Number(del)||0, binary:add === '-' })
    }
  }
  return [...files.values()]
}
const groups = computed(() => (local ? ['staged','unstaged','other'] : ['commit'])
  .map(key => ({key,files:filesFor(key)})).filter(g => g.files.length))
const all = computed(() => groups.value.flatMap(g => g.files))
const total = computed(() => new Set(all.value.map(f => f.path)).size)
const plus = computed(() => all.value.reduce((n,f) => n + f.plus,0))
const minus = computed(() => all.value.reduce((n,f) => n + f.minus,0))
const expanded = shallowRef<FileChange>()
const active = computed(() => all.value.find(f => f.group === expanded.value?.group &&
  f.path === expanded.value?.path && !f.binary && f.status !== '?'))
const patch = ref('')
const pending = ref(false)
const wrap = ref(true)
let request = 0
function toggle(file: FileChange, event: MouseEvent) {
  const button = event.currentTarget as HTMLButtonElement
  expanded.value = active.value === file ? undefined : file
  // Keep the clicked file visible when a long patch collapses above it.
  void nextTick(() => button.scrollIntoView({ block: 'nearest' }))
}
watch(active, async (file, previous) => {
  const id = ++request
  if (!file) {
    expanded.value = undefined
    pending.value = false
    return
  }
  if (file.path !== previous?.path || file.group !== previous.group) patch.value = ''
  pending.value = true
  try {
    const text = await invoke<string>('git_read', { path:props.repo.root,count:1,revision:props.commit.id,file:file.path,staged:file.group === 'staged' })
    if (id === request) patch.value = text
  } catch (e) {
    if (id === request) patch.value = String(e)
  } finally {
    if (id === request) pending.value = false
  }
})
const lines = computed(() => {
  let old = 0, next = 0, inHunk = false
  const rows = []
  for (const text of patch.value.split('\n')) {
    const h = text.match(/^@@ -(\d+)(?:,\d+)? \+(\d+)/)
    if (h) {
      old = +h[1]; next = +h[2]; inHunk = true
      rows.push({type:'hunk',num:'',text:'第 '+next+' 行  '+text.split('@@').slice(2).join('@@')})
    } else if (inHunk && text && !['+', '-', ' '].includes(text[0])) {
      rows.push({type:'hunk',num:'',text})
    } else if (inHunk && text) {
      const sign = text[0]
      const num = sign === '-' ? old : next
      if (sign !== '+') old++
      if (sign !== '-') next++
      rows.push({type:sign === '+' ? 'plus' : sign === '-' ? 'minus' : '',num,text})
    }
  }
  return rows
})
</script>

<template>
  <div class="detail">
    <header>
      <div class="meta">
        <GitBranch v-if="local" :size="14"/><GitCommitHorizontal v-else :size="16"/>
        <strong>{{ local ? repo.branch : commit.author }}</strong>
        <span v-if="!local">{{ commit.date }}</span>
        <button v-if="!local" title="复制完整 SHA" @click="$emit('copy',commit.id)">{{ commit.id.slice(0,7) }} <Copy :size="12"/></button>
        <span v-else>{{ repo.root.split('/').pop() }}</span>
      </div>
      <div v-if="!local" class="message">{{ message || commit.title }}</div>
      <small v-if="commit.refs">{{ commit.refs.replace(/refs\/(heads|remotes|tags)\//g,'') }}</small>
      <small v-if="commit.parents.length > 1">与第一父提交比较</small>
      <div class="stats">
        <b>{{ total }} 项变更</b>
        <span class="plus">+{{ plus }}</span><span class="minus">−{{ minus }}</span>
        <i v-if="plus+minus" :style="{ '--ratio': 100*plus/(plus+minus)+'%' }"></i>
      </div>
      <small v-if="Object.values(summary).some(v => v.endsWith('仅显示前 512 KiB'))">摘要已截断，仅统计已读取部分</small>
    </header>
    <p v-if="!total">没有文件变更</p>
    <section v-for="group in groups" :key="group.key">
      <h4>{{ groupNames[group.key] }} <span>{{ group.files.length }}</span></h4>
      <div class="files">
        <article v-for="f in group.files" :key="f.path">
          <button class="file" :title="f.path" :disabled="f.status === '?' || f.binary" :aria-expanded="active === f" @click="toggle(f, $event)">
            <b :class="['badge',f.status === '?' ? 'unknown' : f.status]" :title="labels[f.status]">{{ f.status }}</b>
            <span class="path">{{ f.name.replaceAll("_", "_\u200b") }}<small v-if="f.dir">{{ f.dir }}</small></span>
            <small v-if="f.status === '?'">仅名称</small>
            <small v-else-if="f.binary">二进制</small>
            <template v-else>
              <span v-if="f.plus" class="plus">+{{ f.plus }}</span><span v-if="f.minus" class="minus">−{{ f.minus }}</span>
              <ChevronRight :size="14" :class="{ open:active === f }"/>
            </template>
          </button>
          <template v-if="active === f">
            <div v-if="lines.length" class="tools">
              <button :aria-pressed="wrap" @click="wrap = !wrap"><WrapText :size="13"/> 自动换行</button>
            </div>
            <div v-if="lines.length" class="diff" :class="{wrap}">
              <div class="code">
                <div v-for="(line,i) in lines" :key="i" :class="line.type"><em>{{ line.num }}</em><code>{{ line.text }}</code></div>
              </div>
            </div>
            <p v-else>{{ pending ? '正在读取…' : patch || '没有可显示的文本差异' }}</p>
          </template>
        </article>
      </div>
    </section>
  </div>
</template>

<style scoped>
.detail { --green:#14734b;--red:#b32f3d;--blue:#316799;overflow:auto;padding:1px 4px 14px 0;flex:1;min-height:0 }
[data-theme=dark] .detail { --green:#7adca9;--red:#ff959d;--blue:#92caff;--text-muted:#aeafb9;color:#ececf0 }
.detail::-webkit-scrollbar { width:4px }
.detail::-webkit-scrollbar-button { display:none }
.detail::-webkit-scrollbar-thumb { background:color-mix(in srgb,var(--text-muted) 32%,transparent);border-radius:4px }
.detail::-webkit-scrollbar-thumb:hover { background:color-mix(in srgb,var(--text-muted) 68%,transparent) }
header,.files { background:var(--surface-card);border:1px solid var(--border-subtle);border-radius:13px;overflow:clip }
header { padding:12px;display:grid;gap:9px }
.meta,.stats,button,h4 { display:flex;align-items:center;gap:7px }
.meta,small,h4,p,.tools { color:var(--text-muted);font-size:11px }
.meta strong { color:var(--accent-primary);font-size:13px;flex:1 }
.message { white-space:pre-wrap;line-height:1.55;user-select:text }
.stats { font-size:12px;font-variant-numeric:tabular-nums }
.stats i { flex:1;height:5px;border-radius:5px;background:linear-gradient(to right,var(--green) var(--ratio),var(--red) var(--ratio));margin-left:5px }
button { color:inherit;background:transparent;border:none;font:inherit;cursor:pointer;padding:0 }
.meta button,.tools button,h4 span { background:var(--surface-pill);padding:3px 7px;border-radius:7px }
h4 { margin:13px 3px 6px;font-size:12px }
h4 span { font-size:11px;padding:1px 6px }
article+article { border-top:1px solid var(--border-subtle) }
.file { width:100%;text-align:left;padding:10px;min-height:44px }
.file:disabled { cursor:default }
button:enabled:hover,button[aria-pressed=true] { background:var(--surface-pill-hover) }
.file[aria-expanded=true] {
  position:sticky;top:0;z-index:1;
  background:linear-gradient(var(--surface-pill-hover),var(--surface-pill-hover)),var(--panel-solid);
  box-shadow:0 1px var(--border-subtle)
}
.badge { color:var(--blue);background:color-mix(in srgb,currentColor 13%,transparent);font:600 11px/21px Consolas,monospace;width:21px;text-align:center;border-radius:6px }
.path { flex:1;min-width:0;font-weight:500;overflow-wrap:anywhere;text-wrap:balance }
.path small { display:block;margin-top:2px;font-weight:400;opacity:.8 }
.unknown { color:var(--text-muted) }
.plus,.A { color:var(--green) }
.minus,.D { color:var(--red) }
.file .plus,.file .minus { font:600 12px Consolas,monospace }
.open { transform:rotate(90deg) }
.tools { display:flex;justify-content:flex-end;padding:4px 8px }
.diff { user-select:text;font:12px/1.65 Consolas,monospace;background:var(--panel-solid);tab-size:2 }
.diff:not(.wrap) { overflow-x:auto;overflow-y:hidden }
.code { width:max-content;min-width:100% }
.code>div { display:flex }
.code .plus,.code .minus { background:color-mix(in srgb,currentColor 10%,transparent) }
.hunk { color:var(--blue);background:var(--surface-pill);font-size:11px }
em { width:42px;flex:none;position:sticky;left:0;background:var(--panel-solid);text-align:right;user-select:none;padding-right:7px;font-style:normal;color:var(--text-muted) }
code { white-space:pre;font:inherit;padding:0 6px }
.wrap .code { width:100% }
.wrap code,p { white-space:pre-wrap;overflow-wrap:anywhere;min-width:0 }
p { padding:8px }
</style>
