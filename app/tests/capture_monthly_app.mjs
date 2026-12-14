import { chromium } from 'playwright-core'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
const outDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../demo')
const browser = await chromium.launch({ channel: 'msedge' })

async function shot(theme, file, action) {
  const context = await browser.newContext({ viewport: { width: 380, height: 570 }, deviceScaleFactor: 2 })
  const page = await context.newPage()
  await page.goto('http://127.0.0.1:1420/')
  await page.waitForTimeout(900)
  await page.evaluate(t => { document.documentElement.dataset.theme = t }, theme)
  await page.getByRole('tab', { name: '提醒' }).click()
  await page.waitForTimeout(400)
  if (action) await action(page)
  await page.waitForTimeout(300)
  await page.locator('.sticky-widget').screenshot({ path: outDir + '/' + file })
  await context.close()
}

await shot('dark', 'app-reminder-monthly-dark.png')
await shot('light', 'app-reminder-monthly-light.png')
await shot('dark', 'app-reminder-monthly-drawer.png', async page => {
  await page.getByRole('region', { name: '每日提醒' }).getByRole('button', { name: '新建' }).click()
  await page.waitForTimeout(200)
  const d = page.getByRole('dialog', { name: '编辑提醒' })
  await d.getByRole('button', { name: '每月', exact: true }).click()
  await page.waitForTimeout(200)
  await d.getByRole('button', { name: '1 号', exact: true }).click()
  await d.getByRole('button', { name: '15 号', exact: true }).click()
  await d.getByRole('button', { name: '每月最后一天' }).click()
  await page.waitForTimeout(200)
})
console.log('done')
await browser.close()
