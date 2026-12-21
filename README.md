# Windows 桌面小贴士

一个适用于 Windows 10 / 11 x64 的桌面小窗。待办、提示词、网址、常用指令、字符、启动、提醒、Git 和路径共用一个单栏窗口，条目和设置保存在本地。应用基于 Tauri 2、Vue 3 和 TypeScript。

- [前端界面与交互设计指引](前端界面与交互设计指引.md) · 正式版截图、样式参数、组件复用与验收清单
- [界面与交互设计技能包](.agents/skills/ui-interaction-guide/SKILL.md) · 在 Codex 中用 `$ui-interaction-guide` 咨询控件、键盘、布局与反馈的设计取舍
- [应用说明与构建步骤](app/README.md)
- [开发方案](开发方案文档.md)
- [子待办五版交互对比](demo/todo-preview.html) · [深色对比图](app/design/guide/todo-options.png) · [浅色对比图](app/design/guide/todo-options-light.png) · [操作说明](前端界面与交互设计指引.md#todo-prototype)
- [用量页签设计与开发方案](开发方案文档-会话用量与费用估算.md) · [交互设计预览](demo/usage-preview.html)（点击导航末尾的四角星图标查看 AI 会话用量，使用模拟数据）
- [正式版界面预览](demo/preview.html) · 下载后用 Edge 或 Chrome 双击打开，体验九个页签和设置抽屉

正式版预览使用正式前端和示例数据，修改只保存在当前浏览器中。点左上角的页签名称展开[下拉菜单](app/design/guide/tab-menu.png)，点选页签即可切换。再点标题、点菜单外或按 Esc 收起。也可用 Alt + 1…9 按显示顺序切换。

新建网址时，预览可在浏览器允许时从剪贴板预填地址。预填不会访问该网址，桌面版在保存成功后才尝试获取站点图标。可在「设置 → 常规」切换深浅主题。启动本机项目、读取 Git 仓库、系统通知和 MCP 授权等功能需使用桌面版。更新前端后，在 `app` 目录运行 `npm.cmd run preview:offline` 重新生成预览。

待办原型可用 Edge 或 Chrome 离线打开。先在对比页直接勾选子项，再点方案名查看完整待办页。顶栏 A～E 可切换极简清单、并排卡片、单步聚焦、步骤时间线和紧凑标签。点「分组」新建分组，点组名旁的「＋」在该组录入待办。原型不读写真实清单，刷新恢复示例，尚未接入安装版。在 `app` 目录运行 `npm.cmd run preview:todo` 可重新生成原型。

用量设计预览可独立离线打开。点击来源或模型查看相关会话，点会话核对每次调用的费用，按 Esc 返回。外框可切换缺价、读取失败与空列表。运行 `npm.cmd run preview:usage` 更新这份设计稿。它与正式预览分开保存设置，不读取本机 AI 会话。当前安装版保留九个页签。

在 Windows 上准备 Node.js、Rust x64 MSVC 工具链和 Visual Studio C++ 构建工具后，在仓库根目录运行以下命令可构建 NSIS 安装包。

```powershell
cd app
npm ci
npm run desktop -- build --bundles nsis
```

安装包位于 `app/src-tauri/target/release/bundle/nsis/`。安装完成后，可在 Windows 的「设置 → 应用 → 启动」中管理登录自启动。
