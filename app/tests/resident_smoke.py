"""用虚拟时钟和隔离的 Tauri 事件检查常驻开销、漏通知补查及编辑保护。"""
import os
from playwright.sync_api import expect, sync_playwright

MOCK = r"""
window.isTauri = true
const listeners = new Map()
window.send = (event, payload) => listeners.get(event)?.({payload})
window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {unregisterListener: event => listeners.delete(event)}
window.counts = {checks:0, loads:0, lists:0, syncs:0}
window.seq = 1
window.changed = () => send('data-changed', {uid:'mock', seq:++window.seq})
const originalInterval = window.setInterval
const originalClear = window.clearInterval
const intervals = new Map()
window.setInterval = (fn, delay) => {
  const id = originalInterval(fn,delay)
  intervals.set(id,delay)
  return id
}
window.clearInterval = id => {intervals.delete(id); originalClear(id)}
window.hasClock = () => [...intervals.values()].includes(15000)
window.__TAURI_INTERNALS__ = {
  transformCallback: fn => fn,
  invoke: async (cmd, args) => {
    switch(cmd){
      case 'plugin:event|listen': listeners.set(args.event, args.handler); return 1
      case 'load_data': {
        counts.loads++
        const version = window.seq
        if (window.hold) {
          window.hold = false
          await new Promise(resolve=>window.finishRead=resolve)
        }
        const settings = {globalHotkey:'Alt+Space', opacity:1, theme:'dark', extendedSymbols:true,
                          dataDir:'demo', alwaysOnTop:false, dockEdgeHide:false, autoHideAfterCopy:false}
        const todos = [{id:'demo',title:'外部版本 '+version,tags:[],completed:false,order:0}]
        const data = {version:1,settings,todos,prompts:[],bookmarks:[],commands:[],paths:[],
                      reminders:[],symbolGroups:[],git:{paths:['demo'],current:'demo',syncMinutes:1}}
        return {uid:'mock',dataDir:'demo',seq:version,data,versions:{}}
      }
      case 'configure_window': return args.globalHotkey
      case 'data_sequence': counts.checks++; return window.seq
      case 'apply_changes': return ++window.seq
      case 'list_projects': counts.lists++; return []
      case 'git_sync_main': counts.syncs++; return {}
    }
  }
}
"""


def count_writes(page):
    page.clock.install()
    page.add_init_script(MOCK + r"""
    const invoke = window.__TAURI_INTERNALS__.invoke
    window.saved = []
    window.promptRow = {id:'p', title:'示例', content:'文本', useCount:0, category:'测试', order:0}
    window.__TAURI_INTERNALS__.invoke = async (cmd,args) => {
      if (cmd==='load_data') {
        const snapshot = await invoke(cmd,args)
        snapshot.data.prompts = [structuredClone(promptRow)]
        snapshot.versions.prompts = {p:1+saved.length}
        return snapshot
      }
      if (cmd==='apply_changes') {
        for (const row of args.changes) if (row.kind==='prompts') {
          if (row.revision!==1+saved.length) throw '版本冲突'
          saved.push(row.value.useCount)
          window.promptRow = row.value
        }
      }
      if (cmd==='exit_app') window.exited = true
      return invoke(cmd,args)
    }
    """)
    page.goto(os.getenv("STICKY_TIPS_TEST_URL", "http://127.0.0.1:1420/"))
    page.set_default_timeout(4000)
    page.locator("#tab-prompt").click()
    button = page.get_by_role("button", name="复制 示例", exact=True)
    for _ in range(10):
        button.evaluate("e=>e.click()")
        page.clock.run_for(30)
    expect(page.locator(".usage")).to_have_text("已用 10 次")
    assert page.evaluate("saved") == []
    page.clock.run_for(750)
    assert page.evaluate("saved") == [10]
    button.click()
    page.evaluate("send('workspace-visible',false)")
    page.wait_for_function("saved.at(-1)===11")
    page.evaluate("send('workspace-visible',true);window.hold=true;changed()")
    page.wait_for_function("!!window.finishRead")
    button.click()
    page.evaluate("finishRead()")
    page.wait_for_function("saved.at(-1)===12")
    expect(page.locator(".usage")).to_have_text("已用 12 次")
    button.click()
    page.evaluate("send('save-before-quit')")
    page.wait_for_function("!!window.exited")
    assert page.evaluate("saved") == [10,11,12,13]


