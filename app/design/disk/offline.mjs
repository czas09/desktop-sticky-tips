import { copyFile } from 'node:fs/promises'
import { buildPreview } from '../offline.mjs'
await buildPreview(new URL('.', import.meta.url), 'disk')
const root = new URL('../../../', import.meta.url)
await copyFile(new URL('dist/disk-preview.html', root), new URL('demo/disk-preview.html', root))
