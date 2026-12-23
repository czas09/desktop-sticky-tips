"""在隔离的 Edge 页面中模拟 Tauri 接口，不读取本机数据或访问真实授权。"""
import os
from playwright.sync_api import expect, sync_playwright

MOCK = r"""
window.isTauri = true
window.calls = []
window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {unregisterListener: event => calls.push('unlisten:'+event)}
window.answer = 'Ok'
const info = {enabled:false, clients:{}, history:[], trash:[], exe:'demo.exe'}
const snapshot = dataDir => ({dataDir, uid:dataDir, data:null, versions:{}, seq:0})
window.__TAURI_INTERNALS__ = {
  transformCallback: () => 1,
  invoke: async (cmd, payload) => {
    calls.push(cmd)
    switch (cmd) {
      case 'load_data': return snapshot('C:\\Demo')
      case 'data_sequence': return 0
      case 'configure_window':
        if (payload.globalHotkey === 'Bad') throw '热键冲突'
        return payload.globalHotkey
      case 'plugin:dialog|message': return window.answer
      case 'plugin:dialog|open': return 'D:\\Test'
      case 'directory_summary': return '示例目录'
      case 'change_data_directory': return snapshot(payload.directory)
      case 'mcp_admin': {
        const {action, args} = payload
        calls.push(action)
        if (action === 'enable') {
          if (window.rejectEnable) throw '服务不可用'
          info.enabled = args.enabled
        }
        if (action === 'pair') info.clients[args.profile] = {...args.policy}
        if (action === 'remove') delete info.clients[args.profile]
        return structuredClone(info)
      }
    }
  }
}
"""


def smoke(page):
    errors = []
    page.on('pageerror', lambda error: errors.append(str(error)))
    page.add_init_script(MOCK)
    page.set_default_timeout(6000)
    page.goto(os.getenv('STICKY_TIPS_TEST_URL', 'http://127.0.0.1:1420/'))

    def click(name):
        page.get_by_role('button', name=name, exact=True).click()

    # 提醒页首次打开才订阅，切换数据目录时仍须注销旧库的监听。
    page.get_by_role('tab', name='提醒', exact=True).click()
    click('设置')
    dialog = page.get_by_role('dialog', name='窗口设置')
    expect(dialog.get_by_role('button', name='常规')).to_be_focused()
    page.keyboard.press('Shift+Tab')
    page.keyboard.press('Shift+Tab')
    expect(dialog.get_by_role('button', name='取消')).to_be_focused()
    click('页签')
    for title in ['提示词', '网址', '常用指令', '字符', '启动', '提醒', 'Git', '路径', '用量', '阅读草稿']:
        click('显示' + title)
    expect(dialog.get_by_role('button', name='显示待办')).to_be_disabled()
    click('恢复默认')
    expect(dialog.get_by_role('button', name='保存设置')).to_be_disabled()
    click('MCP')
    service = dialog.get_by_role('switch')
    page.evaluate('window.rejectEnable = true')
    service.click()
    expect(dialog.get_by_text('服务不可用')).to_be_visible()
    expect(service).not_to_be_checked()
    page.evaluate('window.rejectEnable = false')
    service.click()
    expect(service).to_be_checked()
    policy = dialog.get_by_role('combobox').first
    policy.select_option('2')
    page.evaluate("window.answer = 'Cancel'")
    click('antigravity')
    expect(policy).to_have_value('2')
    click('配对并授权')
    assert not page.evaluate("calls.includes('pair')")
    page.evaluate("window.answer = 'Ok'")
    click('配对并授权')
    click('复制 Codex 配置')
    expect(dialog.get_by_text('已复制配置', exact=False)).to_be_visible()
    click('antigravity')
    expect(policy).to_have_value('0')
    click('codex')
    expect(policy).to_have_value('2')
    click('撤销授权')
    expect(policy).to_have_value('0')
    page.keyboard.press('Escape')
    expect(dialog).to_be_hidden()
    click('设置')
    hotkey = dialog.get_by_label('全局热键')
    hotkey.fill('Bad')
    click('保存设置')
    expect(dialog.get_by_text('热键冲突')).to_be_visible()
    hotkey.fill('Alt+Space')
    click('数据')
    click('导出 SQLite 与旧版兼容备份')
    assert page.evaluate("calls.includes('export_backup')")
    dialog.locator('.directory').click()
    page.evaluate("window.answer = 'Cancel'")
    click('保存设置')
    expect(dialog.get_by_text('已取消切换')).to_be_visible()
    assert not page.evaluate("calls.includes('change_data_directory')")
    page.evaluate("window.answer = 'Ok'")
    click('保存设置')
    expect(dialog).to_be_hidden()
    assert page.evaluate("calls.includes('change_data_directory')")
    page.wait_for_function("calls.includes('unlisten:reminder-fired')")
    assert not errors, errors
    print('PASS: MCP, hotkey rollback, backup and directory confirmation')


def update_exit(page):
    page.add_init_script(MOCK + r"""
    const native = window.__TAURI_INTERNALS__.invoke
    window.__TAURI_INTERNALS__.transformCallback = callback => callback
    window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
      if (cmd === 'plugin:event|listen' && args.event === 'save-before-quit') {
        window.requestUpdate = () => args.handler({payload:true})
        return 1
      }
      if (cmd === 'apply_changes') {
        if (window.failSave) throw '写入失败'
        if (window.pauseSave) await new Promise(resolve => { window.resumeSave = resolve })
      }
      return native(cmd, args)
    }
    """)
    page.set_default_timeout(5000)
    page.goto(os.getenv('STICKY_TIPS_TEST_URL', 'http://127.0.0.1:1420/'))
    entry = page.get_by_label('添加待办', exact=True)
    entry.fill('更新前的草稿')
    page.evaluate('requestUpdate()')
    page.wait_for_function("calls.includes('show_window')")
    assert not page.evaluate("calls.includes('exit_app')")
    expect(entry).to_have_value('更新前的草稿')
    page.evaluate('window.failSave = true')
    entry.press('Enter')
    expect(page.get_by_text('本地保存失败')).to_be_visible()
    page.evaluate('requestUpdate()')
    page.wait_for_function("calls.filter(c=>c==='show_window').length===2")
    assert not page.evaluate("calls.includes('exit_app')")
    page.evaluate('window.failSave=false;window.pauseSave=true')
    page.get_by_role('button', name='重试', exact=True).click()
    page.wait_for_function('!!window.resumeSave')
    page.evaluate('requestUpdate(); requestUpdate()')
    assert not page.evaluate("calls.includes('exit_app')")
    page.evaluate('resumeSave()')
    page.wait_for_function("calls.includes('exit_app')")
    assert page.evaluate("calls.filter(c=>c==='exit_app').length") == 1
    print('PASS: update waits for drafts and pending writes, refuses failed saves')


if __name__ == "__main__":
    with sync_playwright() as api:
        browser = api.chromium.launch(channel=os.getenv('STICKY_TIPS_TEST_BROWSER', 'msedge'))
        smoke(browser.new_page(viewport={'width': 360, 'height': 380}))
        update_exit(browser.new_page(viewport={'width': 380, 'height': 720}))
        browser.close()
