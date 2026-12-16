<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue'
import { Check, ExternalLink, FolderOpen, GripVertical, Pencil, Pin, Plus, Search, Trash2 } from 'lucide-vue-next'
import { copyPanelNames, defaultGroups, moveItem, unique, type BookmarkItem, type CopyPanelKind, type SnippetItem } from './model'
import { scrollFilters, useSorting } from './sorting'

type Item = SnippetItem | BookmarkItem
const props = defineProps<{ kind: CopyPanelKind, items: Item[], copied: Set<string> }>()
const emit = defineEmits<{ create: [], locate: [path: string], edit: [item: Item], remove: [item: Item], open: [item: BookmarkItem], copy: [item: Item, shift: boolean] }>()
const isBookmark = computed(() => props.kind === 'bookmark')
const isPath = computed(() => props.kind === 'path')
const isCommand = computed(() => props.kind === 'command')
const itemName = computed(() => copyPanelNames[props.kind])
const input = ref<HTMLInputElement | null>(null)
const list = ref<HTMLElement | null>(null)
const search = ref('')
const group = ref('')
const sort = ref('manual')
const failedIcons = ref(new Set<string>())
const groups = computed(() => unique([...(props.kind === 'prompt' ? defaultGroups : []), ...props.items.map(item => item.category).filter(Boolean)]))
const visible = computed(() => {
  const query = search.value.trim().toLowerCase()
  return props.items.filter(item => (!group.value || item.category === group.value)
    && [item.title, item.category, ...('url' in item ? [item.url, item.notes ?? ''] : [item.content])].some(field => field.toLowerCase().includes(query)))
    .sort((a, b) => Number(b.pinned) - Number(a.pinned)
      || (sort.value === 'usage' && 'useCount' in a && 'useCount' in b ? b.useCount - a.useCount : 0)
      || (sort.value === 'updated' ? b.updatedAt - a.updatedAt : 0) || a.order - b.order)
})
useSorting(list, (from, to) => { if (sort.value === 'manual') moveItem(props.items, visible.value, from, to) })
const tip = ref<{ content: string, x: number, y: number, above: boolean } | null>(null)
let tooltipTimer: number | undefined
let dismissTimer: number | undefined
function stopTip() {
  window.clearTimeout(tooltipTimer)
  window.clearTimeout(dismissTimer)
  tip.value = null
}
function keepTip() { window.clearTimeout(dismissTimer) }
function leaveTip() {
  window.clearTimeout(tooltipTimer)
  window.clearTimeout(dismissTimer)
  dismissTimer = window.setTimeout(stopTip, 160)
}
function startTip(event: Event, item: Item) {
  if ('url' in item || !item.content) return
  const element = event.currentTarget as HTMLElement
  stopTip()
  tooltipTimer = window.setTimeout(() => {
    const rect = element.getBoundingClientRect()
    const above = innerHeight - rect.bottom < 155
    tip.value = { content: item.content, x: Math.min(rect.left, innerWidth - 322), y: above ? rect.top - 5 : rect.bottom + 5, above }
  }, 600)
}
function copy(event: MouseEvent | KeyboardEvent, item: Item) { stopTip(); emit('copy', item, event.shiftKey) }
function focusSearch() { input.value?.focus() }
onBeforeUnmount(stopTip)
defineExpose({ focusSearch })
</script>

