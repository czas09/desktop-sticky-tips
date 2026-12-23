// 原型只在内存中试用，刷新后恢复示例，不读写其他预览的数据。
import type { ReadingStore } from '../../src/reading'

export const readingStore = (): ReadingStore => ({
  async load() { return { drafts: [] } },
  async write() {}
})
export * from '../../src/native'
export const load = async () => ({ dataDir: '', data: null })
export const save = async () => {}