def smoke(page):
    page.clock.install()
    page.add_init_script(MOCK)
    page.goto(os.getenv("STICKY_TIPS_TEST_URL", "http://127.0.0.1:1420/"))
    page.set_default_timeout(4000)
    expect(page.locator(".todo-title").first).to_have_text("外部版本 1")
    expect(page.locator(".symbol-key,.library,.launch,.usage-panel,.reading,.reminder-pane")).to_have_count(0)
    assert not page.evaluate("hasClock()")
    page.clock.run_for(55000)
    assert page.evaluate("counts.checks === 0 && counts.lists === 0")
    page.clock.run_for(6000)
    assert page.evaluate("counts.checks === 1 && counts.syncs === 1")

    # 隐藏时只记录变更，恢复时一次取到最新版本。配置好的 Git 同步不受影响。
    page.evaluate("send('workspace-visible',false)")
    page.evaluate("changed(); changed()")
    page.clock.run_for(125000)
    assert page.evaluate("counts.checks === 1 && counts.loads === 1 && counts.syncs === 3")
    page.evaluate("send('workspace-visible',true)")
    expect(page.locator(".todo-title").first).to_have_text("外部版本 3")
    page.evaluate("send('data-changed',{uid:'mock',seq:3})")
    assert page.evaluate("counts.checks === 2 && counts.loads === 2")

    # 跨过正在进行的读取时，后一个事件也不能丢。
    page.evaluate("window.hold=true; changed()")
    page.wait_for_function("!!window.finishRead")
    page.evaluate("changed(); finishRead()")
    expect(page.locator(".todo-title").first).to_have_text("外部版本 5")
    page.get_by_role("button", name="全部页签").click()
    page.evaluate("changed()")
    expect(page.locator(".todo-title").first).to_have_text("外部版本 5")
    page.keyboard.press("Escape")
    expect(page.locator(".todo-title").first).to_have_text("外部版本 6")
    page.locator(".todo-title").first.dblclick()
    field = page.get_by_role("textbox", name="编辑待办")
    field.fill("保留编辑内容")
    page.evaluate("changed()")
    expect(field).to_have_value("保留编辑内容")
    field.press("Escape")
    expect(page.locator(".todo-title").first).to_have_text("外部版本 7")

    # 无事件时靠补查恢复，紧凑窗口期间不补查。
    page.evaluate("++window.seq")
    page.clock.run_for(61000)
    expect(page.locator(".todo-title").first).to_have_text("外部版本 8")
    page.locator("#tab-reminder").click()
    assert page.evaluate("hasClock()")
    page.set_viewport_size({"width":272, "height":50})
    expect(page.locator(".compact-restore")).to_be_visible()
    assert not page.evaluate("hasClock()")
    before = page.evaluate("counts.checks")
    page.clock.run_for(125000)
    assert page.evaluate("counts.checks") == before
    page.set_viewport_size({"width":380, "height":800})
    expect(page.locator(".reminder-pane")).to_be_visible()
    assert page.evaluate("hasClock()") and page.evaluate("counts.checks") == before + 1
    page.locator("#tab-launch").click()
    page.locator("#tab-todo").click()
    page.locator("#tab-launch").click()
    expect(page.locator(".launch")).to_be_visible()
    assert page.evaluate("counts.lists === 0 && !hasClock()")


if __name__ == "__main__":
    with sync_playwright() as api:
        browser = api.chromium.launch(channel=os.getenv("STICKY_TIPS_TEST_BROWSER", "msedge"))
        page = browser.new_page(viewport={"width":380, "height":800})
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        smoke(page)
        counts = browser.new_page(viewport={"width":380, "height":800})
        counts.on("pageerror", lambda error: errors.append(str(error)))
        count_writes(counts)
        assert not errors, errors
        print("PASS: copy count batching, hide, concurrent refresh and exit")
        print("PASS: lazy tabs, hidden/compact, reminder clock, Git sync, fallback, concurrent updates, drafts")
        browser.close()
