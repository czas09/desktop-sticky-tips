import { readFile, writeFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import { build } from 'vite'

const root = fileURLToPath(new URL('../', import.meta.url))
const usage = process.argv.includes('--usage')
const todo = process.argv.includes('--todo')
const name = usage ? 'usage-preview' : todo ? 'todo-preview' : 'preview'
const { output } = await build({
  root,
  mode: usage || todo ? name : 'production',
  // 仅在待办设计稿中替换页签和存取接口，沿用正式版的窗口、导航与主题。
  resolve: todo ? { alias: {
    './TodoPanel.vue': fileURLToPath(new URL('../design/todo/TodoPanel.vue', import.meta.url)),
    './native': fileURLToPath(new URL('../design/todo/native.ts', import.meta.url)),
  } } : {},
  build: {
    write: false, modulePreload: false, cssCodeSplit: false,
    rollupOptions: usage ? { input: 'design/usage/main.ts' } : {},
  },
})
const entry = output.find(file => file.type === 'chunk' && file.isEntry)
const css = output.find(file => file.fileName.endsWith('.css'))
if (!entry || !css || output.some(file => file !== entry && file !== css && file.fileName !== 'index.html')) {
  throw new Error('预览需要单个脚本和样式表，请检查是否新增了分块或外部资源')
}

// 在独立视口中加载正式入口，让高度断点、弹窗和快捷键与桌面窗口保持一致。
const shell = await readFile(new URL('../design/preview.html', import.meta.url), 'utf8')
const todoControls = todo && await readFile(new URL('../design/todo/controls.html', import.meta.url), 'utf8')
const html = shell
  .replace('正式版界面预览', usage ? '用量设计预览' : todo ? '待办分组与子待办原型' : '正式版界面预览')
  .replace('<!-- description -->', todo ? todoControls : usage ? `<span>用量设计 · 模拟数据</span>
    <label>场景
      <select id="scene" aria-label="用量示例场景">
        <option value="normal">正常</option><option value="partial">部分缺价</option>
        <option value="failed">读取失败</option><option value="empty">暂无记录</option>
      </select>
    </label>` : '<span>界面预览 · 示例数据仅保存在浏览器中</span>')
  .replace('<!-- app -->', () =>
  `<style>${css.source}</style>\n<div id="app"></div>\n<script type="module">${entry.code.replace(/<\/script/gi, '<\\/script')}</script>`)
await writeFile(new URL(`../../demo/${name}.html`, import.meta.url), html)
