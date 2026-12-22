<script setup lang="ts">
import { ref } from 'vue'
import { HardDrive } from 'lucide-vue-next'
import PreviewWindow from '../PreviewWindow.vue'
import DiskPanel from './DiskPanel.vue'

const background = ref(false)
</script>

<template>
  <PreviewWindow :tab="{ id:'disk', title:'磁盘占用', icon:HardDrive }"
    :compact-title="background ? '磁盘扫描中' : ''" :return-label="background ? '本次磁盘扫描中 · 返回查看' : ''">
    <template #default="{ visible, copy }">
      <DiskPanel v-show="visible" :visible="visible" @background="background=$event" @copy="copy"/>
    </template>
    <template #help>
      <p>点黄色区域的盘符，切到 C 盘体验首次扫描，或只扫描「下载」。D 盘预置了一份扫描结果。</p>
      <p>扫描时试试切换页签或收起小窗。默认会停止扫描，勾选「仅本次允许后台完成」后可继续。</p>
      <p>数据、扫描耗时和文件定位均为模拟。不会访问本机文件。复制会写入剪贴板，刷新后恢复示例。</p>
    </template>
  </PreviewWindow>
</template>
