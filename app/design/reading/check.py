"""在 app 目录运行 node design/reading/offline.mjs 后执行。用独立 Edge 上下文，不读取真实草稿。"""
from pathlib import Path
from playwright.sync_api import expect, sync_playwright

dist = Path(__file__).resolve().parents[3] / "dist"
url = (dist / "reading-preview.html").as_uri()
with sync_playwright() as api:
    browser = api.chromium.launch(channel="msedge")
    print("Edge", browser.version)
    context = browser.new_context(viewport={"width": 380, "height": 800}, reduced_motion="reduce")
    errors = []
    context.on("request", lambda r: errors.append(r.url) if not r.url.startswith("file:") else None)
    context.add_init_script("""Object.defineProperty(navigator, 'clipboard', {
      value: {writeText: async text => window.lastCopy = text}
    })""")
    context.set_default_timeout(3500)

    def open_preview():
        page = context.new_page()
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.goto(url)
        panel = page.locator(".reading")
        return (page, panel, panel.locator(".draft-card"), panel.locator("textarea"),
                panel.get_by_label("会话 ID", exact=True), panel.locator(".summary").filter(has=page.locator("code")), panel.get_by_label("搜索草稿"))

    page, panel, cards, field, session, headers, search = open_preview()

    def button(name):
        return page.get_by_role("button", name=name, exact=True)

    def capture(name):
        page.mouse.move(1, 1)
        page.screenshot(path=dist / f"reading-{name}.png")

    def fits():
        assert page.evaluate("""() => [...document.querySelectorAll(
          'body,.preview,.workspace,.reading,.reading .widget-toolbar,.reading .widget-body,.draft-card,.sessions,.session-head'
        )].every(el => el.scrollWidth <= el.clientWidth + 1 &&
          (el.matches('.widget-body,.sessions') || el.scrollHeight <= el.clientHeight + 1))""")

    expect(cards).to_have_count(4)
    capture("list")
    button("新建").click()
    expect(page.get_by_role("dialog")).to_have_count(0)
    expect(field).to_be_focused()
    expect(panel.locator(".save-state")).to_contain_text("已自动保存")
    capture("new")
    button("编辑分组和标签").click()
    button("删除草稿").click()
    page.reload()
    expect(cards).to_have_count(4)
    for w, h in [(380, 800), (950, 720), (360, 380)]:
        page.set_viewport_size({"width": w, "height": h})
        if w == 950:
            button("切换预览宽度").click()
        for theme in ("dark", "light"):
            expect(page.locator("html")).to_have_attribute("data-theme", theme)
            fits()
            cards.first.click()
            expect(headers.first).to_have_attribute("aria-expanded", "true")
            expect(field).to_be_focused()
            fits()
            capture(f"{w}-{theme}")
            headers.nth(1).click()
            expect(field).to_have_attribute("aria-label", "Antigravity 正文")
            fits()
            headers.nth(1).click()
            expect(field).to_have_count(0)
            button("返回草稿列表").click()
            button("切换主题").click()

    page.set_viewport_size({"width": 380, "height": 800})
    button("在源码阅读新建").click()
    expect(field).to_be_focused()
    expect(button("编辑分组和标签")).to_contain_text("源码阅读")
    field.fill("保留这段笔记")
    button("关联会话").click()
    expect(button("添加会话")).to_be_disabled()
    page.locator("dialog[open]").get_by_text("Antigravity").click()
    session.fill("  example-001  ")
    page.keyboard.press("Enter")
    expect(field).to_be_focused()
    panel.get_by_label("标题", exact=True).fill("长文测试")
    button("编辑分组和标签").click()
    panel.get_by_label("分组", exact=True).fill("阅读笔记")
    panel.get_by_label("标签", exact=True).fill("回归，流程")
    button("完成").click()
    field.fill("第一段\n\n    保留缩进")
    button("关联会话").click()
    session.fill("example-002")
    button("添加会话").click()
    expect(field).to_be_focused()
    expect(field).to_have_value("")
    long_text = ("这是一段需要核对的文字" * 12 + "\n") * 500
    field.fill(long_text, timeout=20000)
    field.evaluate("""el => { el.setSelectionRange(612, 639); el.scrollTop = 1040 }""")
    page.wait_for_timeout(400)

    def restored():
        expect(field).to_be_focused()
        assert field.input_value() == long_text
        page.evaluate("() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(() => done()))))")
        pos = field.evaluate("el => [el.selectionStart,el.selectionEnd,el.scrollTop]")
        assert pos == [612, 639, 1040], pos

    restored()
    page.keyboard.press("Alt+Space")
    expect(panel).to_be_hidden()
    page.keyboard.press("Alt+Space")
    restored()
    button("收起到小窗").click()
    button("展开桌面小贴士").click()
    restored()
    page.keyboard.press("Escape")
    button("展开桌面小贴士").click()
    restored()
    page.locator("#tab-todo").click()
    page.locator("#tab-reading").click()
    restored()
    page.reload()
    restored()
    page.close()
    page, panel, cards, field, session, headers, search = open_preview()
    restored()
    headers.first.click()
    expect(field).to_have_value("第一段\n\n    保留缩进")
    headers.nth(1).click()
    restored()
    button("复制会话 ID").nth(1).click()
    assert page.evaluate("window.lastCopy") == "example-002"
    button("关联会话").click()
    session.fill("example-002")
    expect(button("添加会话")).to_be_disabled()
    page.keyboard.press("Escape")
    button("返回草稿列表").click()
    for word in ["保留这段笔记", "长文测试", "阅读笔记", "流程", "example-002", "保留缩进"]:
        search.fill(word)
        expect(cards).to_have_count(1)
    search.fill("没有这种内容")
    button("清除筛选").click()
    expect(cards).to_have_count(5)
    cards.first.click()
    expect(field).to_have_value("第一段\n\n    保留缩进")
    button("编辑关联会话").nth(1).click()
    button("移除会话").click()
    expect(headers).to_have_count(1)
    button("撤销").click()
    expect(headers).to_have_count(2)
    button("编辑分组和标签").click()
    button("删除草稿").click()
    expect(cards).to_have_count(4)
    button("撤销").click()
    expect(cards).to_have_count(5)
    cards.first.click()
    page.evaluate("() => { window.write = Storage.prototype.setItem; Storage.prototype.setItem = () => { throw Error() } }")
    field.fill("模拟保存失败")
    expect(panel.get_by_role("alert")).to_contain_text("本地保存失败")
    page.evaluate("() => { Storage.prototype.setItem = window.write }")
    button("重试").click()
    page.reload()
    expect(field).to_have_value("模拟保存失败")
    assert not errors, errors
    browser.close()
    print("OK")
