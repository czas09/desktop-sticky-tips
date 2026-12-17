<script setup lang="ts">
import { computed, ref } from 'vue'
import { History, Check, Settings2, X } from 'lucide-vue-next'
import { grayCircleFilter, type SymbolEntry, type SymbolGroup } from './symbols'

const props = defineProps<{ copied: Set<string>, copyEntry: (entry:SymbolEntry) => Promise<boolean> }>()
const groups = defineModel<SymbolGroup[]>('groups', { required: true })
const recent = ref<string[]>([])
const recentEntries = computed(() => {
  const entries = groups.value.flatMap(group => group.entries)
  return recent.value.flatMap(value => entries.find(entry => entry.value === value) ?? [])
})
async function copy(entry: SymbolEntry) {
  if (await props.copyEntry(entry)) {
    recent.value = [entry.value, ...recentEntries.value.map(item => item.value).filter(value => value !== entry.value)].slice(0, 6)
  }
}
const managing = ref(false)
const selectedId = ref('')
const current = computed(() => groups.value.find(group => group.id === selectedId.value) ?? groups.value[0])
const action = ref<'add' | 'create' | 'rename' | 'delete'>('add')
const draft = ref('')
const label = ref('')
const error = ref('')

function begin(next: typeof action.value) {
  action.value = next
  draft.value = next === 'rename' ? current.value?.title ?? '' : ''
  label.value = ''
  error.value = ''
}
function toggleManager() {
  managing.value = !managing.value
  begin(groups.value.length ? 'add' : 'create')
}
function updateGroup(group: SymbolGroup) {
  groups.value = groups.value.map(existing => existing.id === group.id ? group : existing)
}
function removeEntry(entry: SymbolEntry) {
  const group = current.value
  if (group) updateGroup({ ...group, entries: group.entries.filter(item => item.value !== entry.value) })
}
function submit() {
  const group = current.value
  const text = draft.value.trim()
  if (action.value === 'delete' && group) {
    groups.value = groups.value.filter(existing => existing.id !== group.id)
  } else if (action.value === 'add' && group) {
    if (!text) { error.value = '请输入要复制的字符'; return }
    if (group.entries.some(entry => entry.value === text)) { error.value = '这个分组已有该字符'; return }
    updateGroup({ ...group, entries: [...group.entries, { value: text, label: label.value.trim() || text }] })
  } else {
    if (!text) { error.value = '请输入分组名称'; return }
    if (groups.value.some(existing => existing.title === text && (action.value === 'create' || existing.id !== group?.id))) {
      error.value = '已有同名分组'; return
    }
    if (action.value === 'rename' && group) updateGroup({ ...group, title: text })
    else {
      const id = crypto.randomUUID()
      groups.value = [...groups.value, { id, title: text, entries: [] }]
      selectedId.value = id
    }
  }
  begin(groups.value.length ? 'add' : 'create')
}
</script>

