<script setup lang="ts">
import { ref } from 'vue'
import { useSorting } from './sorting'

const list = ref<HTMLElement | null>(null)
const emit = defineEmits<{ move: [from:number, to:number] }>()
useSorting(list, (from,to) => emit('move',from,to))
</script>

<template>
  <div ref="list" class="card-list"><slot/></div>
</template>
