"""在 app 下启动 npm.cmd run dev -- --port 1437 后执行。"""
from pathlib import Path
from playwright.sync_api import sync_playwright

with sync_playwright() as api:
    browser = api.chromium.launch(channel="msedge")
    print(browser.version)
    page = browser.new_page(viewport={"width": 380, "height": 740}, color_scheme="dark")
    errors = []
    page.on("pageerror", lambda exc: errors.append(str(exc)))
    page.on("dialog", lambda dialog: dialog.accept())
    page.goto("http://127.0.0.1:1437/design/settings/")
    page.set_default_timeout(4000)
    page.locator(".scene").wait_for()

    def capture(name):
        page.mouse.move(0, 0)
        page.screenshot(path=Path(__file__).with_name(name + ".png"), animations="disabled")
        print(name, page.locator("main").evaluate("e=>[e.clientHeight,e.scrollHeight]"))

    def click(name):
        page.get_by_role("button", name=name, exact=True).click()

    capture("general")
    click("浅色")
    page.locator("input[type=range]").press("End")
    page.locator("input[type=range]").blur()
    capture("light")
    click("深色")
    click("页签")
    click("上移提示词")
    click("显示网址")
    assert "提示词" in page.locator(".sortable-item").first.inner_text()
    capture("tabs")
    click("保存设置")
    page.locator("input[type=range]").press("Home")
    click("MCP")
    page.get_by_role("switch").click()
    page.locator("select").first.select_option("2")
    page.locator("select").nth(1).select_option("1")
    capture("mcp")
    click("配对并授权")
    click("常规")
    click("取消")
    click("重新打开设置")
    click("MCP")
    assert page.get_by_role("button", name="更新授权").is_visible()
    click("常规")
    assert page.locator("strong").inner_text() == "100%"
    for width in (320, 380, 600):
        page.set_viewport_size({"width": width, "height": 480})
        for button in page.locator("nav button").all():
            button.click()
            assert page.locator("main").evaluate("e=>e.scrollWidth<=e.clientWidth")
            assert page.locator("footer").bounding_box()["y"] < 480
    assert not errors, errors
    browser.close()
