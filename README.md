# Windows 桌面小贴士

一个适用于 Windows 10 / 11 x64 的桌面小窗。待办、提示词、网址、常用指令、字符、启动、提醒、Git、路径、用量和阅读草稿共用一个单栏窗口，条目和设置保存在本地。应用基于 Tauri 2、Vue 3 和 TypeScript。

- [前端界面与交互设计指引](前端界面与交互设计指引.md) · 正式版截图、样式参数、组件复用与验收清单
- [界面与交互设计技能包](.agents/skills/ui-interaction-guide/SKILL.md) · 在 Codex 中用 `$ui-interaction-guide` 咨询控件、键盘、布局与反馈的设计取舍
- [应用说明与构建步骤](app/README.md)
- [开发方案](开发方案文档.md)
- [磁盘占用交互原型](设计稿-磁盘占用.md) · 预览步骤、按需扫描和内存对照
- [待办分组与子待办原型](demo/todo-preview.html) · [深色预览](app/design/guide/todo-groups.png) · [浅色预览](app/design/guide/todo-subtask.png) · [操作说明与方案对比](前端界面与交互设计指引.md#todo-prototype)
- [用量采集与计价规则](开发方案文档-会话用量与费用估算.md) · [交互设计预览](demo/usage-preview.html)（进入「用量」，点「刷新用量」查看 AI 会话用量，使用模拟数据）
- [正式版界面预览](demo/preview.html) · 下载后用 Edge 或 Chrome 双击打开，体验十一个页签和设置抽屉

正式版预览使用正式前端和示例数据，修改只保存在当前浏览器中。点左上角的页签名称展开[下拉菜单](app/design/guide/tab-menu.png)，点选页签即可切换。再点标题、点菜单外或按 Esc 收起。也可用 Alt + 1…9 按显示顺序切换。

预览和桌面版都可以体验复制后即时更新使用次数、阅读草稿自动保存和恢复阅读位置。桌面版会合并短时间内的计数写入，SQLite 写入次数和后台内存占用需在安装版中验证。

新建网址时，预览可在浏览器允许时从剪贴板预填地址。预填不会访问该网址，桌面版在保存成功后才尝试获取站点图标。可在「设置 → 常规」切换深浅主题。在「启动」页可以试用新建、编辑和删除项目。桌面版把启动配置保存到当前 SQLite 数据库，点击卡片即可启动可信的本机项目。实际执行命令、读取 Git 仓库、系统通知和 MCP 授权等功能需使用桌面版。更新前端后，在 `app` 目录运行 `npm.cmd run preview:offline` 重新生成预览。

待办原型可用 Edge 或 Chrome 离线打开。默认采用 A 版极简清单，整组子待办共用浅色圆角边框。点进度数字展开或收起子项，点「分组」新建分组，点组名旁的「＋」在该组录入待办。顶栏「五版对比」可查看其他方案。原型不读写真实清单，刷新恢复示例，尚未接入安装版。在 `app` 目录运行 `npm.cmd run preview:todo` 可重新生成原型。

**阅读草稿**　在「用量」右侧点「阅读草稿」，新建后可直接写笔记，也可关联多个会话分别写正文。退出时保存编辑位置，下次启动时可继续阅读。[主题与会话原型](设计稿-阅读草稿.md) 可单独试用。

**查看模型用量**　点「路径」后的四角星或在标题菜单中选择「用量」。点「刷新用量」后，安装版才会读取本机索引并只读扫描本机 Codex、Antigravity（含 Insiders）与标准 agy CLI 历史。按今天、近 7 天、近 30 天或全部查看，点来源或模型筛选会话，点会话逐笔核对，Esc 返回。金额是按内置价表折算的 API 等价估算，无法推算订阅实扣或余额。DeepSeek Flash 按峰时价估算，缺价保留 Token。

页面保留上次手动刷新的结果和时间。切换页签、恢复窗口、跨天、筛选和翻页均不自动扫描。重启后首次打开「用量」会自动从本机索引恢复上次结果，不会扫描原始会话目录。问号里可查看各来源状态、勾选「下次刷新时重建索引」或清除本机索引。索引位于 `%LOCALAPPDATA%\com.desktopstickytips.widget\usage\index.sqlite3`，不随资料库迁移，不保存会话正文。清除后停在未读取状态，原始记录不变。无需 Magpie、密钥或联网。

两份离线预览均在点击「刷新用量」后展示合成调用。[用量专项预览](demo/usage-preview.html) 还可以切换缺价、读取失败与空列表，设置与正式预览分开保存。在 `app` 下运行 `npm.cmd run preview:usage` 可更新。

在 Windows 上准备 Node.js、Rust x64 MSVC 工具链和 Visual Studio C++ 构建工具后，在仓库根目录运行以下命令可构建 NSIS 安装包。

```powershell
cd app
npm ci
npm run desktop -- build --bundles nsis
```

安装包位于 `app/src-tauri/target/release/bundle/nsis/`。安装完成后，可在 Windows 的「设置 → 应用 → 启动」中管理登录自启动。
