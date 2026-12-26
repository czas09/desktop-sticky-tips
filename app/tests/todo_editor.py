"""在隔离的 Edge 中验证正式版待办。--capture 更新指引中的新建框和清单插图。"""
import sys
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

APP = Path(__file__).resolve().parents[1]


def button(scope, name):
    return scope.get_by_role("button", name=name, exact=True)


def capture(page, name):
    if "--capture" in sys.argv:
        page.mouse.move(0, 0)
        page.locator("iframe").screenshot(path=APP / "design" / "guide" / f"{name}.png", animations="disabled")


def exercise(page, panel):
    create = button(panel, "＋ 规则")
    dialog = panel.get_by_role("dialog")
    title = dialog.get_by_label("标题", exact=True)
    tag = dialog.get_by_role("textbox", name="标签")
    save = button(dialog, "保存")
    create.click()
    expect(title).to_be_focused()
    expect(dialog.get_by_label("无颜色")).to_be_checked()
    button(dialog, "#今天").press("Space")
    expect(button(dialog, "#今天")).to_be_focused()
    page.keyboard.press("Escape")
    expect(create).to_be_focused()
    create.click()
    expect(button(dialog, "#今天")).to_have_attribute("aria-pressed", "false")
    title.fill("准备产品评审")
    dialog.get_by_label("紧急").press("ArrowRight")
    expect(dialog.get_by_label("重要")).to_be_checked()
    button(dialog, "#工作").click()
    tag.fill("＃评审")
    tag.dispatch_event("keydown", {"key": "Enter", "isComposing": True})
    expect(tag).to_have_value("＃评审")
    tag.press("Enter")
    tag.fill(" #评审 ")
    button(dialog, "添加").click()
    expect(button(dialog, "#评审")).to_have_attribute("aria-pressed", "true")
    expect(tag).to_be_focused()
    dialog.get_by_label("备注").fill("整理原型和本周收到的反馈")
    dialog.get_by_label("备注").blur()
    capture(page, "todo-editor")
    save.press("Tab")
    expect(button(dialog, "关闭编辑")).to_be_focused()
    page.keyboard.press("Shift+Tab")
    expect(save).to_be_focused()
    save.click()
    expect(create).to_be_focused()
    card = panel.locator(".todo-card").filter(has_text="准备产品评审")
    expect(card).to_have_attribute("data-color", "amber")
    expect(card.locator(".tag-chip")).to_have_count(2)
    expect(button(card, "#评审")).to_be_visible()
    page.reload()
    expect(button(card, "#工作")).to_be_visible()
    expect(card).to_have_attribute("data-color", "amber")

    for theme in ("dark", "light"):
        if theme == "light":
            button(panel, "设置").click()
            button(panel, "浅色").click()
            button(panel, "保存设置").click()
            panel.get_by_label("待办排序").select_option("created")
            panel.locator(".tasks .widget-body").evaluate("el => el.scrollTop = 0")
            capture(page, "tasks")
        card.hover()
        button(card, "编辑周期提醒与备注").click()
        expect(dialog.get_by_label("重要")).to_be_checked()
        expect(button(dialog, "#评审")).to_have_attribute("aria-pressed", "true")
        button(dialog, "#评审").click()
        dialog.get_by_label("进行中").check()
        tag.fill("长标签" * 10)
        tag.press("Enter")
        for size in ("360", "950", "380"):
            page.select_option("#size", size)
            expect(save).to_be_in_viewport()
            assert dialog.evaluate("""el => [el, ...el.querySelectorAll('.drawer-body, .editor-tags, .editor-colors')]
                .every(n => n.scrollWidth <= n.clientWidth + 1)""")
        button(dialog, "#" + "长标签" * 10).press("Space")
        expect(tag).to_be_focused()
        page.keyboard.press("Escape")
        expect(card).to_have_attribute("data-color", "amber")
        expect(button(card, "#评审")).to_be_visible()

    # 新建时继承预设和当前筛选，允许在本条待办中取消，保留下一次快速录入的预设。
    filters = panel.locator(".filter-pills")
    button(filters, "#评审").click()
    button(panel, "预设高亮色和标签").click()
    preset = panel.locator(".inline-popover")
    button(preset, "#工作").click()
    button(preset, "今日").click()
    button(panel, "预设高亮色和标签").click()
    create.click()
    expect(dialog.get_by_label("今日")).to_be_checked()
    for name in ("#工作", "#评审"):
        expect(button(dialog, name)).to_have_attribute("aria-pressed", "true")
        button(dialog, name).click()
    title.fill("更新日程")
    dialog.get_by_label("无颜色").check()
    tag.fill("计划")
    save.click()
    button(filters, "全部").click()
    other = panel.locator(".todo-card").filter(has_text="更新日程")
    expect(other.locator(".tag-chip")).to_have_count(1)
    expect(button(other, "#计划")).to_be_visible()
    assert other.get_attribute("data-color") is None
    quick = panel.get_by_label("添加待办", exact=True)
    quick.fill("整理反馈 #工作")
    quick.press("Enter")
    fast = panel.locator(".todo-card").filter(has_text="整理反馈")
    expect(fast).to_have_attribute("data-color", "blue")
    expect(fast.locator(".tag-chip")).to_have_count(1)

    button(filters, "#评审").click()
    card.hover()
    button(card, "编辑周期提醒与备注").click()
    button(dialog, "#评审").click()
    dialog.get_by_label("进行中").check()
    button(dialog, "按天").click()
    save.click()
    expect(button(filters, "#评审")).to_have_count(0)
    expect(card).to_have_attribute("data-color", "green")
    expect(button(card, "#工作")).to_be_visible()
    expect(card.get_by_text("每天", exact=True)).to_be_visible()


if __name__ == "__main__":
    with sync_playwright() as api:
        browser = api.chromium.launch(channel="msedge")
        page = browser.new_page(viewport={"width": 1080, "height": 886}, locale="zh-CN", reduced_motion="reduce")
        page.set_default_timeout(5000)
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.goto((APP.parent / "demo" / "preview.html").as_uri())
        exercise(page, page.frame_locator("iframe"))
        assert not errors, errors
        print("PASS todo editor", browser.version)
        browser.close()
