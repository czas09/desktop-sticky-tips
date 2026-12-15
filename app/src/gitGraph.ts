export interface Commit {
  id: string
  parents: string[]
  title: string
  date: string
  author: string
  refs: string
}
export interface Snapshot {
  root: string
  branch: string
  tracking: string
  main: { label: string, id: string, ahead?: string, behind?: string } | null
  head: string
  changes: string[]
  trees: string
  commits: Commit[]
  more: boolean
}

export function parseTrees(raw: string) {
  return raw.split('\0\0').filter(Boolean).map(record => {
    const [path, ...fields] = record.split('\0')
    return { path: path.slice(9), head: fields.find(f => f.startsWith('HEAD '))?.slice(5),
      branch: fields.find(f => f.startsWith('branch refs/heads/'))?.slice(18) }
  })
}

export function commitMarkers(repo: Snapshot, trees: ReturnType<typeof parseTrees>) {
  const byHead = new Map<string, typeof trees>()
  for (const tree of trees) {
    if (!tree.head) continue
    const group = byHead.get(tree.head) ?? []
    group.push(tree)
    byHead.set(tree.head, group)
  }
  return repo.commits.map(commit => {
    const attached = byHead.get(commit.id) ?? []
    const refs = commit.refs.split(', ').filter(Boolean).map(raw => {
      const full = raw.replace(/^HEAD -> /, '').replace(/^tag: /, '')
      const kind = full === 'HEAD' ? '分离' : full.startsWith('refs/tags/') ? '标签'
        : full.startsWith('refs/remotes/') ? '远程' : '本地'
      const label = full.replace(/^refs\/(heads|tags|remotes)\//, '')
      const current = commit.id === repo.head && (kind === '分离' || (kind === '本地' && label === repo.branch))
      const paths = attached.filter(t => kind === '本地' ? t.branch === label : kind === '分离' && !t.branch).map(t => t.path)
      return { kind, label, current, paths }
    })
    const detached = attached.filter(t => !t.branch)
    if (detached.length && !refs.some(r => r.kind === '分离')) {
      refs.push({ kind: '分离', label: '分离 HEAD', current: false, paths: detached.map(t => t.path) })
    }
    const rank = (r: typeof refs[number]) => r.current ? 0 : r.paths.length ? 1 : r.kind === '本地' ? 2 : 3
    refs.sort((a, b) => rank(a) - rank(b))
    const labels = new Set(refs.filter(r => r.kind === '本地').map(r => r.label))
    const remotes = new Set(refs.filter(r => r.kind === '远程').map(r => r.label))
    const badges = refs.filter(r => !(r.kind === '远程' && r.label.startsWith('origin/') && labels.has(r.label.slice(7))))
      .map(r => ({ ...r, origin: r.kind === '本地' && remotes.has('origin/' + r.label) }))
    const title = refs.map(r => [
      (r.current ? '当前 ' : '') + r.kind + ' · ' + r.label, ...r.paths.map(p => '工作树 · ' + p)
    ].join('\n')).join('\n')
    return { refs, badges, title }
  })
}

const palette = ['#2485cd', '#bc599e', '#14977b', '#cd732c', '#8765dc', '#94851a']
type Lane = { id: string, color: string }
const x = (i: number) => 9 + 12 * i

// Each active lane points to a pending ancestor. Converging edges share its slot.
export function layout(commits: Commit[]) {
  let lanes: Lane[] = []
  let serial = 0
  const nextLane = (id: string) => ({ id, color: palette[serial++ % palette.length] })
  return commits.map(commit => {
    const index = lanes.findIndex(lane => lane.id === commit.id)
    const col = index < 0 ? lanes.length : index
    const node = lanes[col] ?? nextLane(commit.id)
    const after = lanes.filter(lane => lane !== node)
    const paths = lanes.map((lane, i) => ({ color: lane.color, d: 'M' + x(i) + ' 0v26' }))
    commit.parents.forEach((id, i) => {
      if (!after.some(lane => lane.id === id)) {
        after.splice(col + i, 0, i ? nextLane(id) : { id, color: node.color })
      }
    })
    function edge(from: number, to: number, color: string) {
      paths.push({ color, d: 'M' + x(from) + ' 26C' + x(from) + ' 42 ' + x(to) + ' 36 ' + x(to) + ' 52' })
    }
    after.forEach((lane, to) => {
      const from = lanes.indexOf(lane)
      if (from >= 0) edge(from, to, lane.color)
      if (commit.parents.includes(lane.id)) edge(col, to, from >= 0 ? node.color : lane.color)
    })
    const width = x(Math.max(col + 1, lanes.length, after.length))
    lanes = after
    return { commit, paths, width, cx: x(col), color: node.color }
  })
}
