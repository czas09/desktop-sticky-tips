<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { confirm } from '@tauri-apps/plugin-dialog'
import { History, ShieldCheck } from 'lucide-vue-next'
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
const levels = ['禁止', '只读', '读写', '读写和删除']
const valid = computed(() => /^[A-Za-z0-9_-]{1,48}$/.test(profile.value))
const saved = computed(() => {
  const clients = info.value?.clients
  return clients && Object.hasOwn(clients, profile.value) ? clients[profile.value] : undefined
})
const dirty = computed(() => Object.keys(modules).some(key => policy.value[key] !== (saved.value?.[key] ?? 0)))
defineExpose({ busy, dirty })

function resetPolicy() {
  policy.value = Object.fromEntries(Object.keys(modules).map(key => [key, saved.value?.[key] ?? 0]))
}
resetPolicy()

async function select(name: string) {
  if (busy.value || name === profile.value) return
  busy.value = true
  try {
    if (dirty.value && !await confirm('切换客户端将放弃未提交的权限，继续吗？')) return
    profile.value = name
    resetPolicy()
    message.value = ''
  } catch (error) { message.value = String(error) }
  finally { busy.value = false }
}

function editName(event: Event) {
  const input = event.target as HTMLInputElement
  const name = input.value
  if (dirty.value) input.value = profile.value
  void select(name)
}

function toggleService(event: Event) {
  if (!info.value) return
  const input = event.target as HTMLInputElement
  input.checked = info.value.enabled
  void run('enable', { enabled: !info.value.enabled })
}

async function run(action = 'info', args: object = {}) {
  if (busy.value) return
  busy.value = true
  message.value = ''
  try {
    if (action === 'pair') {
      const summary = Object.entries(modules).map(([key, title]) => title + ' · ' + levels[policy.value[key]])
      if (!await confirm(['确认授权给 ' + profile.value + '？', ...summary].join('\n'))) return
    }
    if (action === 'remove' && !await confirm('撤销 ' + profile.value + ' 的授权及未提交的权限？')) return
    const preserve = dirty.value && action !== 'pair' && action !== 'remove'
    info.value = await invoke<Info>('mcp_admin', {action, args})
    if (!preserve) resetPolicy()
    if (action !== 'info') message.value = '已生效'
  } catch (e) { message.value = String(e) }
  finally { busy.value = false }
}
onMounted(() => run())

async function copy(toml: boolean) {
  if (!info.value || busy.value) return
  busy.value = true
  const command = info.value.exe
  const args = ['--profile', profile.value]
  try {
    await writeText(toml ? '[mcp_servers.sticky_tips]\ncommand = ' + JSON.stringify(command) + '\nargs = ' + JSON.stringify(args)
      : JSON.stringify({mcpServers:{sticky_tips:{command,args}}}, null, 2))
    message.value = '已复制配置，请合并到客户端已有配置中'
  } catch (e) { message.value = String(e) }
  finally { busy.value = false }
}
</script>
<template>
  <div class="mcp-settings">
    <div class="prefs-body">
      <section v-if="info">
        <label class="line group"><ShieldCheck :size="17"/>启用 MCP 服务
          <input type="checkbox" role="switch" :checked="info.enabled" :disabled="busy"
            @change="toggleService">
        </label>
        <p>仅限本机。服务开关立即生效。请仅授权可信客户端，同一系统账户下的进程可共享凭据。</p>
        <h2>客户端</h2>
        <div class="options">
          <button v-for="name in new Set(['codex', 'antigravity', ...Object.keys(info.clients)])" :key="name"
            :disabled="busy" :aria-pressed="profile===name" @click="select(name)">{{ name }}</button>
        </div>
        <input :value="profile" aria-label="客户端名称" placeholder="客户端名称" maxlength="48"
          :readonly="busy" @input="editName">
        <p v-if="!valid" role="alert">请输入 1 至 48 位英文字母、数字、下划线或连字符。</p>
        <h2>模块权限</h2>
        <div class="group">
          <label v-for="(title,key) in modules" :key="key" class="line">{{ title }}
            <select v-model.number="policy[key]" :disabled="busy">
              <option v-for="(level,n) in levels" :key="n" :value="n">{{ level }}</option>
            </select>
          </label>
        </div>
        <div v-if="saved" class="options">
          <button :disabled="busy" @click="copy(true)">复制 Codex 配置</button>
          <button :disabled="busy" @click="copy(false)">复制 Antigravity 配置</button>
        </div>
        <details>
          <summary><History :size="15"/>操作历史与回收站 · {{ info.trash.length }}</summary>
          <button :disabled="busy" @click="run()">刷新记录</button>
          <p>删除的记录可在 30 天内恢复。</p>
          <div v-for="item in info.trash" :key="item.kind + item.id" class="line">{{ item.title }}
            <button :disabled="busy" @click="run('restore',item)">恢复</button>
          </div>
          <p v-if="!info.history.length">暂无操作记录</p>
          <p v-for="(item,i) in info.history" :key="i">
            {{ new Date(item.at).toLocaleString() }} · {{ item.client }} · {{ item.action }} {{ item.kind }}
          </p>
        </details>
      </section>
      <section v-else>
        <p v-if="busy">正在读取 MCP 服务状态…</p>
        <button v-else @click="run()">重新加载</button>
      </section>
    </div>
    <p v-if="message" role="status" class="failure">{{ message }}</p>
    <footer v-if="info">
      <small>{{ dirty ? '权限待提交' : '授权独立生效' }}</small>
      <button v-if="saved" :disabled="busy" @click="run('remove', {profile})">撤销授权</button>
      <button class="primary" :disabled="busy || !valid" @click="run('pair', {profile, policy})">
        {{ saved ? '更新授权' : '配对并授权' }}
      </button>
    </footer>
  </div>
</template>
