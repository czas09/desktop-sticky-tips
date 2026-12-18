import { readFile, writeFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import { build } from 'vite'

const root = fileURLToPath(new URL('../', import.meta.url))
const { output } = await build({
  root,
  build: { write: false, modulePreload: false, cssCodeSplit: false },
})
const entry = output.find(file => file.type === 'chunk' && file.isEntry)
const css = output.find(file => file.fileName.endsWith('.css'))
if (!entry || !css || output.some(file => file !== entry && file !== css && file.fileName !== 'index.html')) {
  throw new Error('预览需要单个脚本和样式表，请检查是否新增了分块或外部资源')
}

// 在独立视口中加载正式入口，让高度断点、弹窗和快捷键与桌面窗口保持一致。
const shell = await readFile(new URL('../design/preview.html', import.meta.url), 'utf8')
const html = shell.replace('<!-- app -->', () =>
  `<style>${css.source}</style>\n<div id="app"></div>\n<script type="module">${entry.code.replace(/<\/script/gi, '<\\/script')}</script>`)
await writeFile(new URL('../../demo/preview.html', import.meta.url), html)
