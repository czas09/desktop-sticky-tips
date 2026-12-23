"""正式入口的页签验收。仅使用隔离的页面、剪贴板和模拟原生命令。"""
import os
from datetime import datetime
import re
from pathlib import Path
from playwright.sync_api import expect, sync_playwright

URL = os.environ.get('STICKY_TIPS_TEST_URL', 'http://127.0.0.1:1420/')
TABS = '待办 提示词 网址 常用指令 字符 启动 提醒 Git 路径 用量 阅读草稿'.split()
NATIVE = r"""
window.isTauri = true
const root = 'D:/demo'
const hash = 'a'.repeat(40)
const settings = {globalHotkey:'Alt+Space',opacity:1,theme:'dark',alwaysOnTop:false,
                  autoHideAfterCopy:false,dockEdgeHide:false}
const data = {version:1, settings, prompts:[], bookmarks:[], todos:[],
  launchProjects:[{name:'项目甲',id:'alpha',directory:root,command:'npm run dev',ports:[1234,1235]}],
  git:{current:root, paths:[root], syncMinutes:0},
  symbolGroups:[{id:'custom',title:'标点',entries:[{value:'※',label:'已有内容'}]}]}
window.requests = []
window.__TAURI_INTERNALS__ = {
  transformCallback: () => 1,
  invoke: async (cmd, args) => {
    requests.push(cmd)
    switch(cmd) {
      case 'load_data': return {data:structuredClone(data),dataDir:root,uid:'test',seq:0,versions:{launchProjects:{alpha:1}}}
      case 'configure_window': return settings.globalHotkey
      case 'apply_changes': return 1
      case 'data_sequence': return 1
      case 'launch_project':
        window.lastLaunch = args
        if(requests.filter(v=>v===cmd).length===1) throw '端口占用'
        return {started:true,url:'http://localhost:1234'}
      case 'git_read':
        if(args.file) return '@@ -1 +1 @@\n-旧内容\n+新内容'
        if(args.revision) return {commit:['验收提交',':100644 100644 abc def M','页面.vue','1\t1\t页面.vue'].join('\0')}
        return {root,head:hash,trees:'',branch:'dev',main:null,changes:[],tracking:'+1 -0',more:false,
          commits:[{id:hash,title:'验收提交',parents:[],refs:'HEAD -> refs/heads/dev',author:'测试',date:'12-17'}]}
    }
  }
}
"""


def tab(page, title):
    page.get_by_role('tab', name=title, exact=True).click()


def button(scope, title):
    return scope.get_by_role('button', name=title, exact=True)


def clipboard(page):
    return page.evaluate('navigator.clipboard.readText()')


def desktop(page):
    page.add_init_script(NATIVE)
    page.goto(URL)
    tab(page, '字符')
    expect(page.get_by_role('heading', name='标点', exact=True)).to_have_count(1)
    expect(button(page, '复制 已有内容')).to_be_visible()
    tab(page, '启动')
    project = button(page, '启动并打开 项目甲')
    project.click()
    expect(page.get_by_text('端口占用', exact=False).first).to_be_visible()
    project.click()
    page.wait_for_function("requests.filter(v=>v==='launch_project').length===2")
    assert page.evaluate('lastLaunch') == {'uid':'test', 'id':'alpha', 'revision':1}
    expect(page.get_by_text('本次已打开 1 / 1')).to_be_visible()
    tab(page, 'Git')
    page.get_by_text('验收提交', exact=True).first.click()
    expect(page.get_by_role('dialog')).to_have_count(0)
    page.locator('.detail .file').click()
    expect(page.locator('.detail .diff')).to_contain_text('新内容')
    button(page, '返回泳道图').click()
    expect(page.get_by_text('验收提交', exact=True).first).to_be_visible()
    expect(page.locator('.git-history button.row').first).to_be_focused()
    assert not page.evaluate("requests.includes('git_sync_main')")


