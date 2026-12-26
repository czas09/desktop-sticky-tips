// 全部数值为演示数据，单位 GB。目录汇总和两个视图从同一份样本推导。
export interface Entry {
  name: string
  size: number
  kind: 'folder' | 'file' | 'group'
  files?: number
  updated?: string
  tag?: string
  /** 模拟全盘扫描时为控制内存上限而未保留明细的深层目录 */
  deferred?: boolean
  children?: Entry[]
}

const file = (name: string, size: number, updated?: string, tag?: string): Entry => ({
  name, size, kind: 'file', files: 1, updated, tag
})
function folder(name: string, small: number, meta?: { files?: number, updated?: string, tag?: string, deferred?: boolean }, ...children: Entry[]): Entry {
  if (small) children.push({ name: '小于 1 GB 的文件', size: small, kind: 'group', files: meta?.files ? Math.max(1, Math.round(meta.files * 0.6)) : undefined })
  children.sort((a, b) => b.size - a.size)
  const childSize = children.reduce((sum, e) => sum + e.size, 0)
  const childFiles = children.reduce((sum, e) => sum + (e.files ?? 0), 0)
  return {
    name,
    size: childSize,
    kind: 'folder',
    files: meta?.files ?? (childFiles || undefined),
    updated: meta?.updated,
    tag: meta?.tag,
    deferred: meta?.deferred,
    children
  }
}

/** 模拟按需补扫某个未缓存明细的深层目录后返回的子项 */
export const deferredDetails: Record<string, Entry[]> = {
  'build-target': [
    folder('debug', 10.5, { files: 13683, updated: '今天 00:24', tag: '构建' },
      { name: 'deps', size: 5.4, kind: 'folder', files: 3128, updated: '今天 00:24' },
      { name: 'build', size: 2.4, kind: 'folder', files: 2571, updated: '今天 00:21' },
      { name: 'incremental', size: 2.4, kind: 'folder', files: 2918, updated: '今天 00:24', tag: '缓存' },
      { name: 'desktop_sticky_tips.pdb', size: 0.3, kind: 'file', files: 1, updated: '今天 00:24' }
    ),
    folder('release', 6.2, { files: 14748, updated: '今天 00:29', tag: '构建' },
      { name: 'deps', size: 4.7, kind: 'folder', files: 4413, updated: '今天 00:28' },
      { name: 'build', size: 1.5, kind: 'folder', files: 3241, updated: '今天 00:29' }
    )
  ]
}

const downloads = folder('下载', 7.2, { files: 2618, updated: '今天 10:12' },
  file('设计素材合集.zip', 12.5, '3 天前', '归档'),
  file('开发环境.iso', 6.3, '12 天前', '镜像'),
  file('产品演示.mp4', 2.4, '昨天 18:40'))

const data = folder('D:', 0, { files: 368124 },
  folder('视频素材', 12.6, { files: 4820, updated: '昨天 20:15' },
    folder('旅行纪录片', 9.8, { files: 1840, updated: '昨天 19:02' },
      file('海岸线 · 4K 原片.mov', 62.4, '昨天 18:55'),
      file('航拍素材.mov', 38.2, '2 天前')),
    folder('工作室录制', 11.2, { files: 2150, updated: '5 天前' },
      file('产品发布会全程录屏.mp4', 34.6, '5 天前'),
      file('花絮.mp4', 16.8, '5 天前')),
    file('年度回顾_终版.mov', 29.2, '1 周前')),
  folder('workspace', 51.3, { files: 186400, updated: '今天 00:29' },
    folder('移动客户端', 47.8, { files: 84200, updated: '2 天前' },
      file('调试镜像.img', 13.6, '2 天前', '镜像')),
    folder('桌面工具', 24.1, { files: 73769, updated: '今天 00:29' },
      { name: 'build-target', size: 16.7, kind: 'folder', files: 28433, updated: '今天 00:29', tag: '构建', deferred: true },
      file('测试环境.vhdx', 18.7, '4 天前'))),
  folder('备份', 12.4, { files: 3120, updated: '3 天前', tag: '归档' },
    file('工作站备份.vhdx', 58.2, '3 天前'),
    file('项目归档_下半年.7z', 37.5, '9 天前', '归档'),
    file('旧设备资料.zip', 15.6, '2 个月前', '归档')),
  folder('游戏', 82.6, { files: 92400, updated: '6 天前' },
    file('场景资源.pak', 16.5, '6 天前')),
  folder('照片', 46.7, { files: 54120, updated: '昨天 14:30' },
    file('家庭相册.zip', 8.5, '2 周前', '归档')),
  downloads,
  folder('文档', 11.8, { files: 24646, updated: '今天 09:10' },
    file('调研附件.7z', 4.3, '1 周前', '归档')))

const system = folder('C:', 2.4, { files: 927450 },
  folder('Users', 17.6, { files: 312000, updated: '今天 00:30' },
    folder('Demo', 42.4, { files: 311200, updated: '今天 00:30' },
      folder('Downloads', 5.1, { files: 1420, updated: '昨天 21:00' },
        file('离线安装包.iso', 7.2, '4 天前', '镜像')),
      folder('AppData', 33.6, { files: 298400, updated: '今天 00:30', tag: '缓存' },
        file('本地虚拟机.vhdx', 26.8, '昨天 22:18')))),
  folder('Program Files', 72.6, { files: 215000, updated: '3 天前' },
    file('assets.pak', 11.2, '3 天前')),
  folder('Windows', 44.2, { files: 284000, updated: '今天 00:15' }),
  folder('ProgramData', 14.7, { files: 64200, updated: '昨天 23:40' }),
  folder('Program Files (x86)', 12.1, { files: 51800, updated: '5 天前' }),
  file('pagefile.sys', 8.5, '今天 00:30'))

export const drives = {
  D: { id: 'D', label: '数据盘 (D:)', total: 931.5, used: 745.2, root: data },
  C: { id: 'C', label: '系统盘 (C:)', total: 476.9, used: 347.6, root: system }
} as const
const { D: d, C: c } = drives
export const scopes = [
  { drive: d, root: data, path: 'D:\\', count: 368124, skipped: 3 },
  { drive: c, root: system, path: 'C:\\', count: 927450, skipped: 17 },
  { drive: d, root: downloads, path: 'D:\\下载\\', count: 2618, skipped: 0 }
]

export function largeFiles(root: Entry, path: string): Entry[] {
  const files: Entry[] = []
  function visit(entry: Entry, parent: string) {
    if (entry.kind === 'file') files.push({ ...entry, name: parent + entry.name })
    else entry.children?.forEach(e => visit(e, parent + entry.name + '\\'))
  }
  root.children?.forEach(entry => visit(entry, path))
  return files.sort((a, b) => b.size - a.size).slice(0, 100)
}

export function formatCount(count?: number): string {
  if (!count) return ''
  if (count >= 10000) return (count / 10000).toFixed(1) + '万'
  return count.toLocaleString('zh-CN')
}
