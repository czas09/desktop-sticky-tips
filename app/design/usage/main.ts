import { createApp, h, ref } from 'vue'
import '../../../styles/theme-tokens.css'
import '../../../styles/components.css'
import '../../src/desktop.css'
import App from '../../src/App.vue'
import '../../src/panels.css'
import { diskPreview } from '../disk/adapter'
import UsagePanel from '../../src/UsagePanel.vue'
import { preview } from './sample'

// 专项预览另有场景选择器。正式安装包使用 src/main.ts，不打包示例。
const selector = window.frameElement?.ownerDocument.querySelector<HTMLSelectElement>('#scene')
const scene = ref(selector?.value ?? 'normal')
if (selector) selector.onchange = () => { scene.value = selector.value }
function recover() {
  if (selector) selector.value = scene.value = 'normal'
}
createApp({
  render: () => h(App, { initialPanel: selector ? 'usage' : undefined }, {
    usage: ({ visible }: { visible: boolean }) =>
      h(UsagePanel, { visible, scene: scene.value, preview: preview(scene.value), onRecover: recover })
  })
}).provide('diskPreview',diskPreview()).directive('focus', { mounted: element => element.focus() }).mount('#app')
