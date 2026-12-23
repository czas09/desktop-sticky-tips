"""在 Edge 中试用待办原型。--capture 同步更新设计指引的插图。"""
from pathlib import Path
import sys

from playwright.sync_api import expect, sync_playwright

APP = Path(__file__).resolve().parents[1]
DEMO = APP.parent / 'demo'
expect.set_options(timeout=4000)


def exercise(page):
    page.set_default_timeout(4500)
    errors = []
    page.on('pageerror', lambda error: errors.append(str(error)))
    frame = page.frame_locator('iframe')

    def button(name):
        return frame.get_by_role('button', name=name, exact=True)

    def check(name):
        return frame.get_by_role('checkbox', name=name, exact=True)

    def capture(name):
        if '--capture' in sys.argv:
            page.mouse.move(0, 0)
            page.locator('iframe').screenshot(path=APP / 'design' / 'guide' / (name + '.png'), animations='disabled',
                                              scale='device' if 'options' in name else 'css')

    def layout():
        assert frame.locator('.pane.tasks').evaluate("""pane => {
          const boxes = [pane, ...pane.querySelectorAll('.widget-toolbar,.widget-body,.todo-card,.steps,.step,.category,dialog[open]')]
          return boxes.every(el => el.scrollWidth <= el.clientWidth + 1)
        }""")

    page.goto((DEMO / 'preview.html').as_uri())
    expect(frame.get_by_role('tab')).to_have_count(11)
    expect(frame.locator('.tasks .progress')).to_contain_text('清单进度')
    expect(button('管理分组')).to_have_count(0)
    page.goto((DEMO / 'todo-preview.html').as_uri())
    gallery = frame.locator('.comparison')
    expect(page.locator('nav a[aria-current]')).to_have_text('A')
    expect(frame.locator('.pane.tasks .steps').first).to_be_visible()
    page.locator('nav a[href="#all"]').click()
    expect(gallery).to_be_visible()
    expect(gallery.locator('article')).to_have_count(5)
    page.set_viewport_size({'width': 1200, 'height': 730})
    capture('todo-options')
    for code in 'ABCDE':
        card = gallery.locator(f'[data-style="{code}"]')
        expect(card.locator('.step')).to_have_count(1 if code == 'C' else 3)
        card.get_by_role('checkbox', name='完成 标注交互稿改动').click()
        expect(card.locator('.step-count')).to_contain_text('2/3')
        if code == 'C':
            expect(card.get_by_text('发出评审邀请')).to_be_visible()
            card.get_by_role('button', name='上一项').click()
            expect(card.get_by_text('标注交互稿改动')).to_be_visible()
        card.get_by_role('button', name='添加子待办').click()
        child = card.get_by_label('子待办内容')
        assert card.locator('.compose').evaluate('form => form.clientWidth >= 250 && form.clientHeight < 50')
        child.fill('预订会议室')
        child.press('Enter')
        child.press('Escape')
        expect(card.locator('.step-count')).to_contain_text('2/4')
    button('重置示例').click()
    page.locator('#theme').click()
    expect(frame.locator('html')).to_have_attribute('data-theme', 'light')
    capture('todo-options-light')
    page.locator('#theme').click()
    page.set_viewport_size({'width': 1100, 'height': 886})
    gallery.locator('a').first.click()
    expect(gallery).to_be_hidden()
    progress = frame.locator('.tasks .progress strong')
    expect(progress).to_have_text('2 / 6')
    expect(check('完成 准备新版评审')).to_have_js_property('indeterminate', True)
    capture('todo-groups')
    for theme in ['深色', '浅色']:
        if theme == '浅色':
            button('设置').click()
            button(theme).click()
            button('保存设置').click()
        for size in ['360', '950', '380']:
            page.select_option('#size', size)
            for code in 'BCDEA':
                page.locator(f'nav a[href="#{code}"]').click()
                expect(frame.locator('.pane.tasks .task-row').first).to_have_attribute('data-style', code)
                layout()
            steps = frame.locator('.pane.tasks .steps').first
            expect(steps.locator('.step')).to_have_count(3)
            expect(steps).to_have_css('border-top-width', '1px')
            expect(steps).to_have_css('border-radius', '9px')
            assert steps.evaluate('el => getComputedStyle(el).backgroundColor !== "rgba(0, 0, 0, 0)"')
            button('管理分组').click()
            expect(frame.get_by_label('分组名称')).to_be_focused()
            layout()
            page.keyboard.press('Escape')
            expect(button('管理分组')).to_be_focused()

    button('添加子待办').click()
    child = frame.get_by_label('子待办内容')
    child.fill('预订会议室')
    page.locator('nav a[href="#D"]').click()
    expect(child).to_have_value('预订会议室')
    page.locator('nav a[href="#A"]').click()
    expect(child).to_have_value('预订会议室')
    capture('todo-subtask')
    frame.get_by_role('tab', name='提示词').click()
    frame.get_by_role('tab', name='待办').click()
    expect(child).to_have_value('预订会议室')
    child.press('Enter')
    expect(child).to_be_focused()
    child.fill('确认参会人')
    child.press('Enter')
    child.press('Escape')
    expect(button('准备新版评审，子待办已完成 1/5')).to_be_visible()
    check('完成 准备新版评审').click()
    expect(progress).to_have_text('3 / 6')
    expect(button('已完成 · 3')).to_be_visible()
    button('撤销').click()
    expect(check('恢复 整理用户反馈')).to_be_checked()
    expect(check('完成 预订会议室')).not_to_be_checked()
    expect(progress).to_have_text('2 / 6')

    button('产品迭代 · 2').click()
    button('搜索').click()
    search = frame.get_by_label('搜索待办', exact=True)
    search.fill('预订会议室')
    expect(check('完成 预订会议室')).to_be_visible()
    search.fill('不存在的子待办')
    expect(button('清除筛选')).to_be_visible()
    search.press('Escape')
    expect(button('产品迭代 · 2')).to_have_attribute('aria-expanded', 'false')
    button('产品迭代 · 2').click()
    button('管理分组').click()
    group = frame.get_by_label('分组名称')
    group.fill(' 产品迭代 ')
    group.press('Enter')
    expect(frame.get_by_role('alert')).to_contain_text('同名')
    group.fill('阅读')
    group.press('Enter')
    entry = frame.get_by_label('添加待办', exact=True)
    expect(entry).to_be_focused()
    expect(frame.get_by_label('新待办分组')).to_have_value('阅读')
    entry.fill('整理书单 #今天')
    entry.press('Enter')
    expect(button('阅读 · 1')).to_be_visible()
    button('为 整理书单 添加子待办').click()
    child.fill('借书')
    child.press('Enter')
    child.press('Escape')
    frame.get_by_text('借书', exact=True).press('Enter')
    frame.get_by_label('编辑子待办').fill('去图书馆借书')
    page.keyboard.press('Enter')
    check('完成 去图书馆借书').click()
    expect(progress).to_have_text('3 / 7')
    expect(button('已完成 · 3')).to_be_visible()
    button('撤销').click()
    expect(check('完成 去图书馆借书')).not_to_be_checked()
    button('更多操作 整理书单').click()
    button('周末出行').click()
    expect(button('周末出行 · 2')).to_be_visible()
    expect(check('完成 去图书馆借书')).to_be_visible()
    button('撤销').click()
    expect(button('阅读 · 1')).to_be_visible()
    button('管理分组').click()
    expect(button('删除分组 阅读')).to_be_disabled()
    button('重命名 阅读').click()
    group.fill('假期阅读')
    group.press('Enter')
    expect(button('假期阅读 · 1')).to_be_visible()
    page.emulate_media(reduced_motion='reduce')
    page.select_option('#size', '360')
    button('添加到 假期阅读').click()
    entry.fill('A' * 250)
    entry.press('Enter')
    layout()
    button('已完成 · 2').click()
    button('清空已完成').click()
    expect(progress).to_have_text('0 / 6')
    button('撤销').click()
    expect(progress).to_have_text('2 / 8')
    page.reload()
    expect(progress).to_have_text('2 / 6')
    expect(button('假期阅读 · 2')).to_have_count(0)
    assert not errors, errors


with sync_playwright() as api:
    browser = api.chromium.launch(channel='msedge')
    exercise(browser.new_page(viewport={'width': 1100, 'height': 886}, device_scale_factor=2, locale='zh-CN'))
    print('Edge', browser.version, 'todo preview OK')
    browser.close()
