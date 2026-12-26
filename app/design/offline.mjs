// 内联 Vue、图标和样式，双击就能打开，预览时无需启动本地服务。
import { build } from 'vite'
import vue from '@vitejs/plugin-vue'
import { mkdir, writeFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'

export async function buildPreview(root, name) {
  const { output } = await build({
    root: fileURLToPath(root),
    configFile: false, plugins: [vue()],
    build: { write: false, modulePreload: false }
  })
  const html = output.find(item => item.fileName === 'index.html').source
  const script = output.find(item => item.type === 'chunk').code
  const css = output.find(item => item.fileName.endsWith('.css')).source
  const dist = new URL('../../dist/', import.meta.url)
  await mkdir(dist, { recursive: true })
  await writeFile(new URL(name + '-preview.html', dist), html
    .replace(/\r+\n/g, '\n') // Windows 下移动内联脚本后可能留下双回车。
    .replace(/<link [^>]*rel="stylesheet"[^>]*>/, () => '<style>' + css + '</style>')
    .replace(/<script type="module"[^>]*><\/script>/, () => '<script type="module">' + script + '</script>'))
}
