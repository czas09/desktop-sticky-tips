import { fileURLToPath } from 'node:url'
import { chromium } from 'playwright-core'

async function main() {
  const browser = await chromium.launch({ channel: process.env.STICKY_TIPS_TEST_BROWSER || 'msedge' })
  const context = await browser.newContext({
    viewport: { width: 380, height: 570 },
  })
  await context.addInitScript({ path: fileURLToPath(new URL('./clipboard.js', import.meta.url)) })
  const page = await context.newPage()
  page.setDefaultTimeout(6000)
  const errors = []
  page.on('pageerror', e => errors.push(String(e)))
  // favicon.ico 缺失与功能无关，项目本身未提供该资源
  page.on('console', m => {
    if (m.type() !== 'error') return
    const url = m.location()?.url ?? ''
    if (url.includes('favicon')) return
    errors.push('console: ' + m.text() + ' @ ' + url)
  })

  await page.goto(process.env.STICKY_TIPS_TEST_URL || 'http://127.0.0.1:1420/')
  await page.waitForTimeout(600)

  const count = async sel => page.locator(sel).count()
  const expectCount = async (sel, n, label) => {
    const c = await count(sel)
    if (c !== n) throw new Error(label + ': expected ' + n + ' got ' + c)
  }

  const selectedTitle = async () => {
    const tab = page.getByRole('tab', { selected: true })
    return await tab.getAttribute('aria-label') || await tab.innerText()
  }
  await page.keyboard.press('ArrowLeft')
  if (await selectedTitle() !== '阅读草稿') throw new Error('未聚焦页签时左键未循环')
  await page.locator('.tab-btn:focus').blur()
  await page.keyboard.press('ArrowRight')
  if (await selectedTitle() !== '待办') throw new Error('未聚焦页签时右键未循环')
  const todoInput = page.getByLabel('添加待办', { exact: true })
  await todoInput.fill('abc')
  await todoInput.press('ArrowLeft')
  if (await selectedTitle() !== '待办' || await todoInput.evaluate(el => el.selectionStart) !== 2) throw new Error('方向键干扰输入')
  await todoInput.fill('')
  await page.keyboard.down('Alt')
  for (const [index, title] of ['待办', '提示词', '网址', '常用指令', '字符', '启动', '提醒', 'Git', '路径'].entries()) {
    await page.keyboard.press(`Digit${index + 1}`)
    if (await selectedTitle() !== title) throw new Error('快捷键未切换到' + title)
  }
  await page.keyboard.up('Alt')
  await page.keyboard.press('ArrowRight')
  if (await selectedTitle() !== '用量') throw new Error('路径右侧应为用量')
  await page.keyboard.press('ArrowRight')
  if (await selectedTitle() !== '阅读草稿') throw new Error('未到达第十一个页签')
  await page.keyboard.press('ArrowRight')
  if (await selectedTitle() !== '待办') throw new Error('快捷键切换后方向键未循环')

  const settings = page.getByRole('dialog', { name: '窗口设置' })
  async function editTabs() {
    await page.getByRole('button', { name: '设置', exact: true }).click()
    await settings.getByRole('button', { name: '页签', exact: true }).click()
  }
  const saveTabs = () => settings.getByText('保存设置').click()
  await editTabs()
  await settings.getByLabel('显示待办', { exact: true }).click()
  await settings.getByLabel('上移网址').click()
  await saveTabs()
  if (await selectedTitle() !== '网址') throw new Error('隐藏当前页后未切换到首项')
  await page.reload()
  await page.getByRole('button', { name: '新建', exact: true }).waitFor()
  if (await selectedTitle() !== '网址') throw new Error('未保存页签顺序')
  await page.keyboard.press('Alt+Digit2')
  if (await selectedTitle() !== '提示词') throw new Error('快捷键未跟随排序')
  await page.setViewportSize({ width: 720, height: 570 })
  await page.locator('.workspace:not(.split)').waitFor()
  if (await todoInput.isVisible()) throw new Error('隐藏待办后仍显示双栏')
  await editTabs()
  await settings.getByText('恢复默认').click()
  page.once('dialog', dialog => dialog.accept())
  await settings.getByText('取消').click()
  if (await page.locator('#tab-todo').count()) throw new Error('取消时修改了页签')
  await editTabs()
  await settings.getByText('恢复默认').click()
  await saveTabs()
  await page.locator('.workspace:not(.split)').waitFor()
  if (await todoInput.isVisible()) throw new Error('恢复默认顺序意外展开待办')
  await page.setViewportSize({ width: 380, height: 570 })

  // ===== 提醒页签 =====
  await page.getByRole('tab', { name: '提醒' }).click()
  const reminder = page.getByRole('region', { name: '每日提醒' })
  await reminder.waitFor({ state: 'visible' })

  if (!(await reminder.locator('.alarm-time').first().isVisible())) throw new Error('未显示默认提醒时间')
  if (!(await reminder.getByText('晨间拉伸与喝水').isVisible())) throw new Error('未显示默认提醒名称')
  await expectCount('.alarm-card', 4, '默认提醒数量')
  // 默认月度提醒：1 号、15 号、月末
  const monthlyCard = reminder.locator('.alarm-card').filter({ hasText: '月度结算' })
  if (!(await monthlyCard.isVisible())) throw new Error('未显示默认月度提醒')
  await expectCount('.alarm-card .alarm-date', 3, '月度提醒的日期方块数量')

  // 新建
  await reminder.getByRole('button', { name: '新建' }).click()
  const dialog = page.getByRole('dialog', { name: '编辑提醒' })
  await dialog.waitFor({ state: 'visible' })
  await page.getByLabel('提醒名称').fill('验收提醒')
  await page.keyboard.press('Alt+Digit1')
  if (await selectedTitle() !== '提醒') throw new Error('弹窗内误切换页签')
  await page.getByLabel('触发时间').fill('08:15')
  await page.getByRole('button', { name: '周六' }).click()
  await page.getByRole('button', { name: '周日' }).click()
  await page.getByRole('button', { name: '保存', exact: true }).click()
  await page.waitForTimeout(200)
  if (!(await reminder.getByText('验收提醒').isVisible())) throw new Error('新建的提醒未出现')
  await expectCount('.alarm-card', 5, '新建后数量')

  // 开关
  const toggle = reminder.getByRole('checkbox', { name: '开关提醒 验收提醒' })
  await toggle.uncheck()
  await page.waitForTimeout(150)
  if (await toggle.isChecked()) throw new Error('开关未关闭')
  await expectCount('.alarm-card.is-off', 1, '停用态数量')

  // 筛选
  await reminder.getByRole('button', { name: '已关闭', exact: true }).click()
  await page.waitForTimeout(150)
  await expectCount('.alarm-card', 1, '已关闭筛选')
  await reminder.getByRole('button', { name: '全部', exact: true }).click()
  await page.waitForTimeout(150)
  await expectCount('.alarm-card', 5, '全部筛选')

  // 删除 + 撤销
  await reminder.getByRole('button', { name: '删除 验收提醒' }).click()
  await page.waitForTimeout(200)
  if (await reminder.getByText('验收提醒').count() !== 0) throw new Error('删除未生效')
  await page.getByRole('button', { name: '撤销' }).click()
  await page.waitForTimeout(200)
  if (!(await reminder.getByText('验收提醒').isVisible())) throw new Error('撤销未恢复')

  // ===== 月度周期提醒 =====
  await reminder.getByRole('button', { name: '新建' }).click()
  const monthlyDialog = page.getByRole('dialog', { name: '编辑提醒' })
  await monthlyDialog.waitFor({ state: 'visible' })
  await page.getByLabel('提醒名称').fill('月度验收')
  await page.getByLabel('触发时间').fill('09:30')

  // 切到「每月」
  await monthlyDialog.getByRole('button', { name: '每月', exact: true }).click()
  await page.waitForTimeout(150)
  if ((await monthlyDialog.locator('.month-picker').count()) !== 1) throw new Error('未显示月度日期选择器')
  await expectCount('.month-picker .month-day', 31, '月度日期格数量')

  // 未选择日期时禁用保存并提示原因
  if (!await monthlyDialog.getByRole('button', { name: '保存', exact: true }).isDisabled()) throw new Error('月度空日期可保存')
  if (!await monthlyDialog.getByText('尚未选择任何日期').isVisible()) throw new Error('缺少空日期提示')

  // 选 1 号与 15 号
  await monthlyDialog.getByRole('button', { name: '1 号', exact: true }).click()
  await monthlyDialog.getByRole('button', { name: '15 号', exact: true }).click()
  await page.waitForTimeout(150)
  if ((await monthlyDialog.locator('.month-day.is-on').count()) !== 2) throw new Error('月度多选未生效')
  // 选中 29/30/31 才会出现黄字警告，这里不应有
  if (await monthlyDialog.locator('.picker-hint.is-warn').count()) throw new Error('未选长月份日期时不应有警告')

  // 选「月末」
  await monthlyDialog.getByRole('button', { name: '每月最后一天' }).click()
  await page.waitForTimeout(150)
  if ((await monthlyDialog.locator('.month-end.is-on').count()) !== 1) throw new Error('月末未选中')

  await monthlyDialog.getByRole('button', { name: '保存', exact: true }).click()
  await page.waitForTimeout(250)
  if (!(await reminder.getByText('月度验收').isVisible())) throw new Error('月度提醒未保存')

  const monthlySaved = reminder.locator('.alarm-card').filter({ hasText: '月度验收' })
  // 回显：1、15、末 三个方块
  await expectCount('.alarm-card .alarm-date', 6, '月度日期方块总数')
  if ((await monthlySaved.locator('.alarm-date.is-end').count()) !== 1) throw new Error('月度卡片未回显「末」')
  if (!(await monthlySaved.getByText('每月 · 3 次').isVisible())) throw new Error('月度标签文案不正确')

  // 打开编辑，应回显已选的日期
  await monthlySaved.getByRole('button', { name: '编辑 月度验收' }).click()
  const editDialog = page.getByRole('dialog', { name: '编辑提醒' })
  await editDialog.waitFor({ state: 'visible' })
  await page.waitForTimeout(150)
  if ((await editDialog.locator('.month-day.is-on').count()) !== 2) throw new Error('编辑时未回显已选日期')
  if ((await editDialog.locator('.month-end.is-on').count()) !== 1) throw new Error('编辑时未回显月末')
  await editDialog.getByRole('button', { name: '关闭编辑' }).click()
  await page.waitForTimeout(150)

  // 快捷选择是叠加语义：点「每月 1 号」不应清掉 15 号
  await reminder.getByRole('button', { name: '编辑 月度验收' }).click()
  const quickDialog = page.getByRole('dialog', { name: '编辑提醒' })
  await quickDialog.waitFor({ state: 'visible' })
  await quickDialog.getByRole('button', { name: '每月中旬' }).click()
  await page.waitForTimeout(150)
  if ((await quickDialog.locator('.month-day.is-on').count()) < 2) throw new Error('快捷选择不应清空已有日期')
  await quickDialog.getByRole('button', { name: '关闭编辑' }).click()
  await page.waitForTimeout(150)

  // 清理
  await reminder.getByRole('button', { name: '删除 月度验收' }).click()
  await page.waitForTimeout(200)
  if (await reminder.getByText('月度验收').count() !== 0) throw new Error('月度提醒删除未生效')
  await expectCount('.alarm-card', 5, '删除月度提醒后的数量')

  // 搜索按钮在提醒页签禁用
  if (!(await page.getByRole('button', { name: '搜索' }).isDisabled())) throw new Error('提醒页签的搜索按钮应禁用')

  // ===== 回归：原有页签 =====
  await page.getByRole('tab', { name: '待办' }).click()
  const tags = page.getByRole('region', { name: '待办事项' })
  const entry = tags.getByRole('textbox', { name: '添加待办' })
  await entry.fill('回归待办 #试用')
  await entry.press('Enter')
  await page.waitForTimeout(200)
  if (!(await tags.locator('.todo-card').filter({ hasText: '回归待办' }).isVisible())) throw new Error('待办录入回归失败')

  await page.getByRole('tab', { name: '提示词' }).click()
  const prompt = page.getByRole('region', { name: '提示词片段' })
  const first = prompt.getByRole('button', { name: '复制 周报速写助手' })
  await first.click()
  await page.waitForTimeout(200)
  const clip = await page.evaluate(() => navigator.clipboard.readText())
  if (!clip.includes('本周完成')) throw new Error('复制回归失败')

  await page.getByRole('tab', { name: '网址' }).click()
  const bookmark = page.getByRole('region', { name: '网址收藏夹' })
  if (!(await bookmark.getByText('Microsoft Learn').isVisible())) throw new Error('网址页签回归失败')

  await page.getByRole('tab', { name: '启动' }).click()
  const launch = page.getByRole('region', { name: '本地项目启动' })
  if (!(await launch.getByText('一键启动仅在桌面版中可用').isVisible())) throw new Error('启动页签回归失败')

  await page.getByRole('tab', { name: '路径' }).click()
  const paths = page.getByRole('region', { name: '本地路径' })
  await paths.getByRole('button', { name: '新建', exact:true }).click()
  const editor = page.getByRole('dialog', { name: '路径编辑' })
  const pathInput = editor.getByLabel('本地路径')
  await pathInput.fill('https://example.org')
  await editor.getByText('保存').click()
  await editor.getByRole('alert').waitFor()
  const file = String.raw`C:\我的 项目\AGENTS.md`
  await pathInput.fill('"' + file + '"')
  await editor.getByText('保存').click()
  await paths.getByLabel('复制 AGENTS.md').click()
  await paths.getByText('已复制路径').waitFor()
  if (await page.evaluate(() => navigator.clipboard.readText()) !== file) throw new Error('路径复制失败')
  await page.reload()
  await page.getByRole('tab', { name: '路径' }).click()
  await paths.getByText(file).waitFor()
  await paths.getByLabel('编辑 AGENTS.md').click()
  await pathInput.fill('D:/项目/')
  await editor.getByText('保存').click()
  await paths.getByText('D:\\项目\\').waitFor()
  await paths.getByLabel('删除 AGENTS.md').click()
  await paths.getByText(/暂无路径/).waitFor()

  // 宽窗口仍然只显示当前页
  await page.setViewportSize({ width: 720, height: 570 })
  await page.waitForTimeout(200)
  if (await todoInput.isVisible() || !await paths.isVisible()) throw new Error('宽窗口未保持单栏')
  await page.setViewportSize({ width: 380, height: 570 })

  if (errors.length) throw new Error('页面报错: ' + errors.join(' | '))

  console.log('PASS: reminder tab CRUD/toggle/filter/undo, monthly multi-select + month-end, search disabled, and regression on existing tabs')
  await browser.close()
}

main().catch(err => { console.error('FAIL:', err.message); process.exit(1) })
