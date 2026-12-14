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
