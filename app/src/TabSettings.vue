<script setup lang="ts">
import { computed, ref } from 'vue'
import { ChevronDown, ChevronUp, GripVertical } from 'lucide-vue-next'
import { allPanels, tabSettings, type TabSetting } from './model'
import { useSorting } from './sorting'

const tabs = defineModel<TabSetting[]>({ required: true })
const list = ref<HTMLElement | null>(null)
const count = computed(() => tabs.value.filter(tab => tab.visible).length)
const titles = Object.fromEntries(allPanels.map(panel => [panel.id, panel.title]))
function move(from: number, to: number) {
  const next = [...tabs.value]
  next.splice(to, 0, ...next.splice(from, 1))
  tabs.value = next
}
useSorting(list, move)
</script>

<template>
  <details>
    <summary>页签显示与排序 · 已显示 {{ count }} / {{ tabs.length }}</summary>
    <div class="setting-line">
      <small>拖动或点击箭头排序，至少保留一项</small>
      <button type="button" class="link-btn" @click="tabs = tabSettings()">恢复默认</button>
    </div>
    <div ref="list">
      <div v-for="(tab, index) in tabs" :key="tab.id" class="setting-line sortable-item">
        <GripVertical class="drag-handle" :size="15"/>
        <label><input v-model="tab.visible" type="checkbox" class="todo-checkbox" :disabled="tab.visible && count === 1">{{ titles[tab.id] }}</label>
        <button type="button" class="icon-btn" :aria-label="'上移' + titles[tab.id]" :disabled="!index" @click="move(index, index - 1)"><ChevronUp :size="16"/></button>
        <button type="button" class="icon-btn" :aria-label="'下移' + titles[tab.id]" :disabled="index === tabs.length - 1" @click="move(index, index + 1)"><ChevronDown :size="16"/></button>
      </div>
    </div>
  </details>
</template>

<style scoped>
summary { cursor: pointer; font-weight: 600; padding-block: 4px; }
.setting-line { min-height: 32px; }
label { flex: 1; display: flex; align-items: center; gap: 8px; cursor: pointer; }
small, .drag-handle { color: var(--text-muted); }
.sortable-item { border-top: 1px solid var(--border-subtle); }
</style>
