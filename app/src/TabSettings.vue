<script setup lang="ts">
import { computed, ref } from 'vue'
import { ChevronDown, ChevronUp, GripVertical, Eye, EyeOff, RotateCcw } from 'lucide-vue-next'
import { allPanels, tabSettings, tabShortcut, type TabSetting } from './model'
import { useSorting } from './sorting'

const tabs = defineModel<TabSetting[]>({ required: true })
const list = ref<HTMLElement | null>(null)
const visible = computed(() => tabs.value.filter(tab => tab.visible))
const titles = Object.fromEntries(allPanels.map(panel => [panel.id, panel.title]))
function move(from: number, to: number) {
  const next = [...tabs.value]
  next.splice(to, 0, ...next.splice(from, 1))
  tabs.value = next
}
useSorting(list, move)
</script>

<template>
  <h2>显示与排序 · {{ visible.length }} / {{ tabs.length }}
    <button @click="tabs=tabSettings()"><RotateCcw :size="14"/>恢复默认</button>
  </h2>
  <p>拖动左侧手柄或点击箭头排序，至少保留一项。</p>
  <p v-if="visible.length > 9">前九项可用 Alt + 数字键打开。其他页签可从标题菜单选择。</p>
  <div ref="list" class="group">
    <div v-for="(tab,i) in tabs" :key="tab.id" class="line sortable-item" :class="{ muted: !tab.visible }">
      <GripVertical class="drag-handle" :size="16"/>{{ titles[tab.id] }}
      <kbd v-if="tabShortcut(visible.indexOf(tab))">Alt + {{ visible.indexOf(tab)+1 }}</kbd>
      <button :disabled="!i" :aria-label="'上移'+titles[tab.id]" @click="move(i,i-1)"><ChevronUp :size="16"/></button>
      <button :disabled="i===tabs.length-1" :aria-label="'下移'+titles[tab.id]" @click="move(i,i+1)"><ChevronDown :size="16"/></button>
      <button :disabled="tab.visible && visible.length===1" :aria-pressed="tab.visible"
        :aria-label="'显示'+titles[tab.id]" @click="tab.visible=!tab.visible">
        <component :is="tab.visible?Eye:EyeOff" :size="16"/>
      </button>
    </div>
  </div>
</template>
