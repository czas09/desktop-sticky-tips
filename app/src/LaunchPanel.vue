<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import { Loader2, Pencil, Play, Plus, Rocket, Trash2, X } from 'lucide-vue-next'
import { choosePath, desktopMode, launchProject } from './native'
import type { LaunchProject } from './model'

type LaunchState = { phase: 'starting' | 'done' | 'failed', text: string }
const props = defineProps<{ projects: LaunchProject[], flush: () => Promise<void> }>()
const emit = defineEmits<{ notify: [message: string, undo?: () => void] }>()
const states = ref<Record<string, LaunchState>>({})
const succeeded = computed(() => props.projects.filter(p => states.value[p.id]?.phase === 'done').length)
const dialog = ref<HTMLDialogElement>()
const draft = ref({ name: '', directory: '', command: '', ports: '' })
const editing = ref<LaunchProject>()
const error = ref('')

function edit(project?: LaunchProject) {
  editing.value = project
  draft.value = {
    name: project?.name ?? '', directory: project?.directory ?? '',
    command: project?.command ?? '', ports: project?.ports.join(', ') ?? '',
  }
  error.value = ''
  dialog.value?.showModal()
}

async function browse() {
  const form = draft.value
  try {
    const selected = await choosePath(true)
    if (selected) form.directory = selected
  } catch (e) { error.value = String(e) }
}

function submit() {
  const { name, directory, command, ports } = draft.value
  const numbers = ports.trim().split(/[\s,，]+/)
  if (!name.trim()) error.value = '请输入项目名称'
  else if (!/^[a-z]:[\\/]/i.test(directory.trim())) error.value = '请输入带盘符的本地项目目录'
  else if (!command.trim() || /["&|<>^%!\p{Cc}]/u.test(command.trim())) error.value = '请输入单条命令，不支持引号、重定向或命令连接符'
  else if (numbers.some(value => !/^\d+$/.test(value) || +value < 1 || +value > 65535)) error.value = '端口须为 1 到 65535 的整数，多个端口用逗号分隔'
  else {
    const fields = { name: name.trim(), directory: directory.trim(), command: command.trim(), ports: [...new Set(numbers.map(Number))] }
    if (editing.value) {
      Object.assign(editing.value, fields)
      delete states.value[editing.value.id]
    } else {
      props.projects.push({ id: crypto.randomUUID(), ...fields })
    }
    dialog.value?.close()
  }
}

function remove(project: LaunchProject) {
  const list = props.projects
  const index = list.indexOf(project)
  if (index < 0) return
  list.splice(index, 1)
  emit('notify', '已删除「' + project.name + '」', () => list.splice(index, 0, project))
}

function isStarting(id: string) { return states.value[id]?.phase === 'starting' }

async function launch(project: LaunchProject) {
  if (isStarting(project.id)) return
  states.value[project.id] = { phase: 'starting', text: '正在启动，端口就绪后自动打开浏览器…' }
  try {
    await nextTick()
    await props.flush()
    const outcome = await launchProject(project)
    states.value[project.id] = {
      phase: 'done',
      text: (outcome.started ? '已启动并打开 ' : '服务已在运行，已打开 ') + outcome.url,
    }
  } catch (e) {
    states.value[project.id] = { phase: 'failed', text: e instanceof Error ? e.message : String(e) }
  }
}
</script>

<template>
  <section class="pane launch" aria-label="本地项目启动">
    <div class="widget-toolbar">
      <div class="paper ports" v-if="projects.length">
        <b>本地服务 · 本次已打开 {{ succeeded }} / {{ projects.length }}</b>
        <div><span v-for="project in projects" :key="project.id" :title="project.name" :class="{ live: states[project.id]?.phase === 'done' }">{{ project.ports[0] }}</span></div>
      </div>
      <div class="launch-heading">
        <h2 class="section-title">开发项目</h2>
        <button class="btn-primary" @click="edit()"><Plus :size="15"/>新建项目</button>
      </div>
    </div>
    <div class="widget-body">
      <p class="launch-intro" v-if="!desktopMode">一键启动仅在桌面版中可用。预览中的项目仅保存在浏览器。</p>
      <p class="launch-intro" v-else-if="projects.length">点击卡片启动服务并打开网页。服务已在运行时只打开网页。</p>
      <div v-if="projects.length" class="card-list launch-list">
        <div v-for="project in projects" :key="project.id" class="launch-item">
          <button class="launch-card" type="button" :disabled="!desktopMode || isStarting(project.id)" :aria-busy="isStarting(project.id)" :aria-label="'启动并打开 ' + project.name" @click="launch(project)">
            <span class="launch-icon"><img v-if="project.icon" :src="project.icon" alt=""><Rocket v-else :size="19"/></span>
            <span class="launch-info">
              <span class="launch-name">{{ project.name }}</span>
              <span class="launch-path" :title="project.directory">{{ project.directory }}</span>
              <span class="launch-path" :title="project.command">{{ project.command }}</span>
            </span>
            <Loader2 v-if="isStarting(project.id)" class="launch-spin" :size="16" aria-hidden="true" />
            <Play v-else class="launch-go" :size="15" aria-hidden="true" />
          </button>
          <button class="icon-btn" :aria-label="'编辑 ' + project.name" title="编辑项目" :disabled="isStarting(project.id)" @click="edit(project)"><Pencil :size="15"/></button>
          <button class="icon-btn" :aria-label="'删除 ' + project.name" title="删除项目" :disabled="isStarting(project.id)" @click="remove(project)"><Trash2 :size="15"/></button>
          <p v-if="states[project.id]" class="launch-status" :class="{ 'is-error': states[project.id].phase === 'failed' }" role="status">{{ states[project.id].text }}</p>
        </div>
      </div>
      <p v-else class="empty-state">暂无项目，点击「新建项目」添加。</p>
    </div>

    <dialog ref="dialog" class="launch-editor" :aria-label="editing ? '编辑项目' : '新建项目'">
      <form class="drawer" @submit.prevent="submit">
        <header class="drawer-header"><h2>{{ editing ? '编辑项目' : '新建项目' }}</h2><button type="button" class="icon-btn" aria-label="关闭编辑" @click="dialog?.close()"><X :size="17"/></button></header>
        <div class="drawer-body">
          <label class="field">项目名称<input v-model="draft.name" autofocus required maxlength="120" placeholder="例如，前端预览"></label>
          <label class="field">项目目录<input v-model="draft.directory" required placeholder="D:\Projects\demo"></label>
          <button v-if="desktopMode" class="secondary-btn" type="button" @click="browse">选择文件夹</button>
          <label class="field">启动命令<input v-model="draft.command" required placeholder="npm run dev"></label>
          <label class="field">本地端口<input v-model="draft.ports" required placeholder="5173, 5174"><small>多个端口用逗号分隔，按顺序探测。</small></label>
          <small>点击项目卡片会在本机执行命令，请只添加可信项目。</small>
        </div>
        <p v-if="error" class="form-error" role="alert">{{ error }}</p>
        <div class="drawer-actions"><button type="button" class="secondary-btn" @click="dialog?.close()">取消</button><button class="btn-primary">保存</button></div>
      </form>
    </dialog>
  </section>
</template>
