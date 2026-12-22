<script setup lang="ts">
import { BookOpenText } from 'lucide-vue-next'
import PreviewWindow from '../PreviewWindow.vue'
import ReadingPanel from '../../src/ReadingPanel.vue'
import { previewStore } from './drafts'
</script>

<template>
  <PreviewWindow :tab="{ id:'reading', title:'阅读草稿', icon:BookOpenText }" help-label="试用说明" simulate-hotkey>
    <template #default="{ visible, copy, notify, collapse }">
      <ReadingPanel :store="() => previewStore" active v-show="visible" :visible="visible" @copy="copy" @notify="notify" @collapse="collapse"/>
    </template>
    <template #help>
      <p>打开第一张卡片试试切换两个会话。点「新建」，选择来源，输入任意示例会话 ID，就能开始写。</p>
      <p>编辑时按 Esc 或点右上角的减号收起，再点小窗唤回。页面收到 Alt + Space 时也能切换，系统可能会优先响应这个快捷键。</p>
      <p>示例会话均为虚构。草稿只保存在当前浏览器本地，重新打开同一路径可继续写。请用测试文本，不要粘贴敏感内容。</p>
    </template>
  </PreviewWindow>
</template>
