"""在 app 下运行 node design/reading-topics/offline.mjs 后执行。只在隔离的浏览器中测试。"""
from pathlib import Path
from playwright.sync_api import expect, sync_playwright

dist = Path(__file__).resolve().parents[3] / "dist"
with sync_playwright() as api:
    browser = api.chromium.launch(channel="msedge")
    print("Edge", browser.version)
    page = browser.new_page(viewport={"width":380, "height":800}, reduced_motion="reduce")
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.on("request", lambda r: errors.append(r.url) if not r.url.startswith("file:") else None)
    page.set_default_timeout(5000)
    page.goto((dist / "reading-topics-preview.html").as_uri())
    panel = page.locator(".topics")
    buckets = panel.locator(".bucket:not(.loose)")
    loose = panel.locator(".loose")
    cards = panel.locator(".leaves .draft-card")
    field = panel.get_by_label("草稿正文")
    title = panel.get_by_label("草稿标题")
    dialog = panel.locator("dialog[open]")

    def click(name):
        page.get_by_role("button", name=name, exact=True).click()

    def capture(name):
        page.mouse.move(1, 1)
        page.screenshot(path=dist / f"topics-{name}.png")

    def fits():
        assert panel.evaluate("""node => [node,...node.querySelectorAll(
          '.widget-body,.widget-toolbar,.pane,.line,.bucket,.topic-card,.draft-card,.writing-area,dialog[open]'
        )].every(e=> !e.clientWidth || e.scrollWidth <= e.clientWidth+1)""")

    expect(buckets).to_have_count(2)
    expect(buckets.first.locator(".draft-card")).to_have_count(2)
    expect(loose.locator(".draft-card")).to_have_count(1)
    expect(buckets.first.locator(".bucket-toggle")).to_have_attribute("aria-expanded","true")
    capture("topic")
    for w,h in [(380,800),(950,720),(360,380)]:
        page.set_viewport_size({"width":w,"height":h})
        if w == 950:
            click("切换预览宽度")
        for theme in ("dark","light"):
            fits()
            if w == 380 and theme=="light":
                capture("light")
            buckets.first.locator(".draft-card").first.click()
            expect(field).to_be_focused()
            expect(panel.locator(".owner")).to_contain_text("Codex")
            fits()
            if w == 380 and theme=="dark":
                capture("attached")
            if w == 360:
                capture(f"small-{theme}")
            click("小贴士唤回与焦点恢复")
            click("切换主题")
    page.set_viewport_size({"width":380,"height":800})
    click("全部主题")
    capture("all")
    click("新建主题")
    expect(dialog.get_by_text("创建主题")).to_be_disabled()
    dialog.get_by_label("主题名称").fill("输入法测试")
    click("创建主题")
    expect(buckets).to_have_count(0)
    expect(panel.locator(".blank")).to_be_visible()
    capture("empty")
    click("新建草稿")
    expect(dialog).to_have_count(0)
    expect(field).to_be_focused()
    expect(panel.locator(".owner")).to_contain_text("尚未关联任何会话")
    expect(panel.locator(".save-state")).to_contain_text("已自动保存")
    capture("new")
    title.fill("组合输入的边界")
    text = "拼音候选框还在时不要切页。\n\n" + "    保留空格和段落。" * 5000
    field.fill(text, timeout=25000)
    field.evaluate("el=>{ el.setSelectionRange(200,221); el.scrollTop=1020 }")
    page.wait_for_timeout(380)

    def restored():
        expect(field).to_be_focused()
        page.evaluate("() => new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>requestAnimationFrame(()=>r()))))")
        assert field.input_value() == text
        pos = field.evaluate("e=>[e.selectionStart,e.selectionEnd,e.scrollTop]")
        assert pos == [200,221,1020], pos

    page.reload()
    restored()
    click("输入法测试")
    expect(buckets).to_have_count(0)
    expect(loose.locator(".draft-card")).to_have_count(1)
    click("添加会话")
    expect(dialog.get_by_text("添加",exact=True)).to_be_disabled()
    dialog.get_by_label("会话 ID").fill("sample-1")
    dialog.get_by_label("会话名称（选填）").fill("候选框按键行为")
    click("添加")
    expect(loose.locator(".draft-card")).to_have_count(1)
    expect(buckets.first.locator(".draft-card")).to_have_count(0)
    click("添加会话")
    dialog.get_by_label("会话 ID").fill("sample-1")
    expect(dialog.get_by_role("alert")).to_be_visible()
    click("取消")
    loose.locator(".draft-card").click()
    restored()
    click("关联会话")
    dialog.get_by_text("候选框按键行为").click()
    restored()
    click("更换会话")
    click("添加并关联新会话")
    click("Antigravity")
    dialog.get_by_label("会话 ID").fill("sample-2")
    click("添加并关联")
    expect(panel.locator(".owner")).to_contain_text("Antigravity")
    restored()
    page.keyboard.press("Alt+Space")
    expect(panel).to_be_hidden()
    page.keyboard.press("Alt+Space")
    restored()
    page.locator("#tab-todo").click()
    page.locator("#tab-reading").click()
    restored()
    click("更换会话")
    click("不关联会话")
    restored()
    click("输入法测试")
    expect(loose.locator(".draft-card")).to_have_count(1)
    click("在会话下新建草稿 候选框按键行为")
    expect(panel.locator(".owner")).to_contain_text("Codex")
    field.fill("第一篇")
    click("输入法测试")
    click("在会话下新建草稿 候选框按键行为")
    field.fill("第二篇")
    click("输入法测试")
    expect(buckets.first.locator(".draft-card")).to_have_count(2)
    expect(cards).to_have_count(3)
    expect(panel.locator(".crumbs")).to_contain_text("2 个会话 · 3 篇草稿")
    click("全部主题")
    panel.get_by_label("搜索主题和草稿").fill("组合输入的边界")
    expect(panel.locator(".topic-card")).to_have_count(1)
    panel.locator(".topic-card").click()
    loose.locator(".draft-card").click()
    click("关联会话")
    capture("move")
    assert not errors, errors
    browser.close()
    print("OK")