def launch_editor(page):
    tab(page, '启动')
    page.set_viewport_size({'width': 360, 'height': 380})
    button(page, '新建项目').click()
    dialog = page.get_by_role('dialog', name='新建项目')
    expect(dialog.get_by_label('项目名称')).to_be_focused()
    dialog.get_by_label('项目名称').fill('测试服务')
    dialog.get_by_label('项目目录').fill(r'D:\项目 目录')
    dialog.get_by_label('启动命令').fill('npm run dev')
    dialog.get_by_label('本地端口').fill('0')
    button(dialog, '保存').click()
    expect(dialog.get_by_role('alert')).to_be_visible()
    dialog.get_by_label('本地端口').fill('5173，5174')
    button(dialog, '保存').click()
    expect(button(page, '启动并打开 测试服务')).to_be_disabled()
    page.reload()
    tab(page, '启动')
    button(page, '编辑 测试服务').click()
    form = page.get_by_role('dialog', name='编辑项目')
    expect(form.get_by_label('本地端口')).to_have_value('5173, 5174')
    form.get_by_label('项目名称').fill('草稿')
    page.keyboard.press('Escape')
    expect(button(page, '编辑 测试服务')).to_be_focused()
    button(page, '编辑 测试服务').click()
    form.get_by_label('项目名称').fill('改名')
    button(form, '保存').click()
    button(page, '删除 改名').click()
    expect(page.get_by_text('暂无项目', exact=False)).to_be_visible()
    button(page, '撤销').click()
    page.reload()
    tab(page, '启动')
    expect(button(page, '编辑 改名')).to_be_visible()


def tab_highlight(page, theme):
    # 鼠标停在滑块经过的页签上，键盘切换到另一端，覆盖两种可能遮挡黄底的状态。
    bar = page.get_by_role('tablist')
    page.keyboard.press('Alt+Digit1')
    bar.get_by_role('tab', name='字符', exact=True).hover()
    page.keyboard.press('End')
    target = bar.get_by_role('tab', name='阅读草稿', exact=True)
    expect(target).to_be_focused()
    expect(target).to_have_attribute('aria-selected', 'true')
    highlight = bar.locator('.tab-highlight')
    expect(highlight).to_have_attribute('aria-hidden', 'true')
    expect(highlight).to_have_css('pointer-events', 'none')
    yellow = 'rgb(255, 227, 79)' if theme == 'dark' else 'rgb(247, 199, 69)'
    expect(highlight).to_have_css('background-color', yellow)
    expect(highlight).to_have_css('color', 'rgb(38, 32, 12)')
    assert bar.evaluate("""bar => {
        const focus = bar.querySelector(':focus-visible')
        if (!focus || !bar.querySelector('.tab-btn:hover')) return false
        const icons = bar.querySelectorAll('.tab-highlight svg')
        return getComputedStyle(focus, '::after').content === 'none'
            && [...bar.querySelectorAll('.tab-btn')].every((button, i) => {
                const s = getComputedStyle(button)
                const icon = button.querySelector('svg').getBoundingClientRect()
                const ink = icons[i].getBoundingClientRect()
                return icon.x === ink.x && icon.y === ink.y
                    && s.backgroundColor === 'rgba(0, 0, 0, 0)' && s.backgroundImage === 'none'
                    && s.outlineStyle === 'none' && s.borderWidth === '0px' && s.boxShadow === 'none'
            })
    }""")


def tab_menu(page):
    trigger = button(page, '全部页签')
    menu = page.get_by_role('menu', name='全部页签')
    items = menu.get_by_role('menuitemradio')
    tab(page, 'Git')
    trigger.click()
    expect(trigger).to_have_attribute('aria-expanded', 'true')
    expect(items).to_have_count(len(TABS))
    expect(items.nth(7)).to_have_attribute('aria-checked', 'true')
    expect(items.nth(7)).to_be_focused()
    expect(items.nth(7)).to_have_attribute('aria-keyshortcuts', 'Alt+8')
    expect(page.get_by_role('dialog')).to_have_count(0)
    trigger.click()
    expect(menu).to_be_hidden()
    trigger.press('ArrowDown')
    page.keyboard.press('End')
    expect(items.last).to_be_focused()
    page.keyboard.press('ArrowDown')
    expect(items.first).to_be_focused()
    page.keyboard.press('ArrowUp')
    expect(items.last).to_be_focused()
    page.keyboard.press('Escape')
    expect(trigger).to_be_focused()
    expect(trigger).to_have_attribute('aria-expanded', 'false')
    expect(page.locator('#tab-git')).to_have_attribute('aria-selected', 'true')
    trigger.press('Enter')
    page.keyboard.press('Tab')
    expect(menu).to_be_hidden()
    expect(button(page, '置顶窗口')).to_be_focused()
    trigger.click()
    button(page, '窗口透明度').click()
    expect(menu).to_be_hidden()
    expect(page.locator('.opacity-popover')).to_be_visible()
    trigger.click()
    expect(page.locator('.opacity-popover')).to_be_hidden()
    page.keyboard.press('Home')
    page.keyboard.press('Enter')
    expect(page.locator('#tab-todo')).to_be_focused()
    trigger.click()
    page.keyboard.press('Alt+Digit8')
    expect(menu).to_be_hidden()
    expect(page.locator('#tab-git')).to_be_focused()
    trigger.click()
    menu.get_by_role('menuitemradio', name='字符').click()
    expect(menu).to_be_hidden()
    expect(page.locator('#tab-symbols')).to_be_focused()


