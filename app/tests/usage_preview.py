"""用 Edge 验证两份离线预览。传入 --capture 时更新指引中的三张用量插图。"""
from pathlib import Path
import sys

from playwright.sync_api import expect, sync_playwright

APP = Path(__file__).resolve().parents[1]
DEMO = APP.parent / "demo"
expect.set_options(timeout=4000)


def button(frame, name):
    return frame.get_by_role("button", name=name, exact=True)


def check_layout(frame):
    assert frame.locator("body").evaluate("""body => {
        const boxes = [body, ...body.querySelectorAll('.tab-group,.usage-panel,.widget-toolbar,.widget-body,.sheet,.row')]
        // 折纸背景的伪元素有意超出容器，只检查真实内容。
        const bills = [...body.querySelectorAll('.bill > div')]
        return boxes.every(el => !el.clientWidth || el.scrollWidth <= el.clientWidth + 1)
            && bills.every(el => el.getBoundingClientRect().right <= el.parentElement.getBoundingClientRect().right)
    }""")


def capture(page, name):
    if "--capture" in sys.argv:
        page.mouse.move(0, 0)
        page.locator("iframe").screenshot(path=APP / "design" / "guide" / (name + ".png"), animations="disabled")


def exercise(page):
    page.set_default_timeout(4500)
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    frame = page.frame_locator("iframe")
    page.goto((DEMO / "preview.html").as_uri())
    tabs = frame.get_by_role("tab")
    expect(tabs).to_have_count(11)
    expect(tabs.last).to_have_attribute("aria-label", "阅读草稿")
    assert tabs.last.get_attribute("aria-keyshortcuts") is None
    tabs.nth(9).click()
    expect(tabs.nth(9)).to_have_attribute("aria-label", "用量")
    assert tabs.nth(9).get_attribute("aria-keyshortcuts") is None
    expect(frame.locator(".start")).to_contain_text("尚未读取用量")
    button(frame, "刷新用量").click()
    expect(frame.locator(".bill").first).to_contain_text("$1.722")
    expect(tabs.nth(8)).to_have_attribute("aria-keyshortcuts", "Alt+9")

    page.goto((DEMO / "usage-preview.html").as_uri())
    expect(tabs).to_have_count(11)
    usage = frame.get_by_role("tab", name="用量")
    expect(usage).to_have_attribute("aria-selected", "true")
    assert usage.get_attribute("aria-keyshortcuts") is None
    button(frame, "全部页签").click()
    expect(frame.get_by_role("menuitemradio", name="用量", checked=True)).to_be_visible()
    page.keyboard.press("Escape")
    expect(frame.locator(".start")).to_contain_text("尚未读取用量")
    check_layout(frame)
    capture(page, "usage-start")
    button(frame, "刷新用量").click()
    rows = frame.locator(".session")
    groups = frame.locator(".distribution")
    summary = frame.locator(".bill").first
    token_button = button(frame, "Token 构成")
    expect(summary).to_contain_text("$1.722")
    expect(summary).to_contain_text("584,000 Token")
    expect(summary).to_contain_text("78.9%")
    expect(rows).to_have_count(2)
    expect(frame.locator("#token-detail")).to_contain_text("450,000")
    expect(button(frame, "刷新用量").locator("svg path").nth(1)).to_be_attached()
    capture(page, "usage-overview")

    for theme in ["深色", "浅色"]:
        if theme == "浅色":
            button(frame, "设置").click()
            button(frame, theme).click()
            button(frame, "保存设置").click()
        for size in ("360", "950", "380"):
            page.select_option("#size", size)
            expect(token_button).to_have_attribute("aria-expanded", "false" if size == "360" else "true")
            check_layout(frame)
            if size == "360":
                expect(frame.locator(".hit .ring")).to_be_hidden()
                groups.first.click()
                expect(rows).to_have_count(1)
                expect(rows.first).to_be_in_viewport()
                button(frame, "清除筛选 Codex").click()
                expect(groups.first).to_be_focused()
            rows.first.click()
            expect(button(frame, "返回")).to_be_focused()
            expect(frame.locator(".call-head")).to_have_count(2)
            expect(frame.locator(".call-head").last).to_contain_text("$1.120")
            check_layout(frame)
            if theme == "浅色" and size == "380":
                capture(page, "usage-detail")
            button(frame, "计价说明").click()
            page.keyboard.press("Escape")
            expect(button(frame, "计价说明")).to_be_focused()
            page.keyboard.press("Escape")
            expect(rows.first).to_be_focused()

    token_button.click()
    button(frame, "模型").click()
    groups.filter(has_text="Gemini 4 Neon").click()
    expect(rows).to_have_count(1)
    expect(rows.first).to_contain_text("$0.147")
    expect(summary).to_contain_text("$1.722")
    rows.first.click()
    expect(frame.locator(".call-head")).to_have_count(1)
    button(frame, "返回").click()
    button(frame, "近 7 天").click()
    expect(rows).to_have_count(11)
    frame.get_by_label("会话排序").select_option(label="费用最高")
    expect(rows.first).to_contain_text("A01")
    expect(rows.nth(1)).to_contain_text("A04")
    listing = frame.locator(".usage-panel .widget-body").first
    rows.last.scroll_into_view_if_needed()
    before = listing.evaluate("el => el.scrollTop")
    assert before > 0
    rows.last.press("Enter")
    button(frame, "返回").press("Alt+Digit9")
    expect(frame.locator("#tab-path")).to_have_attribute("aria-selected", "true")
    page.keyboard.press("End")
    expect(frame.locator("#tab-reading")).to_have_attribute("aria-selected", "true")
    page.keyboard.press("ArrowLeft")
    expect(button(frame, "返回")).to_be_visible()
    button(frame, "最小化到桌面小窗").click()
    frame.locator(".compact-restore").click()
    button(frame, "返回").click()
    expect(rows.last).to_be_focused()
    assert abs(before - listing.evaluate("el => el.scrollTop")) <= 1
    expect(token_button).to_have_attribute("aria-expanded", "false")

    button(frame, "近 30 天").click()
    expect(rows).to_have_count(12)
    button(frame, "全部").click()
    expect(rows).to_have_count(13)
    button(frame, "今天").click()
    page.select_option("#scene", "partial")
    expect(summary).to_contain_text("已估算部分")
    expect(rows.filter(has_text="未定价")).to_have_count(1)
    page.select_option("#scene", "empty")
    expect(frame.locator(".empty-state:visible")).to_contain_text("暂无本机会话")
    page.select_option("#scene", "failed")
    expect(frame.get_by_role("alert")).to_contain_text("保留上次结果")
    button(frame, "刷新").click()
    expect(page.locator("#scene")).to_have_value("normal")
    expect(frame.get_by_role("alert")).to_have_count(0)
    page.emulate_media(reduced_motion="reduce")
    button(frame, "设置").click()
    button(frame, "页签").click()
    button(frame, "上移用量").click()
    button(frame, "保存设置").click()
    expect(usage).to_have_attribute("aria-keyshortcuts", "Alt+9")
    assert frame.locator("#tab-path").get_attribute("aria-keyshortcuts") is None
    assert not errors, errors


with sync_playwright() as api:
    browser = api.chromium.launch(channel="msedge")
    exercise(browser.new_page(viewport={"width": 1100, "height": 886}, locale="zh-CN"))
    print("Edge", browser.version, "usage preview OK")
    browser.close()
