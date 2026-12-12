import { chromium } from 'playwright-core'

import { fileURLToPath } from 'node:url'
import path from 'node:path'
const outDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../demo')
const browser = await chromium.launch({ channel: 'msedge' })

async function shot(theme, file) {
  const context = await browser.newContext({ viewport: { width: 380, height: 570 }, deviceScaleFactor: 2 })
  const page = await context.newPage()
  await page.goto('http://127.0.0.1:1420/')
  await page.waitForTimeout(900)
  // 设置主题
  await page.evaluate(t => { document.documentElement.dataset.theme = t }, theme)
  await page.getByRole('tab', { name: '提醒' }).click()
  await page.waitForTimeout(500)
  const region = page.locator('.sticky-widget')
  await region.screenshot({ path: outDir + '/' + file })
  await context.close()
}

await shot('dark', 'app-reminder-dark.png')
await shot('light', 'app-reminder-light.png')
console.log('截图已输出到 demo/app-reminder-dark.png 与 demo/app-reminder-light.png')
await browser.close()
