"""先在 app 下运行 node design/disk/offline.mjs。只测试离线原型，截图写入 dist。"""
from pathlib import Path
from playwright.sync_api import expect, sync_playwright

dist = Path(__file__).resolve().parents[3] / "dist"
with sync_playwright() as api:
    browser = api.chromium.launch(channel="msedge")
    print("Edge", browser.version)
    page = browser.new_page(viewport={"width": 380, "height": 800}, reduced_motion="reduce")
    page.set_default_timeout(3500)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.on("request", lambda r: errors.append(r.url) if not r.url.startswith("file:") else None)
    page.add_init_script("""Object.defineProperty(navigator, 'clipboard', {
      value: {writeText: async text => window.lastCopy = text}
    })""")
    page.clock.install()
    page.goto((dist / "disk-preview.html").as_uri())
    disk = page.locator(".disk")
    rows = disk.locator(".disk-row")
    status = disk.locator(".last")
    picker = page.locator("dialog[open] .panel-option")
    scope = page.get_by_role("button", name="选择扫描范围")

    def click(name):
        page.get_by_role("button", name=name, exact=True).click()

    def capture(name):
        page.mouse.move(1, 1)
        page.screenshot(path=dist / f"disk-{name}.png")

    def fits():
        assert page.evaluate("""() => [...document.querySelectorAll(
          'body,.preview,.workspace,.disk,.disk .widget-toolbar,.disk .widget-body,.disk-row'
        )].every(el => el.scrollWidth <= el.clientWidth+1 &&
          (el.matches('.widget-body') || el.scrollHeight <= el.clientHeight+1))""")

    expect(rows).to_have_count(7)
    expect(status).to_contain_text("昨天")
    expect(disk.locator(".donut-slice")).to_have_count(8)
    capture("overview")
    # 验证扇形图与列表联动、含可用切换及点击中心圆返回
    disk.get_by_label("含可用").uncheck()
    expect(disk.locator(".donut-slice")).to_have_count(7)
    disk.get_by_label("含可用").check()
    expect(disk.locator(".donut-slice")).to_have_count(8)
    disk.locator(".donut-slice").first.hover()
    expect(disk.locator(".chart-hint")).to_contain_text("视频素材")
    disk.locator(".donut-slice").first.click()
    expect(disk.locator(".path")).to_have_text("D:\\视频素材\\")
    disk.locator(".donut-center").click()
    expect(disk.locator(".path")).to_have_text("D:\\")

    # 验证深层目录按需补扫
    rows.nth(1).click()  # workspace
    expect(disk.locator(".path")).to_have_text("D:\\workspace\\")
    rows.nth(1).click()  # 桌面工具
    expect(disk.locator(".path")).to_have_text("D:\\workspace\\桌面工具\\")
    disk.get_by_role("button", name="build-target").click()
    expect(disk.get_by_role("button", name="扫描此目录")).to_be_visible()
    click("扫描此目录")
    page.clock.run_for(1200)
    expect(disk.locator(".donut-slice")).to_have_count(2)
    expect(rows).to_have_count(2)
    page.keyboard.press("Escape")
    page.keyboard.press("Escape")
    page.keyboard.press("Escape")
    expect(disk.locator(".path")).to_have_text("D:\\")
    for w, h in [(380, 800), (950, 720), (360, 380)]:
        page.set_viewport_size({"width": w, "height": h})
        if w == 950:
            click("切换预览宽度")
        expect(page.locator("main")).to_have_css("width", f"{w}px")
        expect(page.locator("main")).to_have_css("height", f"{h}px")
        for theme in ("dark", "light"):
            expect(page.locator("html")).to_have_attribute("data-theme", theme)
            fits()
            rows.first.click()
            expect(disk.locator(".path")).to_have_text("D:\\视频素材\\")
            click("大文件")
            fits()
            if w == 380 and theme == "light":
                page.clock.run_for(3100)
                capture("files")
            rows.first.click()
            click("复制路径")
            assert page.evaluate("window.lastCopy") == "D:\\视频素材\\旅行纪录片\\海岸线 · 4K 原片.mov"
            page.keyboard.press("Escape")
            expect(rows.first).to_be_focused()
            click("切换主题")
        if w == 950:
            click("切换预览宽度")
    rows.last.click()
    click("大文件")
    page.get_by_label("最小文件大小").select_option("10")
    click("改为 ≥ 1 GB")
    expect(rows).to_have_count(1)
    click("返回上一级")
    expect(rows.last).to_be_focused()
    assert disk.locator(".widget-body").evaluate("el=>el.scrollTop") > 0

    # 离开、收起或隐藏都停止。旧结果在新任务完成前不能被覆盖。
    click("重新扫描")
    expect(scope).to_be_disabled()
    click("收起到小窗")
    click("展开桌面小贴士")
    expect(status).to_contain_text("已停止")
    click("重新扫描")
    page.evaluate("""() => {
      Object.defineProperty(document,'hidden',{value:true,configurable:true})
      document.dispatchEvent(new Event('visibilitychange'))
      delete document.hidden
    }""")
    expect(status).to_contain_text("昨天")
    click("重新扫描")
    page.keyboard.press("Alt+1")
    expect(disk).to_be_hidden()
    page.keyboard.press("ArrowLeft")
    expect(status).to_contain_text("已停止")
    expect(rows).to_have_count(7)
    for _ in range(10):
        page.keyboard.press("ArrowRight")
        expect(page.locator(".tab-btn[aria-selected=true]")).to_be_focused()
        expect(page.locator(".workspace > :visible")).to_have_count(1)
    expect(disk).to_be_visible()

    page.set_viewport_size({"width": 380, "height": 800})
    scope.click()
    picker.nth(1).click()
    expect(status).to_contain_text("尚未扫描")
    click("开始扫描")
    click("停止扫描")
    expect(rows).to_have_count(0)
    click("开始扫描")
    page.clock.run_for(2000)
    capture("scanning")
    page.get_by_role("checkbox").check()
    page.locator("#tab-todo").click()
    expect(page.get_by_text("本次磁盘扫描中 · 返回查看")).to_be_visible()
    page.clock.run_for(12500)
    page.locator("#tab-disk").click()
    expect(status).to_contain_text("今天")
    click("统计说明")
    expect(page.locator("dialog[open]")).to_contain_text("跳过了 17 个")
    page.keyboard.press("Escape")
    click("重新扫描")
    expect(page.get_by_role("checkbox")).not_to_be_checked()
    click("停止扫描")
    scope.click()
    picker.nth(2).click()
    click("开始扫描")
    page.clock.run_for(12500)
    expect(disk.locator(".path")).to_have_text("D:\\下载\\")
    expect(rows).to_have_count(4)
    assert not errors, errors
    browser.close()
    print("OK")
