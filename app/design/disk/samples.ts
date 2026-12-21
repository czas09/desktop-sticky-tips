// 全部数值为演示数据，单位 GB。目录汇总和两个视图从同一份样本推导。
export interface Entry {
  name: string
  size: number
  kind: 'folder' | 'file' | 'group'
  children?: Entry[]
}

const file = (name: string, size: number): Entry => ({ name, size, kind:'file' })
function folder(name: string, small: number, ...children: Entry[]): Entry {
  if (small) children.push({ name:'小于 1 GB 的文件', size:small, kind:'group' })
  children.sort((a,b) => b.size - a.size)
  return { name, size:children.reduce((sum,e) => sum + e.size, 0), kind:'folder', children }
}

const downloads = folder('下载', 7.2,
  file('设计素材合集.zip', 12.5), file('开发环境.iso', 6.3), file('产品演示.mp4', 2.4))

const data = folder('D:', 0,
  folder('视频素材', 12.6,
    folder('旅行纪录片', 9.8, file('海岸线 · 4K 原片.mov', 62.4), file('航拍素材.mov', 38.2)),
    folder('工作室录制', 11.2, file('产品发布会全程录屏.mp4', 34.6), file('花絮.mp4', 16.8)),
    file('年度回顾_终版.mov', 29.2)),
  folder('workspace', 51.3,
    folder('移动客户端', 47.8, file('调试镜像.img', 13.6)),
    folder('桌面工具', 40.8, file('测试环境.vhdx', 18.7))),
  folder('备份', 12.4,
    file('工作站备份.vhdx', 58.2), file('项目归档_下半年.7z', 37.5), file('旧设备资料.zip', 15.6)),
  folder('游戏', 82.6, file('场景资源.pak', 16.5)),
  folder('照片', 46.7, file('家庭相册.zip', 8.5)),
  downloads,
  folder('文档', 11.8, file('调研附件.7z', 4.3)))

const system = folder('C:', 2.4,
  folder('Users', 17.6,
    folder('Demo', 42.4, folder('Downloads', 5.1, file('离线安装包.iso', 7.2)),
      folder('AppData', 33.6, file('本地虚拟机.vhdx', 26.8)))),
  folder('Program Files', 72.6, file('assets.pak', 11.2)),
  folder('Windows', 44.2),
  folder('ProgramData', 14.7),
  folder('Program Files (x86)', 12.1),
  file('pagefile.sys', 8.5))

const d = { label:'数据盘 (D:)', total:931.5, used:745.2, root:data }
const c = { label:'系统盘 (C:)', total:476.9, used:347.6, root:system }
export const scopes = [
  { drive:d, root:data, path:'D:\\', count:368124, skipped:3 },
  { drive:c, root:system, path:'C:\\', count:927450, skipped:17 },
  { drive:d, root:downloads, path:'D:\\下载\\', count:2618, skipped:0 }
]

export function largeFiles(root: Entry, path: string): Entry[] {
  const files: Entry[] = []
  function visit(entry: Entry, parent: string) {
    if (entry.kind === 'file') files.push({ ...entry, name:parent + entry.name })
    else entry.children?.forEach(e => visit(e, parent + entry.name + '\\'))
  }
  root.children?.forEach(entry => visit(entry, path))
  return files.sort((a,b) => b.size-a.size).slice(0,100)
}