def layout(page):
    tab_menu(page)
    for theme in ['dark', 'light']:
        if theme == 'light':
            button(page, '设置').click()
            button(page, '浅色').click()
            button(page, '保存设置').click()
        expect(page.locator('html')).to_have_attribute('data-theme', theme)
        tab_highlight(page, theme)
        for width, height in [(360, 380), (380, 800), (950, 720)]:
            page.set_viewport_size(dict(width=width, height=height))
            trigger = button(page, '全部页签')
            trigger.click()
            menu = page.get_by_role('menu', name='全部页签')
            expect(menu).to_be_in_viewport(ratio=1)
            assert menu.evaluate("""el => {
                const title = el.previousElementSibling.getBoundingClientRect()
                const box = el.getBoundingClientRect()
                return box.left === title.left && box.top >= title.bottom && box.top <= title.bottom + 8
                    && el.scrollHeight <= el.clientHeight && el.scrollWidth <= el.clientWidth
            }"""), (theme, width)
            page.mouse.click(width - 8, height - 8)
            expect(menu).to_be_hidden()
            for i, name in enumerate(TABS, 1):
                if i <= 9:
                    page.keyboard.press(f'Alt+Digit{i}')
                else:
                    page.keyboard.press('ArrowRight')
                expect(page.get_by_role('tab', name=name, exact=True)).to_have_attribute('aria-selected', 'true')
                expect(page.locator('.workspace > .pane:visible')).to_have_count(1)
                if name == '字符':
                    expect(page.locator('#tab-symbols .character-mark')).to_have_css('width', '20px')
                    assert page.locator('.punctuation button span').evaluate_all(
                        'els=>els.length>0 && els.every(e=>e.scrollWidth<=e.clientWidth+1)')
                assert page.locator('.workspace > .pane:visible').evaluate(
                    'e=>e.scrollWidth<=e.clientWidth+1'), (theme, width, name)
                assert page.get_by_role('tablist').evaluate(
                    'e=>e.scrollWidth<=e.clientWidth+1'), (theme, width, name)
                if width == 360 and name in ['网址', '路径', '常用指令', '提示词']:
                    button(page, '新建').click()
                    editor = page.get_by_role('dialog')
                    expect(editor).to_be_visible()
                    assert editor.evaluate('e=>e.scrollWidth<=e.clientWidth+1'), name
                    fields = editor.locator('.field input:not([type=checkbox]), .field textarea')
                    assert fields.count() >= 3
                    assert fields.evaluate_all('''els=>els.every(el=>{
                        const s=getComputedStyle(el)
                        return s.borderStyle==='solid' && parseFloat(s.borderWidth)>=1 &&
                               s.backgroundColor!==getComputedStyle(el.closest('.drawer')).backgroundColor
                    })'''), (theme, name)
                    fields.first.focus()
                    assert fields.first.evaluate("e=>getComputedStyle(e).boxShadow!=='none'")
                    page.keyboard.press('Escape')
                    expect(editor).to_be_hidden()
    page.set_viewport_size(dict(width=380, height=760))


def symbols(page):
    tab(page, '字符')
    for label, value in [('双引号','“”'), ('直角引号','「」'), ('方头括号','【】'),
                         ('花括号','{}'), ('圆括号','（）'), ('书名号','《》'), ('方括号','[]')]:
        button(page, '复制 '+label).click()
        expect(button(page, '再次复制 '+label)).to_be_visible()
        assert clipboard(page) == value
    recent = page.get_by_role('button', name=re.compile('^再次复制 '))
    expect(recent).to_have_count(6)
    button(page, '再次复制 书名号').click()
    expect(recent.first).to_have_text('《》')
    expect(recent).to_have_count(6)
    assert clipboard(page) == '《》'
    page.evaluate("() => { navigator.clipboard.writeText=async()=>{throw new Error('模拟失败')} }")
    button(page, '复制 双引号').click()
    expect(page.get_by_text('剪贴板暂不可用', exact=False)).to_be_visible()
    expect(recent.first).to_have_text('《》')


