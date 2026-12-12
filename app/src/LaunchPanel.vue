<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { ChevronRight, Loader2 } from 'lucide-vue-next'
import { desktopMode, launchProject, listProjects, type LaunchProject } from './native'

type LaunchState = { phase: 'starting' | 'done' | 'failed', text: string }

const projects = ref<LaunchProject[]>([])
const loading = ref(true)
const listError = ref('')
const states = ref<Record<string, LaunchState>>({})

onMounted(async () => {
  try { projects.value = await listProjects() }
  catch (error) { listError.value = `无法读取项目列表：${String(error)}` }
  finally { loading.value = false }
})

function isStarting(id: string) { return states.value[id]?.phase === 'starting' }

async function launch(project: LaunchProject) {
  if (isStarting(project.id)) return
  states.value = { ...states.value, [project.id]: { phase: 'starting', text: `正在启动 ${project.name}，端口就绪后自动打开浏览器…` } }
  try {
    const outcome = await launchProject(project.id)
    states.value = { ...states.value, [project.id]: {
      phase: 'done',
      text: outcome.started ? `已启动并打开 ${outcome.url}` : `服务已在运行，已打开 ${outcome.url}`,
    } }
  } catch (error) {
    states.value = { ...states.value, [project.id]: { phase: 'failed', text: error instanceof Error ? error.message : String(error) } }
  }
}
</script>

<template>
  <section class="pane" aria-label="本地项目启动">
    <div class="widget-toolbar">
      <p class="launch-intro">点击项目卡片启动本机开发服务，端口就绪后用默认浏览器打开网页。服务已在运行时只打开网页。</p>
    </div>

    <div class="widget-body">
      <div v-if="projects.length" class="card-list">
        <div v-for="project in projects" :key="project.id" class="launch-item">
          <button class="launch-card" type="button" :disabled="isStarting(project.id)" :aria-busy="isStarting(project.id)" :aria-label="`启动并打开 ${project.name}`" @click="launch(project)">
            <span class="launch-icon"><img :src="project.icon" :alt="`${project.name} 图标`"></span>
            <span class="launch-info">
              <span class="launch-name">{{ project.name }}</span>
              <span class="launch-path" :title="project.directory">{{ project.directory }}</span>
            </span>
            <Loader2 v-if="isStarting(project.id)" class="launch-spin" :size="16" aria-hidden="true" />
            <ChevronRight v-else class="launch-go" :size="16" aria-hidden="true" />
          </button>
          <p v-if="states[project.id]" class="launch-status" :class="{ 'is-error': states[project.id].phase === 'failed' }" role="status">{{ states[project.id].text }}</p>
        </div>
      </div>
      <p v-else-if="loading" class="empty-state" role="status">正在读取项目列表…</p>
      <p v-else-if="listError" class="empty-state" role="alert">{{ listError }}</p>
      <p v-else-if="!desktopMode" class="empty-state">一键启动仅在桌面版中可用，请在 Windows 上运行安装后的程序，或在 app 目录执行 npm run desktop -- dev。</p>
      <p v-else class="empty-state">暂无项目，可在 src-tauri/src/launcher.rs 的 PROJECTS 中添加。</p>
    </div>
  </section>
</template>
