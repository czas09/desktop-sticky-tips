<script setup lang="ts">
import { BookOpenText } from 'lucide-vue-next'
import PreviewWindow from '../PreviewWindow.vue'
import TopicPanel from './TopicPanel.vue'
</script>

<template>
  <PreviewWindow :tab="{ id:'reading', title:'阅读草稿', icon:BookOpenText }" help-label="试用说明" simulate-hotkey>
    <template #default="{ visible, copy, notify, collapse }">
      <TopicPanel v-show="visible" :visible="visible" @copy="copy" @notify="notify" @collapse="collapse"/>
    </template>
    <template #help>
      <p>点「全部主题」新建主题。一个主题可以暂时没有会话，也可以有多个 Codex 或 Antigravity 会话。</p>
      <p>主题页点「新建草稿」直接写，点会话右侧的加号在该会话下写。编辑时可随时更换或解除关联，正文保留。</p>
      <p>编辑时按 Esc 收起，点小窗唤回。浏览器收到 Alt + Space 时也能模拟切换。</p>
      <p>离线试用数据只存在当前浏览器中。示例会话均为虚构，不读取真实会话和正式版数据，请勿填写敏感内容。</p>
    </template>
  </PreviewWindow>
</template>
