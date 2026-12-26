<script setup lang="ts">
import { ref } from 'vue'
import { HardDrive } from 'lucide-vue-next'
import PreviewWindow from '../PreviewWindow.vue'
import DiskPanel from './DiskPanel.vue'

const background = ref(false)
const notice = ref('')
</script>

<template>
  <PreviewWindow :tab="{ id:'disk', title:'磁盘占用', icon:HardDrive }"
    :compact-title="background ? '磁盘扫描中' : notice" :return-label="background ? '本次磁盘扫描中 · 返回查看' : notice && notice+' · 返回查看'">
    <template #default="{ visible, copy, notify }">
      <DiskPanel v-show="visible" :visible="visible" @background="background=$event" @copy="copy" @notice="notice=$event" @notify="notify"/>
    </template>
    <template #help>
      <p>点「扫描并分析」可按当前用量立即生成报告，关闭监控或未达到阈值时也能使用。普通扫描只更新目录统计。</p>
      <p>点「模拟超限」提前体验下午的检查。D 盘会升到 92%，C 盘会达到 90%。稍等几秒点「查看报告」，可以展开目录或查看模拟会话。</p>
      <p>点「监控设置」调整当前盘的两次检查时间、报警阈值和 Codex 自动分析。点回转箭头重置本盘演示。切到「下载」时仍监控整个 D 盘。</p>
      <p>扫描时试试切换页签或收起小窗。默认会停止扫描，勾选「仅本次允许后台完成」后可继续。</p>
      <p>不会实际定时运行、访问本机文件或调用 Codex。复制会写入剪贴板，刷新后恢复示例。</p>
    </template>
  </PreviewWindow>
</template>
