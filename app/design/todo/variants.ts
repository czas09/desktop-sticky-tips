import { ref } from 'vue'

export const designs = {
  A: ['极简清单', '浅色边框围住整组子项，逐行勾选。'],
  B: ['并排卡片', '每项单独一格，适合并行的小任务。'],
  C: ['单步聚焦', '一次看一项，勾完自动切到下一项。'],
  D: ['步骤时间线', '用序号串起先后顺序，标出当前步骤。'],
  E: ['紧凑标签', '短任务并排换行，给主清单留出空间。'],
} as const
export type Variant = keyof typeof designs
export const variant = ref<Variant>()

// 外框只改变查看方式。切换版本时，完整待办页一直保留在同一个视口中。
const shell = window.parent.document
const root = document.documentElement
function syncView() {
  const key = (window.parent.location.hash.slice(1) || 'A') as Variant
  variant.value = Object.hasOwn(designs, key) ? key : undefined
  root.classList.toggle('compare', !variant.value)
  shell.body.classList.toggle('compare', !variant.value)
  if (variant.value) document.getElementById('tab-todo')?.click()
  for (const link of shell.querySelectorAll<HTMLAnchorElement>('nav a')) {
    const design = designs[link.hash.slice(1) as Variant]
    if (design) link.title = design[0]
    if (link.hash === '#' + (variant.value || 'all')) link.setAttribute('aria-current', 'page')
    else link.removeAttribute('aria-current')
  }
}
window.parent.addEventListener('hashchange', syncView)
syncView()

const theme = shell.querySelector<HTMLButtonElement>('#theme')!
function updateThemeLabel() {
  theme.textContent = root.dataset.theme === 'dark' ? '切换浅色' : '切换深色'
}
theme.onclick = () => { root.dataset.theme = root.dataset.theme === 'dark' ? 'light' : 'dark' }
new MutationObserver(updateThemeLabel).observe(root, { attributes: true, attributeFilter: ['data-theme'] })
updateThemeLabel()