def prompt_preview(page):
    tab(page, '提示词')
    button(page, '新建').click()
    editor = page.get_by_role('dialog')
    title = '提示词长标题' * 12
    text = '保留换行和缩进\n\n' + '  多行内容\n' * 20 + '末尾{{结论}}'
    editor.get_by_label('标题', exact=True).fill(title)
    editor.get_by_label('正文', exact=True).fill(text)
    button(editor, '保存').click()
    card = page.locator('.copy-card').filter(has_text=title)
    preview = card.locator('.snippet-body')
    lines = 'e => Math.round(e.clientHeight / parseFloat(getComputedStyle(e).lineHeight))'
    for width, height, limit in [(360, 380, 2), (380, 800, 4)]:
        page.set_viewport_size(dict(width=width, height=height))
        assert card.locator('.entry-name').evaluate(lines) == 2
        assert preview.evaluate(lines) == limit
    preview.click()
    assert clipboard(page) == text
    preview.click(modifiers=['Shift'])
    card.get_by_label('结论').fill('通过')
    preview.evaluate('e => e.scrollTop = e.scrollHeight')
    expect(preview.locator('mark')).to_be_in_viewport()
    button(card, '复制填写结果').click()
    assert clipboard(page) == text.replace('{{结论}}', '通过')
    button(card, '填变量').click()
    assert preview.evaluate(lines) == 4
    assert preview.evaluate('e => e.scrollTop') == 0


def library(page):
    editor = page.get_by_role('dialog')
    tab(page, '提示词')
    button(page, '新建').click()
    editor.get_by_label('标题', exact=True).fill('验收模板')
    body = editor.get_by_label('正文', exact=True)
    body.fill('请翻译：。再次引用{{原文}}')
    body.evaluate('e=>e.setSelectionRange(4,4)')
    editor.get_by_label('变量名', exact=True).fill('原文')
    button(editor, '插入变量').click()
    expect(body).to_have_value('请翻译：{{原文}}。再次引用{{原文}}')
    button(editor, '保存').click()
    button(page, '复制 验收模板').click(modifiers=['Shift'])
    field = page.get_by_label('原文', exact=True)
    expect(field).to_have_count(1)
    field.fill('一段\n两行')
    field.evaluate('e=>e.setSelectionRange(1,3)')
    other = page.context.new_page()
    other.bring_to_front()
    page.bring_to_front()
    other.close()
    expect(field).to_be_focused()
    assert field.evaluate('e=>[e.selectionStart,e.selectionEnd]') == [1,3]
    tab(page, '网址')
    tab(page, '提示词')
    expect(field).to_have_value('一段\n两行')
    button(page, '复制填写结果').click()
    assert clipboard(page) == '请翻译：一段\n两行。再次引用一段\n两行'
    assert not page.evaluate("localStorage['sticky-tips-preview'].includes('一段')")
    for title, label, value in [
        ('常用指令', '指令内容', 'git status\n  git diff --stat\n\ngit log -1'),
        ('路径', '本地路径', r'D:\验收\示例'),
        ('网址', '网址', 'https://example.org/qa'),
    ]:
        tab(page, title)
        button(page, '管理分类').click()
        editor.get_by_label('分类名称', exact=True).fill('验收分类')
        button(editor, '新建分类').click()
        editor.get_by_label('分类名称', exact=True).fill('验收分类')
        button(editor, '新建分类').click()
        expect(editor.get_by_role('alert')).to_be_visible()
        page.keyboard.press('Escape')
        page.reload()
        tab(page, title)
        button(page, '在验收分类新建').click()
        expect(editor.get_by_label('分类', exact=True)).to_have_value('验收分类')
        editor.get_by_label('名称', exact=True).fill('验收条目')
        editor.get_by_label(label, exact=True).fill(value)
        button(editor, '保存').click()
        entry = button(page, '复制 验收条目')
        expect(entry).to_be_visible()
        if title == '常用指令':
            button(page, '复制第 2 行').click()
            assert clipboard(page) == '  git diff --stat'
            expect(button(page, '复制第 3 行')).to_be_disabled()
            button(page, '全部').click()
            assert clipboard(page) == value
        entry.click()
        assert clipboard(page) == value
        header = page.get_by_role('button', name=re.compile('^验收分类.*1'))
        header.click()
        expect(entry).to_be_hidden()
        page.reload()
        tab(page, title)
        expect(header).to_have_attribute('aria-expanded', 'false')
        expect(entry).to_be_hidden()
        search = page.get_by_placeholder(re.compile('搜索')).filter(visible=True)
        search.fill('验收条目')
        expect(entry).to_be_visible()
        search.fill('')
        expect(entry).to_be_hidden()
        button(page, '管理分类').click()
        expect(button(editor, '删除分类 验收分类')).to_be_disabled()
        button(editor, '重命名验收分类').click()
        editor.get_by_label('分类名称', exact=True).fill('新分类')
        button(editor, '保存名称').click()
        page.keyboard.press('Escape')
        page.reload()
        tab(page, title)
        page.get_by_role('button', name=re.compile('^新分类.*1')).click()
        expect(entry).to_be_visible()


