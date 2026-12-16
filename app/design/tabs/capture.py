"""先在 app 下执行 node design/tabs/offline.mjs，再运行此脚本。"""
from pathlib import Path
from playwright.sync_api import sync_playwright

root = Path(__file__).resolve().parent
with sync_playwright() as api:
    browser = api.chromium.launch(channel='msedge')
    print(browser.version)
    page = browser.new_page(viewport=dict(width=380, height=570))
    page.set_default_timeout(3000)
    errors = []
    page.on('pageerror', lambda e: errors.append(str(e)))
    page.goto((root.parents[2] / 'dist/tabs-preview.html').as_uri())
    tabs = 'todo prompt bookmark command symbols launch reminder git path'.split()

    def snap(name):
        page.mouse.move(0, 0)
        page.screenshot(path=root / (name+'.png'), animations='disabled')

    def tab(name):
        page.locator('#nav-'+name).click()

    def button(title):
        page.locator('[title="'+title+'"]').click()

    for i, name in enumerate(tabs):
        tab(name)
        if i in (2, 3, 6, 7):
            button('切换主题')
        if i == 1:
            page.get_by_text('填变量').first.click()
            page.get_by_label('角色', exact=True).fill('初次使用的用户')
            page.get_by_label('页面', exact=True).fill('提醒编辑器')
            page.locator("section:visible").evaluate("e=>e.scrollTop=0")
        snap(name)
        if name == 'reminder':
            button('编辑月度周期')
            page.get_by_role('checkbox', name='20', exact=True).check()
            snap('month')
            page.get_by_text('应用', exact=True).click()
            assert '20 号' in page.locator('.alarm').last.inner_text()
        if name == 'git':
            page.locator('.history button').first.click()
            snap('detail')
            page.keyboard.press('Escape')

    page.set_viewport_size(dict(width=800, height=620))
    tab('prompt')
    button('待办分栏')
    snap('split')
    button('待办分栏')
    page.set_viewport_size(dict(width=360, height=380))
    for theme in range(2):
        button('切换主题')
        for name in tabs:
            tab(name)
            sections = page.locator('section:visible')
            assert sections.count() == 1, name
            assert sections.evaluate('e=>e.scrollWidth<=e.clientWidth'), name
            assert page.locator('nav').evaluate('e=>e.scrollWidth<=e.clientWidth')
    tab('todo')
    page.get_by_role('checkbox').first.click()
    page.get_by_text('撤销', exact=True).click()
    page.locator('.progress strong').get_by_text('2 / 7').wait_for()
    page.keyboard.press('Alt+7')
    page.get_by_role('switch', name='设计评审').click()
    assert '16:30' in page.locator('.next').inner_text()
    tab('launch')
    page.locator('.project').nth(2).click()
    page.get_by_text('端口占用，重试').click()
    page.get_by_text('2 / 4', exact=False).wait_for()
    tab('bookmark')
    page.get_by_label('搜索', exact=True).fill('noresults')
    page.get_by_text('清除搜索和筛选').click()
    button('新建')
    page.get_by_label('标题', exact=True).fill('新条目')
    page.get_by_label('分类', exact=True).fill('测试')
    page.locator('textarea').fill('invalid')
    page.get_by_text('保存到示例列表').click()
    page.get_by_role('alert').wait_for()
    page.keyboard.press('Escape')
    assert not errors, errors
    print('PASS')
    browser.close()
