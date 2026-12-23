"""正式入口，模拟窗口事件、异步 SQLite 写入和托盘退出。使用独立浏览器数据。"""
import os
from playwright.sync_api import expect, sync_playwright
from resident_smoke import MOCK

URL = os.environ.get("STICKY_TIPS_TEST_URL", "http://127.0.0.1:1420/")
READING = MOCK + r"""
const base = window.__TAURI_INTERNALS__.invoke
const store = () => JSON.parse(localStorage.getItem('db') || '{"drafts":[]}')
window.stats = {loads:0,writes:0,changes:0,exits:0}
window.__TAURI_INTERNALS__.invoke = async (cmd,args) => {
  if (cmd==='load_data') return {...await base(cmd,args),resumeReading:store().view?.resume}
  if (cmd==='load_reading') {
    stats.loads++
    if (args.uid!=='mock' || window.rejectRead) throw '读取失败'
    return store()
  }
  if (cmd==='save_reading') {
    if (args.uid!=='mock') throw '目录变化'
    stats.writes++
    if (window.pauseWrite) {
      window.pauseWrite=false
      await new Promise(resolve=>window.releaseWrite=resolve)
    }
    if (window.rejectWrite) throw '保存失败'
    const rows = new Map(store().drafts.map(d=>[d.key,d]))
    for (const {key,draft} of args.changes) {
      stats.changes++
      if (draft) rows.set(key,draft)
      else rows.delete(key)
    }
    localStorage.setItem('db',JSON.stringify({drafts:[...rows.values()],view:args.view}))
    return
  }
  if (cmd==='exit_app') { stats.exits++; return }
  return base(cmd,args)
}
"""


def smoke(page):
    page.add_init_script(READING)
    page.goto(URL)
    panel = page.locator(".reading")
    field = panel.locator("textarea")
    title = panel.get_by_label("标题", exact=True)
    session = panel.get_by_label("会话 ID", exact=True)
    tab = page.locator("#tab-reading")

    def click(name):
        page.get_by_role("button", name=name, exact=True).click()

    def saved():
        expect(panel.locator(".save-state")).to_contain_text("已自动保存")

    expect(page.locator("#tab-todo")).to_have_attribute("aria-selected", "true")
    assert not page.evaluate("stats.loads")
    page.evaluate("window.rejectRead=true")
    tab.click()
    expect(panel.get_by_role("alert")).to_contain_text("无法读取")
    page.evaluate("window.rejectRead=false")
    click("重试")
    expect(panel.locator(".draft-card")).to_have_count(0)
    click("新建")
    expect(page.get_by_role("dialog")).to_have_count(0)
    expect(field).to_be_focused()
    expect(field).to_have_attribute("aria-label", "笔记正文")
    title.fill("独立草稿")
    field.fill("先写下来的想法")
    saved()
    page.reload()
    expect(title).to_have_value("独立草稿")
    expect(field).to_have_value("先写下来的想法")
    click("返回草稿列表")
    panel.get_by_label("搜索草稿").fill("先写下来的想法")
    expect(panel.locator(".draft-card")).to_have_count(1)
    panel.locator(".draft-card").click()
    click("关联会话")
    click("取消")
    expect(field).to_have_value("先写下来的想法")
    click("关联会话")
    session.fill("codex-1")
    page.keyboard.press("Enter")
    expect(field).to_be_focused()
    expect(field).to_have_value("")
    click("编辑关联会话")
    click("移除会话")
    expect(field).to_have_value("先写下来的想法")
    saved()
    page.reload()
    expect(field).to_have_value("先写下来的想法")
    click("关联会话")
    session.fill("codex-1")
    page.keyboard.press("Enter")
    title.fill("长文")
    field.fill("第一段\n\n    缩进")
    click("关联会话")
    panel.locator("dialog[open]").get_by_text("Antigravity").click()
    session.fill("anti-2")
    click("添加会话")
    text = ("长文阅读\n\n" + "  保留缩进" * 12 + "\n") * 600
    field.fill(text, timeout=20000)
    saved()
    changes = page.evaluate("stats.changes")
    writes = page.evaluate("stats.writes")
    field.evaluate("e=>{e.setSelectionRange(121,131); e.scrollTop=1280}")
    page.wait_for_timeout(350)
    assert page.evaluate("stats.writes") == writes
    page.wait_for_function("JSON.parse(localStorage.db).view.positions[1].top===1280")
    assert page.evaluate("stats.writes") == writes + 1
    assert page.evaluate("stats.changes") == changes

    def restored():
        expect(tab).to_have_attribute("aria-selected", "true")
        expect(field).to_be_focused()
        assert field.input_value() == text
        page.evaluate("() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(() => done()))))")
        pos = field.evaluate("e=>[e.selectionStart,e.selectionEnd,e.scrollTop]")
        assert pos == [121,131,1280], pos

    page.evaluate("window.send('workspace-visible',false); window.changed()")
    page.evaluate("window.send('workspace-visible',true)")
    restored()
    page.set_viewport_size({"width":272,"height":50})
    expect(page.locator(".compact-restore")).to_be_visible()
    page.set_viewport_size({"width":380,"height":800})
    restored()
    page.locator("#tab-todo").click()
    page.wait_for_function("!JSON.parse(localStorage.db).view.resume")
    tab.click()
    restored()
    page.evaluate("send('save-before-quit')")
    page.wait_for_function("stats.exits===1")
    page.reload()
    restored()
    panel.locator(".summary").first.click()
    expect(field).to_have_value("先写下来的想法")
    panel.locator(".summary").nth(1).click()
    expect(field).to_have_value("第一段\n\n    缩进")
    page.evaluate("window.pauseWrite=true")
    field.fill("旧版本")
    page.wait_for_function("!!window.releaseWrite")
    field.fill("最后一次输入")
    page.evaluate("send('save-before-quit')")
    assert page.evaluate("stats.exits") == 0
    page.evaluate("window.releaseWrite()")
    page.wait_for_function("stats.exits===1")
    page.reload()
    expect(field).to_have_value("最后一次输入")
    page.evaluate("window.rejectWrite=true")
    field.fill("失败后重试")
    page.evaluate("send('save-before-quit')")
    expect(panel.get_by_role("alert")).to_contain_text("保存失败")
    assert page.evaluate("stats.exits") == 0
    page.evaluate("window.rejectWrite=false")
    click("重试")
    saved()
    page.reload()
    expect(field).to_have_value("失败后重试")
    click("返回草稿列表")
    page.wait_for_function("!JSON.parse(localStorage.db).view.resume")
    page.reload()
    expect(page.locator("#tab-todo")).to_have_attribute("aria-selected","true")
    tab.click()
    expect(panel.locator(".draft-card")).to_have_count(1)
    click("搜索")
    expect(panel.get_by_label("搜索草稿")).to_be_focused()


if __name__ == "__main__":
    with sync_playwright() as api:
        browser = api.chromium.launch(channel="msedge")
        page = browser.new_page(viewport={"width":380,"height":800}, reduced_motion="reduce")
        page.set_default_timeout(5000)
        errors = []
        page.on("pageerror", lambda e: errors.append(str(e)))
        smoke(page)
        assert not errors, errors
        print("PASS: reading, focus, concurrent edits, restore, retry, quit")
        browser.close()
