import { buildPreview } from '../offline.mjs'
await buildPreview(new URL('.', import.meta.url), 'reading-topics')
