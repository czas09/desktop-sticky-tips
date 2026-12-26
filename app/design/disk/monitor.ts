import { onBeforeUnmount, reactive } from 'vue'
import { drives, type Entry } from './samples'

export type DriveId = keyof typeof drives
import type { Schedule } from '../../src/disk/types'
export type { Schedule } from '../../src/disk/types'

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

// 手动分析沿用屏幕上的用量。初始示例用已有文件和目录还原 7 天前的大小。
const recent: Record<DriveId, Change[]> = {
  D: [
    { path: 'workspace\\桌面工具', added: 16.7, file: 'build-target', action: '优先检查',
      advice: '构建目录增长最多。确认没有正在运行的构建，保留要发布的版本，再清理可重新生成的产物。' },
    { path: '下载', added: 12.5, file: '设计素材合集.zip', action: '核对用途',
      advice: '检查压缩包是否已完整解压，确认原始素材另有备份后再处理。' },
    { path: '备份', added: 8.2, file: '工作站备份.vhdx', action: '建议保留',
      advice: '备份镜像仍在增长，先核对恢复点和保留周期。' }
  ],
  C: [
    { ...changes.C[0], added: 16.8 },
    { ...changes.C[1], added: 7.2, file: '离线安装包.iso' },
    { path: 'Program Files', added: 4.8, file: 'assets.pak', action: '建议保留',
      advice: '这是应用资源文件。如需释放空间，先检查对应应用是否仍在使用。' }
  ]
}

function snapshot(id: DriveId, time: string, initial = false) {
  const drive = drives[id]
  const root = structuredClone(drive.root)
  const rows = (initial ? recent : changes)[id].map(change => {
    let dir = root
    const parents: Entry[] = [root]
    for (const name of change.path.split('\\')) {
      dir = dir.children!.find(entry => entry.name === name)!
      parents.push(dir)
    }
    const info = { ...change, name: dir.name, path: id + ':\\' + change.path }
    if (initial) return { ...info, before: dir.size - change.added, after: dir.size }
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
    return { ...info, before, after: dir.size }
  }).sort((a, b) => b.added - a.added)
  const growth = rows.reduce((sum, row) => sum + row.added, 0)
  // 样本精度为 0.01 GB，C 盘 429.21 / 476.9 刚好达到 90%。
  const used = initial ? drive.used : +(drive.used + growth).toFixed(2)
  const percent = initial ? Math.round(used / drive.total * 100) : Math.round(used * 100) * 100 / Math.round(drive.total * 100)
  return { id, root, rows, growth, used, percent, initial }
}

export type Snapshot = ReturnType<typeof snapshot>
type Provider = 'Codex' | 'Antigravity'
export interface Session { title: string, prompt: string, reply: string, manual: boolean, time: string }
type Analyzer = (sample: Snapshot, rule: Schedule, manual: boolean, time: string) => Session

// 只实现 Codex 的本地演示。其他分析器未注册，不在界面提供选择。
const analyzers = {
  Codex: (sample, rule, manual, time) => {
    const top = sample.rows[0]
    const reason = manual ? '用户手动发起扫描' : `达到 ${rule.threshold}% 报警阈值`
    return {
      manual, time,
      title: sample.id + ' 盘空间排查 · ' + time,
      prompt: `${sample.id} 盘已用 ${sample.percent}%，${reason}。请对比近 7 天的目录快照，按增长量排序，说明清理风险。只分析，不修改文件。`,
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
    if (state.sample.initial) state.sample = snapshot(id, state.rule.afternoon)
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
    analyze(rule.afternoon, false)
  }
  function analyze(time: string, manual = true) {
    if (state.phase === 'creating' || state.phase === 'analyzing') return
    if (manual && state.phase === 'idle') state.sample = snapshot(id, time, true)
    state.scannedAt = '今天 ' + time
    state.unread = false
    state.session = analyzers.Codex(state.sample, state.rule, manual, time)
    state.phase = 'creating'
    timer = window.setTimeout(() => {
      state.phase = 'analyzing'
      timer = window.setTimeout(() => {
        state.phase = 'ready'
        state.unread = true
      }, 2000)
    }, 1300)
  }
  onBeforeUnmount(() => clearTimeout(timer))
  return { state, simulate, analyze, reset }
}
