"""使用 app/dist 和模拟原生接口核对正式磁盘页。"""
from pathlib import Path
import functools
import http.server
import threading
import sys
from playwright.sync_api import expect, sync_playwright
from tabs_smoke import NATIVE, button, tab

app = Path(__file__).resolve().parents[1]
mock = NATIVE + r"""
const bridge=window.__TAURI_INTERNALS__
const fallback=bridge.invoke
const listeners={}
bridge.transformCallback=fn=>fn
const volume={root:'D:\\',serial:12,total:1000e9,used:800e9}
const state={path:volume.root,drive:volume,checked:0,alert:false,activity:null,
  rule:{enabled:false,auto:false,threshold:90,morning:'10:00',afternoon:'14:00'}}
const at=new Date(2026,10,16,10,30).getTime()
window.complete=()=>{
  state.activity=null
  state.scan={at,size:800e9,count:1492,skipped:2,dirs:[[120e9,'D:\\工作区'],[45e9,'D:\\工作区\\target'],[30e9,'D:\\下载']],files:[[5e9,'D:\\下载\\镜像.iso']]}
  if(window.analyze)state.report={at,manual:true,percent:80,base:at-86400000,text:'[1] 请先核对构建产物是否可以重新生成。',thread:'test',
      rows:[{path:'D:\\工作区\\target',kind:'构建产物',size:45e9,before:18e9}]}
  listeners['disk-done']({payload:{path:state.path,ok:true,message:'扫描完成'}})
}
bridge.invoke=async(cmd,args)=>{
  if(cmd.startsWith('disk_'))requests.push(cmd)
  switch(cmd){
    case 'plugin:event|listen':listeners[args.event]=args.handler;return 1
    case 'disk_volumes':return [volume]
    case 'disk_detail':return structuredClone(state)
    case 'disk_settings':state.rule=structuredClone(args.rule);return
    case 'disk_start':
      window.analyze=args.analyze
      state.activity={phase:'scan',path:args.path,count:120,scheduled:false}
      listeners['disk-progress']({payload:state.activity});return
    case 'disk_stop':
      state.activity=null;listeners['disk-done']({payload:{path:state.path,ok:false,message:'扫描已停止'}});return
    case 'disk_thread':return
    default:return fallback(cmd,args)
  }
}
"""

class Handler(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass

server=http.server.ThreadingHTTPServer(('127.0.0.1',0),functools.partial(Handler,directory=str(app/'dist')))
threading.Thread(target=server.serve_forever,daemon=True).start()
with sync_playwright() as api:
    browser=api.chromium.launch(channel='msedge')
    page=browser.new_page(viewport=dict(width=380,height=800),reduced_motion='reduce')
    page.set_default_timeout(4000)
    page.add_init_script(mock)
    errors=[]
    page.on("pageerror",lambda e:errors.append(str(e)))
    page.goto('http://127.0.0.1:%s/'%server.server_port)
    disk=page.locator('.live-disk')
    def click(name):
        button(disk,name).click()
    def shot(name):
        if '--capture' in sys.argv:
            page.mouse.move(0,0)
            page.screenshot(path=app/f'design/guide/disk-live-{name}.png',animations='disabled')
    def fits():
        assert disk.evaluate("""el=>[el,...el.querySelectorAll('.widget-toolbar,.widget-body,.scan-line,.monitor-strip')].every(
          e=>e.scrollWidth<=e.clientWidth+1 && (e.matches('.widget-body') || e.scrollHeight<=e.clientHeight+1))""")
    expect(page.get_by_role('tab')).to_have_count(8)
    assert not page.evaluate("requests.some(c=>c.startsWith('disk_'))")
    page.keyboard.press('Alt+8')
    expect(disk.get_by_text('定时监控已关闭')).to_be_visible()
    shot("start")
    click('监控设置')
    dialog=page.get_by_role("dialog")
    dialog.get_by_role('switch',name='启用容量监控').check()
    expect(dialog.get_by_label('上午')).to_have_value('10:00')
    expect(dialog.get_by_label('下午')).to_have_value('14:00')
    expect(dialog.get_by_role('spinbutton')).to_have_value('90')
    dialog.get_by_role('switch',name='超限自动触发 Codex').check()
    shot("settings")
    click('保存设置')
    expect(disk).to_contain_text('Codex 自动分析')
    click('开始扫描')
    expect(disk).to_contain_text('120 个文件')
    assert page.evaluate('!window.analyze')
    tab(page,'待办')
    page.wait_for_function("requests.includes('disk_stop')")
    tab(page,'磁盘占用')
    click('扫描并分析')
    assert page.evaluate('window.analyze')
    page.get_by_label("仅本次允许后台完成").check()
    tab(page,'待办')
    tab(page,'磁盘占用')
    expect(button(disk,'停止扫描')).to_be_visible()
    page.evaluate('complete()')
    expect(button(disk,'查看报告')).to_be_visible()
    disk.locator('.disk-row').first.click()
    expect(disk.locator('.path')).to_contain_text('工作区')
    page.keyboard.press("Escape")
    click('大文件')
    expect(disk.locator('.disk-row')).to_have_count(1)
    page.get_by_label('最小文件大小').select_option('10')
    expect(disk.locator('.disk-row')).to_have_count(0)
    click('目录占用')
    for w,h in [(380,800),(360,380),(950,720)]:
        page.set_viewport_size(dict(width=w,height=h))
        for theme in ['dark','light']:
            page.evaluate('v=>document.documentElement.dataset.theme=v',theme)
            fits()
            click('查看报告')
            expect(disk).to_contain_text('+27 GB')
            fits()
            if w==380 and theme=='light':
                page.wait_for_timeout(3300)
                shot("report")
            click('打开 Codex 会话')
            page.keyboard.press('Escape')
            expect(button(disk,'查看报告')).to_be_focused()
    assert page.evaluate("requests.includes('disk_thread') && requests.filter(c=>c==='disk_stop').length===1")
    assert not errors,errors
    print("PASS disk panel",browser.version)
    browser.close()
server.shutdown()