def bookmark_privacy(page):
    page.add_init_script(NATIVE + r"""
    const native = window.__TAURI_INTERNALS__.invoke
    window.lookups = []
    window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
      switch (cmd) {
        case 'browser_page': return window.currentPage ?? null
        case 'plugin:clipboard-manager|read_text':
          if (window.delayClipboard) return new Promise(resolve => { window.releaseClipboard = resolve })
          return 'https://example.org/confirm?value=demo'
        case 'page_metadata':
          lookups.push(args)
          return {title: 'remote', faviconUrl: null}
        case 'apply_changes':
          if (window.failWrite) throw '模拟保存失败'
      }
      return native(cmd, args)
    }
    """)
    page.goto(URL)
    tab(page, '网址')
    dialog = page.get_by_role('dialog', name='网址编辑')
    address = dialog.get_by_label('网址', exact=True)
    title = dialog.get_by_label('名称', exact=True)
    new = button(page, '新建')
    new.click()
    expect(address).to_have_value('https://example.org/confirm?value=demo')
    expect(title).to_have_value('')
    button(dialog, '取消').click()
    assert page.evaluate('lookups') == []

    page.evaluate('window.delayClipboard = true')
    new.click()
    page.wait_for_function('!!window.releaseClipboard')
    address.fill('https://example.org/manual')
    title.fill('手填')
    page.evaluate("releaseClipboard('https://example.org/late')")
    expect(address).to_have_value('https://example.org/manual')
    expect(title).to_have_value('手填')
    page.keyboard.press('Escape')
    page.evaluate("window.currentPage = {url:'https://example.org/local',title:'本地页面'}")
    new.click()
    expect(title).to_have_value('本地页面')
    expect(address).to_have_value('https://example.org/local')
    page.keyboard.press('Escape')
    assert page.evaluate('lookups') == []

    page.evaluate('window.currentPage = null; window.delayClipboard = false; window.failWrite = true')
    new.click()
    expect(address).to_have_value('https://example.org/confirm?value=demo')
    address.fill('https://example.org/saved')
    title.fill('保存的地址')
    button(dialog, '保存').click()
    expect(page.get_by_text('本地保存失败')).to_be_visible()
    assert page.evaluate('lookups') == []
    page.evaluate('window.failWrite = false')
    button(page, '重试').click()
    page.wait_for_function('lookups.length > 0')
    assert page.evaluate('lookups') == [{'url': 'https://example.org/saved', 'includeTitle': False}]


def reminder_short_month(page):
    page.wait_for_function("!!localStorage.getItem('sticky-tips-preview')")
    page.clock.set_fixed_time(datetime(2027, 1, 31, 21).astimezone())
    page.evaluate("""() => {
        const key = 'sticky-tips-preview'
        const data = JSON.parse(localStorage[key])
        data.reminders = [{...data.reminders[0], repeat:'monthly', monthDays:[31], monthEnd:false}]
        localStorage[key] = JSON.stringify(data)
    }""")
    page.reload()
    tab(page, '提醒')
    expect(page.locator('.next-reminder b')).to_have_text('下次提醒 · 3月31日')


if __name__ == '__main__':
    with sync_playwright() as api:
        browser = api.chromium.launch(channel=os.getenv('STICKY_TIPS_TEST_BROWSER', 'msedge'))
        print(browser.version)
        for test in (desktop, launch_editor, layout, symbols, prompt_preview, library, reminder_short_month, bookmark_privacy):
            ctx = browser.new_context(viewport={'width': 380, 'height': 740})
            page = ctx.new_page()
            page.set_default_timeout(4000)
            page.add_init_script(path=Path(__file__).with_name('clipboard.js'))
            errors = []
            page.on('pageerror', lambda e: errors.append(str(e)))
            if test not in (desktop, bookmark_privacy):
                page.goto(URL)
            test(page)
            assert not errors, errors
            print('PASS', test.__name__)
            ctx.close()
        browser.close()