<template>
  <section class="pane" aria-label="字符复制">
    <div class="widget-toolbar symbol-toolbar">
      <h2 v-if="!managing"><History :size="15"/> 最近使用</h2>
      <button type="button" class="secondary-btn manage-btn" :aria-pressed="managing" @click="toggleManager">
        <component :is="managing ? Check : Settings2" :size="14" />{{ managing ? '完成管理' : '管理字符' }}
      </button>
    </div>
    <div v-if="!managing" class="symbol-recent">
      <div v-if="recentEntries.length" class="symbol-grid">
        <button v-for="entry in recentEntries" :key="entry.value" class="symbol-key" type="button"
          :title="entry.label" :aria-label="`再次复制 ${entry.label}`" @click="copy(entry)">
          <span :style="{color:entry.starColor,filter:entry.circleColor ? grayCircleFilter : undefined}">{{entry.starColor?'★':entry.value}}</span>
          <Check v-if="copied.has(entry.value)" class="key-mark" :size="12" aria-label="已复制" />
        </button>
      </div>
      <p v-else>单击字符即可复制，最近使用的字符会显示在这里。</p>
    </div>
    <div v-if="managing" class="widget-body symbol-body">
      <div class="group-actions">
        <select v-if="current" class="secondary-btn" aria-label="当前分组" :value="current.id"
          @change="selectedId = ($event.target as HTMLSelectElement).value; begin('add')">
          <option v-for="group in groups" :key="group.id" :value="group.id">{{ group.title }}</option>
        </select>
        <button type="button" class="secondary-btn" @click="begin('create')">新建分组</button>
        <template v-if="current">
          <button type="button" class="secondary-btn" @click="begin('rename')">重命名</button>
          <button type="button" class="secondary-btn" @click="begin('delete')">删除分组</button>
        </template>
      </div>
      <form class="symbol-form" @submit.prevent="submit">
        <template v-if="action === 'delete'">
          <p>删除「{{ current?.title }}」及其中的 {{ current?.entries.length }} 个字符？</p>
        </template>
        <template v-else>
          <label class="input-box"><input v-model="draft" :aria-label="action === 'add' ? '字符内容' : '分组名称'"
            :placeholder="action === 'add' ? '输入或粘贴字符，如 👩‍💻' : '分组名称'"></label>
          <label v-if="action === 'add'" class="input-box"><input v-model="label" aria-label="字符名称" placeholder="字符名称（可选）"></label>
        </template>
        <p v-if="error" class="form-error" role="alert">{{ error }}</p>
        <div class="group-actions">
          <button class="btn-primary" type="submit">{{ { add: '添加字符', create: '创建分组', rename: '保存名称', delete: '确认删除' }[action] }}</button>
          <button v-if="current && action !== 'add'" class="secondary-btn" type="button" @click="begin('add')">取消</button>
        </div>
      </form>
      <div v-if="current && action === 'add'" class="symbol-grid">
        <button v-for="entry in current.entries" :key="entry.value" class="symbol-key" type="button"
          :aria-label="`删除 ${entry.label}`" :title="`删除 ${entry.label}`" @click="removeEntry(entry)">
          <span :style="{ color: entry.starColor, filter: entry.circleColor ? grayCircleFilter : undefined }">{{ entry.starColor ? '★' : entry.value }}</span><X class="key-mark" :size="12" />
        </button>
      </div>
    </div>
    <div v-else class="widget-body symbol-body">
      <p v-if="!groups.length">在「管理字符」中新建第一个分组。</p>
      <div v-for="group in groups" :key="group.id" :class="{punctuation: group.id === 'punctuation'}">
        <h2>{{ group.title }}</h2>
        <p v-if="!group.entries.length">暂无字符</p>
        <div class="symbol-grid">
          <button v-for="entry in group.entries" :key="entry.value" type="button" class="symbol-key"
            :aria-label="`复制 ${entry.label}`" :title="entry.starColor || entry.circleColor ? `${entry.label}（纯文本：${entry.value}）` : entry.label" @click="copy(entry)">
            <span :style="{ color: entry.starColor, filter: entry.circleColor ? grayCircleFilter : undefined }">{{ entry.starColor ? '★' : entry.value }}</span>
            <Check v-if="copied.has(entry.value)" class="key-mark" :size="12" aria-label="已复制" />
          </button>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.symbol-toolbar { flex-direction:row; align-items:center; justify-content:space-between }
.symbol-toolbar h2 { display:flex; align-items:center; gap:6px; margin:0; color:var(--accent-primary) }
.symbol-recent { margin:0 14px 12px }
.symbol-recent button { background:var(--accent-soft); border-color:var(--border-strong) }
.manage-btn { margin-left:auto }
.punctuation .symbol-key, .symbol-recent .symbol-key { font-size:17px; padding:0 1px; letter-spacing:1px }
.punctuation button[title*="引号"]:not([title*="直角"]) span,
.symbol-recent button[title*="引号"]:not([title*="直角"]) span { font:19px Consolas,monospace; letter-spacing:4px; text-indent:4px }
.manage-btn, .group-actions { display: flex; align-items: center; gap: 6px; }
.group-actions { flex-wrap: wrap; }
.group-actions select { max-width: 100%; }
.symbol-form { display: grid; gap: 8px; }
.symbol-body { gap: 14px; }
h2, p { margin: 0; color: var(--text-secondary); overflow-wrap: anywhere; }
h2 { margin-bottom: 6px; font-size: 13px; color:var(--accent-primary); font-weight: 600; }
.symbol-grid { display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 6px; }
.symbol-key {
  position: relative; height: 44px; border: 1px solid var(--border-subtle); border-radius: 8px;
  background: var(--surface-card); color: var(--text-primary); font-size: 21px; cursor: pointer;
}
.symbol-key span { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.symbol-key:hover { background: var(--surface-card-hover); border-color: var(--border-strong); }
.key-mark { position: absolute; top: 3px; right: 3px; color: var(--accent-primary); }
</style>
