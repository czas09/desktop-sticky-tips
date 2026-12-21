<script setup lang="ts">
defineProps<{ size: number }>()
</script>

<template>
  <svg class="usage-mark" aria-hidden="true" focusable="false" viewBox="0 0 24 24"
    :width="size" :height="size" fill="currentColor">
    <!-- 四角星与两侧的代码括号分开绘制，缩到导航尺寸仍有留白。 -->
    <path d="M13.4 1C13.4 8.2 15 9.8 18.9 11C13.9 13.3 12.6 15.6 10.6 23
      C10.6 15.8 9 14.2 5.1 13C10.1 10.7 11.4 8.4 13.4 1Z"/>
    <path d="M10 1.5 1 9.5V16.5L7.5 22 6.5 17.4 3.8 15.1V10.9L8.4 6.9Z
      M14 22.5 23 14.5V7.5L16.5 2 17.5 6.6 20.2 8.9V13.1L15.6 17.1Z"/>
  </svg>
</template>
