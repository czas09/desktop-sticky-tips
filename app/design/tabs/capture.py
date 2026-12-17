"""在 app 下先运行 node design/tabs/offline.mjs，再运行本脚本。"""
from pathlib import Path
from playwright.sync_api import sync_playwright, expect

root = Path(__file__).resolve().parent
with sync_playwright() as api:
    browser = api.chromium.launch(channel="msedge")
    print(browser.version)
    page = browser.new_context(viewport=dict(width=380, height=800)).new_page()
    page.set_default_timeout(3500)
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    # 记录写入参数，测试不碰用户剪贴板。
    page.add_init_script("""Object.defineProperty(navigator,'clipboard',{
      value:{writeText:async text=>{window.lastCopy=text}}})""")
    page.goto((root.parents[2] / "dist/tabs-preview.html").as_uri())
    tabs = "todo prompt bookmark command symbols launch reminder git path".split()
    pane = page.locator(".panes > section:visible")
    dialog = page.locator("dialog[open]")
    def snap(name):
        page.mouse.move(0, 0)
        page.screenshot(path=root / (name+".png"), animations="disabled")

    def tab(name):
        page.locator("#nav-"+name).click()

    def title(name):
        page.locator('[title="'+name+'"]:visible').click()

    def click(name):
        page.get_by_role("button", name=name, exact=True).click()

    def fill(name, value):
        dialog.get_by_label(name, exact=True).fill(value)

    def copied(text):
        assert page.evaluate("window.lastCopy") == text

    for name in tabs:
        tab(name)
        if name in ("bookmark","command","reminder","git"):
            title("切换主题")
        if name == "prompt":
            pane.get_by_text("填变量").first.click()
            pane.get_by_label("角色", exact=True).fill("初次使用的用户")
            pane.get_by_label("页面", exact=True).fill("提醒编辑器")
            other = page.context.new_page()
            other.bring_to_front()
            page.bring_to_front()
            other.close()
            expect(pane.get_by_label("页面", exact=True)).to_have_value("提醒编辑器")
        if name == "bookmark":
            click("设计 · 2")
        if name == "symbols":
            for label,value in [("双引号","“”"),("方头括号","【】"),("直角引号","「」"),("单引号","‘’"),("花括号","{}"),("圆括号","（）"),("书名号","《》")]:
                click("复制 "+label)
                copied(value)
            click("再次复制 方头括号")
            copied("【】")
            expect(pane.locator(".recent button")).to_have_count(6)
            expect(pane.locator(".recent button").first).to_have_text("【】")
            page.locator("aside").wait_for(state="hidden")
            pane.locator(".symbol-body").evaluate("e=>e.scrollTop=0")
            mark = page.locator("#nav-symbols .character-mark")
            expect(mark.locator("path")).to_have_count(2)
            expect(mark).to_have_css("width", "20px")
            expect(page.locator(".title .character-mark")).to_have_css("width", "22px")
            for mode in ("dark","light"):
                page.mouse.move(0, 0)
                page.screenshot(path=root / ("aa-"+mode+".png"),
                    clip=dict(x=0,y=0,width=380,height=96), animations="disabled")
                title("切换主题")
            page.mouse.move(0, 0)
        if name == "path":
            for mode in ("dark","light"):
                title("新建")
                dialog.get_by_role("heading").click()
                snap("path-"+mode)
                page.keyboard.press("Escape")
                title("切换主题")
        snap(name)
        if name == "prompt":
            title("新建")
            fill("标题","翻译用户反馈")
            fill("正文","请翻译以下内容：")
            fill("变量名","原文")
            click("插入变量")
            dialog.locator("textarea").press("End")
            page.keyboard.insert_text("。目标语言为")
            fill("变量名","语言")
            click("插入变量")
            snap("template")
            click("保存")
            pane.get_by_text("填变量").last.click()
            pane.get_by_label("原文", exact=True).fill("第一行\n第二行")
            pane.get_by_label("语言", exact=True).fill("英语")
            tab("todo")
            tab("prompt")
            click("复制填写结果")
            copied("请翻译以下内容：第一行\n第二行。目标语言为英语")
        if name == "command":
            title("编辑提交前检查")
            snap("commands-edit")
            click("保存")
            pane.get_by_title("复制第 2 行", exact=True).first.click()
            copied("git diff --stat")
            title("复制提交前检查")
            copied("git status --short --branch\ngit diff --stat\ngit diff --cached --check")
        if name == "symbols":
            click("管理字符")
            click("新建分组")
            pane.get_by_label("分组名称").fill("排版")
            click("创建分组")
            pane.get_by_label("字符内容").fill("※")
            pane.get_by_label("字符名称").fill("参考标记")
            snap("symbols-edit")
            click("添加字符")
            click("完成管理")
            click("复制 参考标记")
            copied("※")
        if name == "reminder":
            click("新建提醒")
            fill("名称","对账")
            click("每月")
            page.get_by_role("checkbox",name="20",exact=True).check()
            page.get_by_role("checkbox",name="月末",exact=True).check()
            snap("month")
            click("保存")
            title("编辑对账")
            click("仅一次")
            fill("日期","2026-12-18")
            click("保存")
            title("编辑对账")
            title("删除提醒")
            click("撤销")
            expect(pane.get_by_title("编辑对账")).to_be_visible()
        if name == "git":
            page.locator(".history button").first.click()
            page.locator(".file").first.click()
            page.locator(".diff .plus").first.wait_for()
            snap("detail")
            assert dialog.count()==0
            click("返回泳道图")
        if name in ("bookmark","command","path"):
            title("管理分类")
            fill("分类名称","研发工具")
            if name=="bookmark":
                snap("categories")
            click("新建分类")
            title("重命名研发工具")
            fill("分类名称","常用工具")
            click("保存名称")
            title("关闭")
            title("在常用工具新建")
            fill("标题","示例")
            dialog.locator("textarea").fill("https://example.org" if name=="bookmark" else "demo")
            click("保存")
            click("常用工具 · 1")
            expect(pane.get_by_title("编辑示例",exact=True)).to_be_hidden()
            click("常用工具 · 1")
            expect(pane.get_by_title("编辑示例",exact=True)).to_be_visible()

    for width,height in [(1280,1024),(360,380)]:
        page.set_viewport_size(dict(width=width,height=height))
        for theme in range(2):
            title("切换主题")
            for name in tabs:
                tab(name)
                assert pane.count()==1, name
                if name=="symbols":
                    assert pane.locator(".symbol-body > div:first-child .symbol-key span,.recent button span").evaluate_all(
                        "spans=>spans.every(s=>s.scrollWidth<=s.clientWidth+1)")
                assert pane.evaluate("e=>e.scrollWidth<=e.clientWidth"), name
                assert page.locator(".desk").evaluate("e=>e.offsetHeight===innerHeight")
    for theme in range(2):
        title("切换主题")
        for kind in ["path","prompt","command","bookmark","reminder"]:
            tab(kind)
            if kind=="reminder":
                click("新建提醒")
                click("仅一次")
            else:
                title("新建")
            assert dialog.evaluate("e=>e.scrollWidth<=e.clientWidth")
            fields=dialog.locator("label input:not([type=checkbox]),textarea")
            assert fields.count()>=3
            assert fields.evaluate_all("""fields=>fields.every(f=>{
              const s=getComputedStyle(f)
              return s.borderTopWidth==='1px' && s.backgroundColor!==getComputedStyle(f.closest('dialog')).backgroundColor
            })""")
            fields.first.focus()
            assert fields.first.evaluate("f=>getComputedStyle(f).boxShadow!=='none'")
            page.keyboard.press("Escape")
    tab("todo")
    page.get_by_role("checkbox").first.click()
    click("撤销")
    expect(page.locator(".progress strong")).to_have_text("2 / 7")
    page.keyboard.press("Alt+7")
    page.get_by_role("switch", name="设计评审").click()
    expect(page.locator(".next")).to_contain_text("16:30")
    tab("launch")
    page.locator(".project").nth(2).click()
    page.get_by_text("端口占用，重试").click()
    page.get_by_text("2 / 4", exact=False).wait_for()
    tab("bookmark")
    pane.get_by_label("搜索",exact=True).fill("noresults")
    click("清除搜索")
    title("新建")
    fill("标题","新条目")
    dialog.locator("textarea").fill("invalid")
    click("保存")
    page.get_by_role("alert").wait_for()
    page.keyboard.press("Escape")
    assert not errors, errors
    print("PASS")
    browser.close()
