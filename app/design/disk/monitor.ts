import { onBeforeUnmount, reactive } from 'vue'
import { drives, type Entry } from './samples'

export type DriveId = keyof typeof drives
export interface Schedule {
  enabled: boolean
  morning: string
  afternoon: string
  threshold: number
  auto: boolean
}

interface Change {
  path: string
  added: number
  file: string
  action: string
  advice: string
}

// 早上的容量与手动扫描示例一致。下午用同一组变化生成目录树和报告，单位 GB。
const changes: Record<DriveId, Change[]> = {
  D: [
    { path: 'workspace', added: 63.18, file: '渲染缓存.tmp', action: '优先检查',
      advice: '渲染缓存增长最多。先确认导出已完成，再用剪辑软件清理可重建的缓存。' },
    { path: '视频素材\\工作室录制', added: 30.4, file: '新品演示原片.mov', action: '建议保留',
      advice: '新增的是录制原片。确认有可用的异地副本后，再考虑转移到归档盘。' },
    { path: '备份', added: 18.2, file: '工作站增量备份.vhdx', action: '谨慎处理',
      advice: '增量镜像可能依赖旧备份。先用备份工具核对恢复链，避免单独删除镜像。' }
  ],
  C: [
    { path: 'Users\\Demo\\AppData', added: 45.61, file: '本地虚拟机.vhdx', action: '优先检查',
      advice: '虚拟磁盘扩容是主要原因。先检查虚拟机内的缓存，关机后再用管理工具回收空间。' },
    { path: 'Users\\Demo\\Downloads', added: 22.4, file: '工具离线包.iso', action: '核对用途',
      advice: '下载目录新增了离线安装包。确认安装已完成且可以重新下载后，再考虑移除。' },
    { path: 'ProgramData', added: 13.6, file: '应用更新包.zip', action: '谨慎处理',
      advice: '更新包可能用于回滚。先检查是否有待完成的更新，优先使用应用自带的清理功能。' }
  ]
}

function snapshot(id: DriveId, time: string) {
  const drive = drives[id]
  const root = structuredClone(drive.root)
  const rows = changes[id].map(change => {
    let dir = root
    const parents: Entry[] = [root]
    for (const name of change.path.split('\\')) {
      dir = dir.children!.find(entry => entry.name === name)!
      parents.push(dir)
    }
    const before = dir.size
    const existing = dir.children?.find(entry => entry.name === change.file)
    if (existing) {
      existing.size += change.added
      existing.updated = '今天 ' + time
    } else {
      (dir.children ??= []).push({ name: change.file, size: change.added, kind: 'file', files: 1, updated: '今天 ' + time })
    }
    for (const parent of parents.reverse()) {
      parent.size += change.added
      if (!existing && parent.files) parent.files++
      parent.updated = '今天 ' + time
      parent.children?.sort((a, b) => b.size - a.size)
    }
    return { ...change, before, after: dir.size, name: dir.name, path: id + ':\\' + change.path }
  }).sort((a, b) => b.added - a.added)
  const growth = rows.reduce((sum, row) => sum + row.added, 0)
  // 样本精度为 0.01 GB，C 盘 429.21 / 476.9 刚好达到 90%。
  const used = +(drive.used + growth).toFixed(2)
  const percent = Math.round(used * 100) * 100 / Math.round(drive.total * 100)
  return { id, root, rows, growth, used, percent }
}

export type Snapshot = ReturnType<typeof snapshot>
type Provider = 'Codex' | 'Antigravity'
export interface Session { title: string, prompt: string, reply: string }
type Analyzer = (sample: Snapshot, rule: Schedule) => Session

// 只实现 Codex 的本地演示。其他分析器未注册，不在界面提供选择。
const analyzers = {
  Codex: (sample, rule) => {
    const top = sample.rows[0]
    return {
      title: sample.id + ' 盘空间排查 · ' + rule.afternoon,
      prompt: `${sample.id} 盘已用 ${sample.percent}%，达到 ${rule.threshold}% 报警阈值。请对比近 7 天的目录快照，按增长量排序，说明清理风险。只分析，不修改文件。`,
      reply: `近 7 天增加了 ${sample.growth.toFixed(1)} GB，其中 ${Math.round(top.added / sample.growth * 100)}% 来自 ${top.name}。${top.advice}`
    }
  }
} satisfies Partial<Record<Provider, Analyzer>>

type Phase = 'idle' | 'normal' | 'alert' | 'creating' | 'analyzing' | 'ready'
export function useMonitor(id: DriveId) {
  const state = reactive({
    rule: { enabled: true, morning: '10:00', afternoon: '14:00', threshold: 90, auto: true } as Schedule,
    phase: 'idle' as Phase,
    sample: snapshot(id, '14:00'),
    session: null as Session | null,
    unread: false,
    scannedAt: ''
  })
  let timer = 0
  function reset() {
    clearTimeout(timer)
    state.phase = 'idle'
    state.session = null
    state.unread = false
    state.scannedAt = ''
  }
  function simulate() {
    if (state.phase !== 'idle' || !state.rule.enabled) return
    const rule = state.rule
    state.sample = snapshot(id, rule.afternoon)
    if (state.sample.percent < rule.threshold) {
      state.phase = 'normal'
      return
    }
    if (!rule.auto) {
      state.phase = 'alert'
      return
    }
    state.scannedAt = '今天 ' + rule.afternoon
    state.phase = 'creating'
    timer = window.setTimeout(() => {
      state.session = analyzers.Codex(state.sample, rule)
      state.phase = 'analyzing'
      timer = window.setTimeout(() => {
        state.phase = 'ready'
        state.unread = true
      }, 2000)
    }, 1300)
  }
  onBeforeUnmount(() => clearTimeout(timer))
  return { state, simulate, reset }
}
