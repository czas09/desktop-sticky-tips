import { readFile, writeFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import { build } from 'vite'

const root = fileURLToPath(new URL('../', import.meta.url))
const usage = process.argv.includes('--usage')
const { output } = await build({
  root,
  mode: usage ? 'usage-preview' : 'production',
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
const html = shell
  .replace('正式版界面预览', usage ? '用量设计预览' : '正式版界面预览')
  .replace('<!-- description -->', usage ? `<span>用量设计 · 模拟数据</span>
    <label>场景
      <select id="scene" aria-label="用量示例场景">
        <option value="normal">正常</option><option value="partial">部分缺价</option>
        <option value="failed">读取失败</option><option value="empty">暂无记录</option>
      </select>
    </label>` : '<span>界面预览 · 示例数据仅保存在浏览器中</span>')
  .replace('<!-- app -->', () =>
  `<style>${css.source}</style>\n<div id="app"></div>\n<script type="module">${entry.code.replace(/<\/script/gi, '<\\/script')}</script>`)
await writeFile(new URL(usage ? '../../demo/usage-preview.html' : '../../demo/preview.html', import.meta.url), html)
