import { chromium } from 'playwright-core'
import { fileURLToPath } from 'node:url'
import path from 'node:path'

const outDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../demo')
const file = 'file:///' + path.resolve(outDir, 'reminder-monthly-preview.html').replace(/\\/g, '/')
const browser = await chromium.launch({ channel: 'msedge' })

async function shot(theme, name, action) {
  const context = await browser.newContext({ viewport: { width: 1240, height: 900 }, deviceScaleFactor: 2 })
  const page = await context.newPage()
  await page.goto(file + '?theme=' + theme)
  await page.waitForTimeout(500)
  await page.evaluate(t => { document.documentElement.dataset.theme = t; document.body.classList.add('device-frame') }, theme)
  await page.waitForTimeout(200)
  if (action) await action(page)
  await page.waitForTimeout(300)
  const target = name.includes('full') ? page : page.locator('.app-shell')
  await target.screenshot({ path: outDir + '/' + name })
  await context.close()
}

await shot('dark', 'reminder-monthly-list.png')
await shot('dark', 'reminder-monthly-drawer.png', async page => {
  await page.click('#btn-new')
})
await shot('light', 'reminder-monthly-drawer-light.png', async page => {
  await page.click('#btn-new')
})
await shot('dark', 'reminder-monthly-full.png', null)
const pick31 = async page => {
  await page.click('#btn-new')
  await page.waitForTimeout(150)
  await page.click('.month-day[aria-label="31 号"]')
  await page.evaluate(() => window.scrollTo(0, 0))
  await page.waitForTimeout(150)
}
await shot('dark', 'reminder-monthly-drawer-31.png', pick31)
await shot('light', 'reminder-monthly-drawer-31-light.png', pick31)
console.log('done')
await browser.close()
