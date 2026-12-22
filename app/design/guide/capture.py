"""用正式版前端生成风格指引插图。先在 app 下运行 npm.cmd run dev。"""
import os
from pathlib import Path
from runpy import run_path

from playwright.sync_api import sync_playwright


def capture(page, name, region=None):
    page.mouse.move(0, 0)
    target = region if region is not None else page
    target.screenshot(path=Path(__file__).with_name(name + ".png"), animations="disabled")


def click(page, name):
    page.get_by_role("button", name=name, exact=True).click()


def tab(page, name):
    page.get_by_role("tab", name=name, exact=True).click()


with sync_playwright() as api:
    browser = api.chromium.launch(channel="msedge")
    print("Edge", browser.version)
    page = browser.new_page(viewport={"width": 380, "height": 720}, locale="zh-CN")
    page.set_default_timeout(6000)
    # 使用桌面端布局和内置示例，让设置页包含 MCP，不连接本机数据库。
    fixture = Path(__file__).resolve().parents[2] / "tests" / "settings_smoke.py"
    page.add_init_script(run_path(str(fixture))["MOCK"])
    url = os.getenv("STICKY_TIPS_TEST_URL", "http://127.0.0.1:1420/")
    page.goto(url)
    click(page, "设置")
    capture(page, "settings")
    click(page, "取消")

    tab(page, "提示词")
    click(page, "新建")
    dialog = page.get_by_role("dialog", name="提示词编辑")
    dialog.get_by_label("标题", exact=True).blur()
    capture(page, "empty", dialog)
    click(dialog, "取消")
    click(page, "设置")
    click(page, "浅色")
    click(page, "保存设置")
    tab(page, "待办")
    click(page, "移除标签 紧急")
    capture(page, "tasks")

    tab(page, "提示词")
    click(page, "新建")
    dialog.get_by_label("标题", exact=True).fill("交互走查")
    dialog.get_by_label("正文", exact=True).fill("请以{{角色}}的视角走查{{页面}}，列出问题和修改建议。")
    dialog.get_by_label("分类", exact=True).fill("设计")
    dialog.get_by_label("正文", exact=True).focus()
    capture(page, "editing", dialog)
    click(dialog, "保存")
    card = page.locator(".copy-card").filter(has_text="交互走查")
    click(card, "填变量")
    card.get_by_label("角色", exact=True).fill("新用户")
    card.get_by_label("页面", exact=True).fill("提醒页")
    capture(page, "fill", card)

    tab(page, "常用指令")
    click(page, "新建")
    page.get_by_label("名称", exact=True).fill("提交前检查")
    page.get_by_label("指令内容", exact=True).fill("git status --short\ngit diff --stat\ngit diff --cached --check")
    click(page, "保存")
    capture(page, "commands", page.locator(".copy-card").filter(has_text="提交前检查"))

    git = browser.new_page(viewport={"width": 380, "height": 720}, locale="zh-CN")
    git.add_init_script(run_path(str(fixture.with_name("tabs_smoke.py")))["NATIVE"])
    git.goto(url)
    tab(git, "启动")
    capture(git, "launch")
    tab(git, "Git")
    git.get_by_text("验收提交", exact=True).first.wait_for()
    click(git, "全部页签")
    capture(git, "tab-menu")
    browser.close()
