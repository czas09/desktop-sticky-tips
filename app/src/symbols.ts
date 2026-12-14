export interface SymbolEntry {
  value: string
  label: string
  starColor?: string
  circleColor?: string
}
export interface SymbolGroup {
  defaultsVersion?: number
  id: string
  title: string
  entries: SymbolEntry[]
}

export function withSymbolDefaults(groups: SymbolGroup[]): SymbolGroup[] {
  const emoji = groups.find(group => group.id === 'emoji')
  if (emoji && !emoji.defaultsVersion) {
    emoji.defaultsVersion = 1
    const white = emoji.entries.findIndex(entry => entry.value === '⚪')
    if (!emoji.entries.some(entry => entry.value === '⬤')) {
      emoji.entries.splice(white < 0 ? emoji.entries.length : white, 0, { value: '⬤', label: '浅灰色圆圈', circleColor: '#bdbdbd' })
    }
  }
  return groups
}

export function defaultSymbolGroups(): SymbolGroup[] {
  const entries = (pairs: [string, string][]): SymbolEntry[] => pairs.map(([value, label]) => ({ value, label }))
  const stars = entries([['★', '实心五角星'], ['☆', '空心五角星'], ['⭐', '金星'], ['🌟', '闪亮的星星']])
  for (const [circle, name, color] of [
    ['🔴', '红', '#d63c3c'], ['🟠', '橙', '#df7218'], ['🟡', '黄', '#d6a600'],
    ['🟢', '绿', '#28904c'], ['🔵', '蓝', '#377bc7'], ['🟣', '紫', '#9951ba'], ['🟤', '棕', '#94613d'],
  ]) {
    stars.push({ value: `${circle}★`, label: `${name}色五角星`, starColor: color })
  }
  return withSymbolDefaults([
    { id: 'emoji', title: 'Emoji', entries: entries([
      ['🔴', '红色圆圈'], ['🟠', '橙色圆圈'], ['🟡', '黄色圆圈'], ['🟢', '绿色圆圈'], ['🔵', '蓝色圆圈'],
      ['🟣', '紫色圆圈'], ['🟤', '棕色圆圈'], ['⚫', '黑色圆圈'], ['⚪', '白色圆圈'], ['🤔', '思考'],
    ]) },
    { id: 'letters', title: '字母', entries: entries([['T', '大写 T'], ['t', '小写 t'], ['Y', '大写 Y'], ['y', '小写 y']]) },
    { id: 'stars', title: '五角星', entries: stars },
  ])
}