<template>
  <section class="pane" :aria-label="isPath ? '本地路径' : isBookmark ? '网址收藏夹' : isCommand ? '常用指令' : '提示词片段'">
    <div class="widget-toolbar">
      <div class="input-row">
        <label class="input-box"><Search :size="14"/><input ref="input" v-model="search" :aria-label="`搜索${itemName}`" :placeholder="isPath ? '搜索名称或路径…' : isBookmark ? '搜索收藏网址…' : isCommand ? '搜索名称或指令内容…' : '搜索标题或正文…'"></label>
        <button class="btn-primary new-btn" @click="emit('create')"><Plus :size="14"/>新建</button>
      </div>
      <div class="filter-row">
        <div class="filter-pills" @wheel="scrollFilters">
          <button class="filter-pill" :class="{ 'is-active': !group }" @click="group = ''">全部</button>
          <button v-for="category in groups" :key="category" class="filter-pill" :class="{ 'is-active': group === category }" @click="group = category">{{ category }}</button>
        </div>
        <select v-model="sort" class="sort-trigger" aria-label="列表排序"><option value="manual">手动排序</option><option v-if="!isBookmark" value="usage">使用频次</option><option v-else value="updated">最近更新</option></select>
      </div>
    </div>
    <div class="widget-body" @scroll="stopTip">
      <div ref="list" class="card-list">
        <article v-for="item in visible" :key="item.id" class="copy-card sortable-item" :class="{ 'is-copied': copied.has(item.id) }" :data-pin="String(item.pinned)">
          <div class="copy-card-main" role="button" tabindex="0" :aria-label="`复制 ${item.title}`" @click="copy($event, item)" @keydown.enter.prevent="copy($event, item)" @keydown.space.prevent="copy($event, item)" @mouseenter="startTip($event, item)" @mouseleave="leaveTip" @focus="startTip($event, item)" @blur="leaveTip" @keydown.esc="stopTip">
            <div :class="{ 'bookmark-row': 'url' in item }">
              <span v-if="'url' in item" class="site-badge" :style="{ background: item.iconColor || '#0f6cbd' }">
                <img v-if="item.faviconUrl?.startsWith('data:image/') && !failedIcons.has(item.faviconUrl)" :src="item.faviconUrl" alt="" @error="failedIcons.add(item.faviconUrl!)">
                <template v-else>{{ item.iconText || item.title.slice(0, 2).toUpperCase() }}</template>
              </span>
              <div class="bookmark-body">
                <div class="copy-card-head">
                  <div class="copy-card-title-wrap"><Pin v-if="item.pinned" :size="12" class="pin-mark" aria-label="置顶"/><span class="copy-card-title">{{ item.title }}</span></div>
                  <span class="copied-badge" role="status"><Check :size="12"/>{{ isPath ? '已复制路径' : isBookmark ? '已复制网址' : isCommand ? '已复制指令' : '已复制' }}</span>
                </div>
                <p v-if="'url' in item" class="bookmark-url" :title="item.url">{{ item.url }}</p>
                <p v-else class="prompt-preview" :class="{ 'command-text': isCommand }">{{ item.content }}</p>
                <div class="copy-meta"><span v-if="item.category" class="tag-chip">{{ item.category }}</span><span v-if="'useCount' in item && item.useCount" class="usage">已用 {{ item.useCount }} 次</span></div>
              </div>
            </div>
          </div>
          <div class="copy-card-actions" :class="{ 'is-grid-2x2': isBookmark || isPath }">
            <span class="action-icon-btn" :class="{ 'drag-handle': sort === 'manual' }" :title="sort === 'manual' ? '拖动排序' : '切换到手动排序后可拖动'"><GripVertical :size="15"/></span>
            <button v-if="isPath && 'content' in item" class="action-icon-btn" title="在资源管理器中定位" aria-label="在资源管理器中定位" @click.stop="emit('locate', item.content)"><FolderOpen :size="15"/></button>
            <button v-if="'url' in item" class="action-icon-btn" title="在浏览器打开" aria-label="在浏览器打开" @click.stop="emit('open', item)"><ExternalLink :size="14"/></button>
            <button class="action-icon-btn" title="编辑" :aria-label="`编辑 ${item.title}`" @click.stop="emit('edit', item)"><Pencil :size="13"/></button>
            <button class="action-icon-btn is-danger" title="删除" :aria-label="`删除 ${item.title}`" @click.stop="emit('remove', item)"><Trash2 :size="14"/></button>
          </div>
        </article>
      </div>
      <p v-if="!visible.length" class="empty-state">{{ search || group ? '没有符合条件的条目' : `暂无${itemName}，点击「新建」添加` }}</p>
    </div>
    <Teleport to="body"><div v-if="tip" class="prompt-tooltip" :class="{ 'command-text': isCommand, above: tip.above }" role="tooltip" @mouseenter="keepTip" @mouseleave="leaveTip" :style="{ left: `${tip.x}px`, top: `${tip.y}px` }">{{ tip.content }}</div></Teleport>
  </section>
</template>
