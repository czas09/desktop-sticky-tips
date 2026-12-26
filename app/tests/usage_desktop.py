"""正式入口与桌面用量命令的契约、手动刷新及过期恢复。只发送合成数据。"""
from tabs_smoke import NATIVE, URL, button, tab
from playwright.sync_api import sync_playwright, expect

MOCK = NATIVE + r"""
const api = window.__TAURI_INTERNALS__
const original = api.invoke
window.timeline = []
let stale = true
const sum = { counts:[20000,80000,0,5000], tokens:105000, hit:80, cost:392000000, count:1, missing:0 }
const row = { id:"123456789abcdef", at:Date.now(), source:"Codex", channel:"Codex", models:["gpt-6.3-astra"], sum }
api.invoke = async (cmd,args) => {
  if (cmd.startsWith('usage_')) timeline.push([cmd,args])
  switch(cmd) {
    case "usage_refresh":
      args.progress.onmessage({done:1,total:2})
      if (window.rejectRefresh) throw 'failure'
      if (window.hold) await new Promise(resolve => window.finish=resolve)
      window.refreshedOnce = true
      return
    case "usage_snapshot":
      if (!window.hasCache && !window.refreshedOnce) {
        return {revision:0, summary:{counts:[0,0,0,0],tokens:0,hit:null,cost:0,count:0,missing:0},
          sessions:[], count:0, next:null, sources:{}, models:{}, price_version:"test",
          status:{failed:[0,0,0,0,0], found:[false,false,false,false,false], as_of:0, invalid:0, pending:0, unsupported:0}}
      }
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
    expect(page.locator('.start')).to_contain_text('尚未读取用量')
    button(page,'计价说明').click()
    expect(page.locator('.source-state').first).to_contain_text('未检查')
    page.keyboard.press('Escape')
    page.clock.fast_forward(121000)
    tab(page, '待办')
    tab(page, '用量')
    assert not refreshes()
    assert page.evaluate("timeline.filter(t=>t[0]==='usage_snapshot').length") == 1
    page.evaluate('window.hold=true')
    button(page,'刷新用量').evaluate('el=>{el.click();el.click()}')
    expect(page.locator('.start')).to_contain_text('正在索引 1 / 2')
    assert refreshes() == 1
    tab(page,'待办')
    page.evaluate('window.hold=false; finish()')
    tab(page,'用量')
    expect(page.locator('.session')).to_contain_text('12345678')
    button(page,'近 7 天').click()
    page.get_by_label('会话排序').select_option(label='费用最高')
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
    page.clock.fast_forward(121000)
    page.set_viewport_size(dict(width=272, height=50))
    expect(page.locator('.compact-restore')).to_be_visible()
    page.set_viewport_size(dict(width=360, height=380))
    tab(page, '待办')
    page.clock.fast_forward(121000)
    tab(page, '用量')
    expect(button(page,'返回')).to_be_visible()
    button(page,'返回').click()
    assert refreshes() == 1
    page.evaluate("window.rejectRefresh=true")
    button(page,'刷新用量').click()
    expect(page.get_by_role('alert')).to_contain_text('已保留上次结果')
    expect(page.locator('.bill').first).to_contain_text('$0.392')
    page.evaluate("window.rejectRefresh=false")
    button(page,'计价说明').click()
    page.get_by_label('下次刷新时重建索引').check()
    page.keyboard.press('Escape')
    assert refreshes() == 2
    button(page,'刷新并重建索引').click()
    assert page.evaluate("timeline.filter(t=>t[0]==='usage_refresh').map(t=>t[1].mode)") == ['changed','changed','rebuild']
    expect(page.get_by_role('alert')).to_have_count(0)
    button(page,'计价说明').click()
    expect(page.get_by_text("DeepSeek Flash 固定按峰时价", exact=False)).to_be_visible()
    button(page,'清除本机索引').click()
    assert not page.evaluate("timeline.some(t=>t[0]==='usage_clear_cache')")
    button(page,'确认清除').click()
    expect(page.locator('.start')).to_contain_text('已清除本机索引')
    assert page.evaluate("timeline.some(t=>t[0]==='usage_clear_cache')")
    tab(page,'待办')
    tab(page,'用量')
    page.clock.fast_forward(121000)
    assert refreshes() == 3
    button(page,'刷新用量').click()
    expect(page.locator('.session')).to_contain_text('12345678')
    assert refreshes() == 4
    assert not errors, errors

    # 模拟程序重启且本机索引已有历史结果：进入用量页自动恢复，不触发刷新扫描。
    page2 = browser.new_page(viewport=dict(width=360, height=380))
    page2.set_default_timeout(5000)
    page2.add_init_script("window.hasCache = true;\n" + MOCK)
    page2.on('pageerror', lambda error: errors.append(str(error)))
    page2.goto(URL)
    page2.wait_for_selector('#tab-usage')
    tab(page2, '用量')
    expect(page2.locator('.bill').first).to_contain_text('$0.392')
    expect(page2.locator('.session')).to_contain_text('12345678')
    assert page2.evaluate("timeline.filter(t=>t[0]==='usage_refresh').length") == 0
    assert not errors, errors
    print('PASS manual usage, cache restore, stale revision, visibility, failure, rebuild, clear')
    browser.close()
