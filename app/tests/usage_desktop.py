"""正式入口与桌面用量命令的契约、暂停及过期恢复。只发送合成数据。"""
from tabs_smoke import NATIVE, URL, button, tab
from playwright.sync_api import sync_playwright, expect

MOCK = NATIVE + r"""
const api = window.__TAURI_INTERNALS__
const original = api.invoke
const listeners = {}
const callbacks = []
api.transformCallback = fn => callbacks.push(fn) - 1
window.fire = (event,payload) => callbacks[listeners[event]]({event,payload})
window.timeline = []
let stale = true
const sum = { counts:[20000,80000,0,5000], tokens:105000, hit:80, cost:392000000, count:1, missing:0 }
const row = { id:"123456789abcdef", at:Date.now(), source:"Codex", channel:"Codex", models:["gpt-6.3-astra"], sum }
api.invoke = async (cmd,args) => {
  if (cmd === "plugin:event|listen") { listeners[args.event]=args.handler; return args.handler }
  if (cmd.startsWith('usage_')) timeline.push([cmd,args])
  switch(cmd) {
    case "usage_active": return args.active
    case "usage_refresh":
      setTimeout(()=>fire("usage-updated",{revision:4,running:false}),10)
      return 1
    case "usage_snapshot":
      return {revision:4, summary:sum, sessions:[row], count:1, next:null, sources:{Codex:sum},
        models:{"gpt-6.3-astra":sum},price_version:"test",
        status:{failed:[0,0,0,0,0], found:[true,false,false,false,false], as_of:Date.now()}}
    case "usage_session":
      if (stale) { stale=false; throw "stale" }
      if (window.showFlash) return {row,next:null,calls:[{at:row.at,model:"deepseek-v4-flash",priced_as:"deepseek-flash",
        basis:"响应",counts:sum.counts,cost:12480000,parts:[6000000,480000,0,6000000],prices:[300,6,null,1200],above:0}]}
      return {row,next:null,calls:[{at:row.at,model:row.models[0],basis:"响应",counts:sum.counts,
        cost:sum.cost,parts:[160000000,32000000,0,200000000],prices:[8000,400,10000,40000],above:0}]}
    case "usage_clear_cache": return
    default: return original(cmd,args)
  }
}
"""

with sync_playwright() as api:
    browser = api.chromium.launch(channel='msedge')
    page = browser.new_page(viewport=dict(width=360, height=380))
    page.set_default_timeout(5000)
    page.add_init_script(MOCK)
    page.clock.install()
    errors = []
    page.on('pageerror', lambda error: errors.append(str(error)))
    page.goto(URL)
    page.wait_for_selector('#tab-usage')
    def refreshes():
        return page.evaluate("timeline.filter(t=>t[0]==='usage_refresh').length")
    assert not refreshes()
    tab(page, '用量')
    expect(page.locator('.session')).to_contain_text('12345678')
    expect(page.locator('.bill').first).to_contain_text('$0.392')
    assert refreshes() == 1
    page.locator('.session').click()
    expect(page.locator('.call-head')).to_contain_text('$0.392')
    expect(page.locator('.detail table')).to_contain_text('$0.160')
    assert page.evaluate("timeline.filter(t=>t[0]==='usage_session').every(t=>t[1].query.revision===4)")
    button(page,'返回').click()
    page.evaluate("window.showFlash = true")
    page.locator('.session').click()
    expect(page.locator('.detail article')).to_contain_text("峰时价")
    expect(page.locator('.detail table')).to_contain_text("0.006")
    page.evaluate("fire('usage-visibility',false)")
    page.clock.fast_forward(61000)
    assert refreshes() == 1
    page.evaluate("fire('usage-visibility',true)")
    page.wait_for_function("timeline.filter(t=>t[0]==='usage_refresh').length===2")
    page.clock.run_for(100)
    page.clock.fast_forward(61000)
    assert refreshes() == 3
    tab(page, '待办')
    page.clock.run_for(100)
    page.clock.fast_forward(61000)
    assert refreshes() == 3
    tab(page, '用量')
    expect(button(page,'返回')).to_be_visible()
    button(page,'计价说明').click()
    expect(page.get_by_text("DeepSeek Flash 固定按峰时价", exact=False)).to_be_visible()
    button(page,'清除本机索引').click()
    assert not page.evaluate("timeline.some(t=>t[0]==='usage_clear_cache')")
    button(page,'确认清除').click()
    expect(page.locator('#tab-todo')).to_have_attribute('aria-selected','true')
    assert page.evaluate("timeline.some(t=>t[0]==='usage_clear_cache')")
    assert not errors, errors
    print('PASS usage IPC, stale revision, visibility, clear')
    browser.close()
