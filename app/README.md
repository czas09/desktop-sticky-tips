# Windows 桌面小贴士

适用 Windows 10 / 11 x64。使用 Tauri 2、Vue 3、TypeScript 和系统 WebView2。布局、样式变量、组件示例与验收清单见[前端界面与交互设计指引](../前端界面与交互设计指引.md)。

## 试用

- 程序启动后出现在主显示器右侧，高度从工作区顶部延伸到底部，避开任务栏。拖动顶栏空白区移动窗口，拉宽后仍保持单栏。点击左上角标题可查看页签及快捷键，按 `Alt+数字键` 依照可见顺序切换。
- 顶栏的「−」会把主窗缩成可拖动的桌面小窗，点击「桌面小贴士」可展开。按 `Alt+Space` 可隐藏窗口或从桌面小窗、托盘呼出主窗。
- 深色外观使用暖黑与暗金渐变，浅色外观使用浅金色。首次启动默认选择深色。若该组合键被占用，程序会尝试备用组合键，实际组合键见底栏，可在设置里修改。也可以从 Windows 系统托盘显示窗口或退出程序。
- 启用贴边自动隐藏时，将顶栏拖到屏幕边缘并释放鼠标，窗口会留下一条窄边。鼠标移入窄边呼出，移开后收起。
- 待办支持回车录入与 `#标签`、双击编辑、快捷换色和完成后撤销。提示词、网址、常用指令和路径按各自的分类管理。点标题复制原文，指令还可以逐行复制。提示词编辑器里可插入 `{{变量}}`，保存后点「填变量」或按住 `Shift` 点标题即可填写。
- 「启动」页签默认显示「暂无项目」。项目清单由桌面端 [launcher.rs](src-tauri/src/launcher.rs) 中的 `PROJECTS` 定义。配置项目并重新构建后，点击项目卡片会在独立命令行窗口中启动服务，端口就绪后用默认浏览器打开网页。服务已在运行时只打开网页。
- 「提醒」支持按周、每月或仅一次，按周可选每天。顶部显示下一次提醒，点行编辑，右侧开关控制启停。同日改到更晚的时间仍会触发。休眠错过的提醒可在一小时内补发，包括跨午夜的情况。隐藏到托盘后仍可收到 Windows 通知，通知上有「稍后提醒」和「知道了」。工具栏的铃铛可以发送测试通知。
- 「字符」单击即可复制，成对标点占一键。最近使用保留本次会话的六项。可在「管理字符」里编辑分组和字符。彩色五角星在支持富文本粘贴的应用中保留颜色，粘贴为纯文本时显示为 `🔴★` 等组合。
- 「Git」点提交进入页内详情，点文件查看差异，按 Esc 或点「返回泳道图」回到原提交。
- 新建网址时先从本机浏览器读取当前页的地址和标题。无法识别时，仅从剪贴板预填 HTTP(S) 地址，名称手动填写。预填和取消都不会访问该地址。成功保存后，桌面版才会在网址页尝试从公开站点获取图标。内网、无响应或图标格式不支持的站点使用彩色首字徽章，收藏和浏览器打开功能仍可使用。

## 安装和登录自启动

运行 Windows x64 安装包即可为当前账户安装。安装会创建 Windows 登录启动快捷方式，卸载时会移除该快捷方式。安装后可在 Windows 的「设置 → 应用 → 启动」管理自启动。

构建正式版后，也可在 `app` 目录运行安装脚本 `powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install-startup.ps1 -Launch`。脚本把程序安装到当前用户的 `%LOCALAPPDATA%\桌面小贴士`，并创建当前用户的 Windows 启动快捷方式。安装后的程序继续使用现有的数据目录。可在 Windows 的「设置 → 应用 → 启动」关闭自启动。

## 数据

桌面版将条目和设置保存在本地 `sticky-tips.sqlite3`，首次使用会载入可编辑的示例。在「设置 → 数据」中可以导出备份或选择数据目录。切换前会提示目标目录的数据情况以及 MCP 授权重置。空目录会复制当前库，已有数据库会加载目标库，旧版 JSON 数据会迁移后加载。托盘「退出」会等待保存完成。部署更新也会请求保存退出，有编辑框或未提交的草稿时会暂停，保存失败或退出超时不会替换程序。首次从不支持更新请求的版本升级，请先从托盘退出。若开机时自定义目录尚未挂载，可在目录可用后点击「重试」。

## 构建和复测

需要 Node.js、Rust x64 MSVC 工具链、Visual Studio C++ 构建工具、Windows SDK 和 WebView2 运行时。在 `app` 目录执行：

```powershell
npm ci
npm run desktop -- dev
npm run desktop -- build --no-bundle
```

可执行文件位于 `src-tauri/target/release/desktop-sticky-tips.exe`。执行 `npm run desktop -- build --bundles nsis` 可生成 Windows x64 安装包，产物位于 `src-tauri/target/release/bundle/nsis/`。

运行 `npm run dev` 后，用安装了 Playwright 的 Python 环境执行 `python tests/ui_smoke.py`、`python tests/tabs_smoke.py` 和 `python tests/settings_smoke.py`。脚本使用隔离的 Edge 页面验证单栏布局、主题、操作区域、剪贴板、变量填写、分类持久化和设置。基础界面用例也可以用 Node 执行 `node tests/ui_smoke.mjs`（需要 `npm install --no-save playwright-core`）。运行 Rust 检查前执行 `npm run build`，然后在 `src-tauri` 执行 `cargo test --release --locked --features custom-protocol`。

在仓库根目录运行 `pwsh -NoProfile -File .\app\tests\deploy_smoke.ps1` 验证部署流程。测试使用模拟进程与临时文件，不替换已安装的程序。

## 验证记录

2026-12-02，在 Windows 10 x64（19045）和系统 WebView2 上构建并启动正式版。确认主窗以 380 × 570 逻辑像素停靠右侧，首次启动写出本地 JSON，`Alt+Space` 隐藏和呼出有效，右侧贴边收起后可悬停展开、移开收起。Edge 联测及 3 项 Rust 单元测试通过。Windows 11 磨砂效果待该系统实机验证。
