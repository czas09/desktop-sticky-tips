import type { PriorityColor, TodoItem } from '../../src/model'

export const inbox = '未分组'
export interface Step { id: string, title: string, completed: boolean }
export interface Task extends TodoItem {
  group: string
  steps: Step[]
  expanded: boolean
  stepDraft?: string
}

export function task(title: string, group: string, order: number, tags: string[] = [], color: PriorityColor = null): Task {
  const now = Date.now()
  return { id: crypto.randomUUID(), title, group, order, tags, color, createdAt: now, updatedAt: now,
    completed: false, pinned: false, steps: [], expanded: false }
}

export function sample() {
  const groups = ['产品迭代', '周末出行', inbox]
  const review = task('准备新版评审', groups[0], 0, ['今天'], 'amber')
  review.expanded = true
  review.steps = ['整理用户反馈', '标注交互稿改动', '发出评审邀请'].map((title, i) =>
    ({ id: crypto.randomUUID(), title, completed: i === 0 }))
  const travel = task('准备徒步装备', groups[1], 2, ['周六'], 'green')
  travel.steps = ['清洗背包', '充好头灯', '备好饮用水', '下载离线地图'].map((title, i) =>
    ({ id: crypto.randomUUID(), title, completed: i < 2 }))
  return {
    groups,
    tasks: [
      review, task('确认开发排期', groups[0], 1, ['跟进'], 'blue'), travel,
      task('去驿站取快递', inbox, 3, ['今天']),
      { ...task('同步上周会议纪要', groups[0], 4), completed: true },
      { ...task('订好往返车票', groups[1], 5), completed: true },
    ],
  }
}
