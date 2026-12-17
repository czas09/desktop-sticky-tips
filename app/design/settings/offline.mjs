import { build } from 'vite'
import vue from '@vitejs/plugin-vue'
import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('.', import.meta.url))
const { output } = await build({
  root, configFile: false, plugins: [vue()],
  build: { write: false, modulePreload: false }
})
const js = output.find(item => item.type === 'chunk').code
const css = output.find(item => item.fileName.endsWith('.css')).source
const html = await readFile(new URL('index.html', import.meta.url), 'utf8')
const dist = new URL('../../../dist/', import.meta.url)
await mkdir(dist, { recursive: true })
await writeFile(new URL('settings-preview.html', dist), html
  .replace('</head>', () => '<style>' + css + '</style></head>')
  .replace(/<script type="module">[\s\S]*?<\/script>/, () => '<script type="module">' + js + '</script>'))
