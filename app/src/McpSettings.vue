<script setup lang="ts">
import { ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { writeText } from '@tauri-apps/plugin-clipboard-manager'
type Policy = Record<string, number>
type Info = {
  enabled: boolean, exe: string, clients: Record<string, Policy>,
  history: { client: string, kind: string, action: string, at: number }[],
  trash: { kind: string, id: string, title: string }[]
}
const modules = { todo:'待办', prompt:'提示词', command:'指令', bookmark:'网址', reminder:'提醒' }
const info = ref<Info>()
const profile = ref('codex')
const policy = ref<Policy>({})
const message = ref('')
const busy = ref(false)
function select() {
  const saved = info.value?.clients[profile.value]
  policy.value = Object.fromEntries(Object.keys(modules).map(m => [m, saved?.[m] ?? 0]))
}
watch(profile, select)
async function run(action = 'info', args: object = {}) {
  if (busy.value) return
  busy.value = true
  message.value = ''
  try {
    info.value = await invoke<Info>('mcp_admin', {action, args})
    select()
    if (action !== 'info') message.value = '已生效'
  } catch (e) { message.value = String(e) }
  finally { busy.value = false }
}
function toggle(e: Event) {
  if ((e.target as HTMLDetailsElement).open) void run()
}
async function copy(toml: boolean) {
  if (!info.value) return
  const command = info.value.exe
  const args = ['--profile', profile.value]
  try {
    await writeText(toml ? '[mcp_servers.sticky_tips]\ncommand = ' + JSON.stringify(command) + '\nargs = ' + JSON.stringify(args)
      : JSON.stringify({mcpServers:{sticky_tips:{command,args}}}, null, 2))
    message.value = '已复制配置，请合并到客户端已有配置中'
  } catch (e) { message.value = String(e) }
}
</script>
<template>
  <details class="mcp" @toggle="toggle">
    <summary>MCP 服务与权限</summary>
    <p>仅本机访问，修改立即生效。配对后将配置复制到对应客户端。请仅授权可信客户端，同一系统账户下的进程可共享凭据。</p>
    <fieldset v-if="info" :disabled="busy">
      <label class="setting-line">启用 MCP 服务<input type="checkbox" class="todo-checkbox" :checked="info.enabled" @change="run('enable',{enabled:!info.enabled})"></label>
      <div class="row">
        <button v-for="name in new Set(['codex','antigravity',...Object.keys(info.clients)])" :key="name" type="button" class="link-btn" @click="profile=name">{{ name }}</button>
      </div>
      <label class="field">客户端名称<input v-model.trim="profile" maxlength="48" @keydown.enter.prevent></label>
      <label v-for="(title,m) in modules" :key="m" class="setting-line">{{ title }}
        <select v-model.number="policy[m]"><option v-for="(label,n) in ['禁止','只读','读写','读写和删除']" :key="n" :value="n">{{ label }}</option></select>
      </label>
      <div class="row">
        <button type="button" class="btn-primary" @click="run('pair',{profile,policy})">{{ info.clients[profile] ? '更新授权' : '配对并授权' }}</button>
        <button v-if="info.clients[profile]" type="button" class="secondary-btn" @click="run('remove',{profile})">撤销授权</button>
      </div>
      <div v-if="info.clients[profile]" class="row">
        <button type="button" class="link-btn" @click="copy(true)">复制 Codex 配置</button>
        <button type="button" class="link-btn" @click="copy(false)">复制 Antigravity 配置</button>
      </div>
      <details><summary>操作历史与回收站 · {{ info.trash.length }}</summary>
        <button type="button" class="link-btn" @click="run()">刷新记录</button>
        <p>删除的记录可在 30 天内恢复。</p>
        <div v-for="item in info.trash" :key="item.id" class="row">{{ item.title }}
          <button type="button" class="link-btn" @click="run('restore',item)">恢复</button>
        </div>
        <p v-for="(item,i) in info.history" :key="i">{{ new Date(item.at).toLocaleString() }} · {{ item.client }} · {{ item.action }} {{ item.kind }}</p>
      </details>
    </fieldset>
    <p role="status">{{ message }}</p>
  </details>
</template>
<style scoped>
.mcp { font-size:13px; padding:10px 0; border-block:1px solid var(--border-subtle); overflow-wrap:anywhere }
summary { cursor:pointer; font-weight:600 }
fieldset { min-width:0; padding:0; border:0; display:grid; gap:9px }
p { font-size:12px; line-height:1.55; margin:6px 0; color:var(--text-secondary) }
.row { display:flex; flex-wrap:wrap; gap:10px; align-items:center }
</style>
