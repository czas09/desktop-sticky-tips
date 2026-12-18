import { createApp, h, ref } from 'vue'
import '../../../styles/theme-tokens.css'
import '../../../styles/components.css'
import '../../src/desktop.css'
import App from '../../src/App.vue'
import '../../src/panels.css'
import { allPanels } from '../../src/model'
import UsagePanel from './UsagePanel.vue'

// 只有这份独立入口注册第十项，模拟数据与场景切换不会进入桌面构建。
allPanels.push({ id: 'usage', title: '用量' })
const selector = window.frameElement!.ownerDocument.querySelector<HTMLSelectElement>('#scene')!
const scene = ref(selector.value)
selector.onchange = () => { scene.value = selector.value }
function recover() {
  selector.value = scene.value = 'normal'
}
createApp({
  render: () => h(App, { initialPanel: 'usage' }, {
    usage: ({ visible }: { visible: boolean }) =>
      h(UsagePanel, { visible, scene: scene.value, onRecover: recover })
  })
}).directive('focus', { mounted: element => element.focus() }).mount('#app')
