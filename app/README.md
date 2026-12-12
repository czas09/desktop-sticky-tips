# Windows 桌面小贴士

适用 Windows 10 / 11 x64。使用 Tauri 2、Vue 3、TypeScript 和系统 WebView2，直接引入上级目录中的 `styles/theme-tokens.css` 与 `styles/components.css`。开发基线见上级目录中的《开发方案文档》。

## 试用

- 程序启动后出现在主显示器右侧，高度从工作区顶部延伸到底部，避开任务栏。拖动顶栏空白区移动窗口，拖宽到 720 个逻辑像素会并排显示待办和当前选中的提示词、网址、常用指令或字符。
- 顶栏的「−」会把主窗缩成可拖动的桌面小窗，点击「桌面小贴士」可展开。按 `Alt+Space` 可隐藏窗口或从桌面小窗、托盘呼出主窗。
- 深色外观使用暖黑与暗金渐变，浅色外观使用浅金色。首次启动默认选择深色。若该组合键被占用，程序会尝试备用组合键，实际组合键见底栏，可在设置里修改。也可以从 Windows 系统托盘显示窗口或退出程序。
- 启用贴边自动隐藏时，将顶栏拖到屏幕边缘并释放鼠标，窗口会留下一条窄边。鼠标移入窄边呼出，移开后收起。
- 待办支持回车录入与 `#标签`、双击编辑、快捷换色和完成后撤销。复制类卡片点击正文区即可复制，旁边的按钮用于管理条目。按住 `Shift` 点击含 `{{变量}}` 的提示词可填词后复制。
- 「启动」页签用图标卡片列出本机开发项目。点击卡片会在独立命令行窗口中启动服务，端口就绪后用默认浏览器打开网页；服务已在运行时只打开网页。项目清单（含图标路径）定义在 `src-tauri/src/launcher.rs` 的 `PROJECTS`，图标文件放在 `public/launch/`，新增项目只需追加一项。
- 「提醒」页签用来设置按日、按周、按月或一次性的定时提醒，类似手机闹钟。每条提醒包含名称、触发时刻、重复星期和一个开关；列表底部显示下一次触发的时间。到点时程序会弹出 Windows 系统通知，即使小窗已隐藏到托盘也会照常提醒，通知上带「稍后提醒」和「知道了」两个按钮。标题栏的铃铛按钮会立刻发一条测试通知，用来确认系统通知通道是否可用。提醒数据保存在本地 JSON 中，旧版本的数据文件没有提醒字段时会自动按空列表处理。
- 「字符」页提供 Emoji、字母和五角星。点击即可复制。在「管理字符」里可新建、重命名或删除分组，以及向选中分组添加或删除字符。字符库随本地数据保存。彩色五角星在支持富文本粘贴的应用中保留颜色，粘贴为纯文本时显示为 `🔴★` 等组合。
- 新建网址时可从剪贴板预填完整的 HTTP(S) 链接。应用尝试从公开站点读取标题和图标。内网、无响应或图标格式不支持的站点使用彩色首字徽章，收藏和浏览器打开功能仍可使用。

## 安装和登录自启动

运行 Windows x64 安装包即可为当前账户安装。安装会创建 Windows 登录启动快捷方式，卸载时会移除该快捷方式。安装后可在 Windows 的「设置 → 应用 → 启动」管理自启动。

构建正式版后，也可在 `app` 目录运行安装脚本 `powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install-startup.ps1 -Launch`。脚本把程序安装到当前用户的 `%LOCALAPPDATA%\Programs\DesktopStickyTips`，并创建当前用户的 Windows 启动快捷方式。安装后的程序继续使用现有的数据目录。可在 Windows 的「设置 → 应用 → 启动」关闭自启动。

## 数据

默认数据文件为 `%LOCALAPPDATA%\com.desktopstickytips.widget\sticky-tips.json`。首次使用会载入可编辑的示例。设置里的「选择」可以切换数据目录。目标目录为空时会写入当前数据，若已有 `sticky-tips.json` 则加载目标条目。原目录中的文件会保留。编辑后会立即排队写入本地 JSON，托盘「退出」会等待保存完成。若开机时自定义目录中的文件尚未同步或挂载，可在文件可用后点击「重试」。使用同步盘时，建议避免多个设备同时编辑同一份文件。

## 构建和复测

需要 Node.js、Rust x64 MSVC 工具链、Visual Studio C++ 构建工具、Windows SDK 和 WebView2 运行时。在 `app` 目录执行：

```powershell
npm ci
npm run desktop -- dev
npm run desktop -- build --no-bundle
```

可执行文件位于 `src-tauri/target/release/desktop-sticky-tips.exe`。执行 `npm run desktop -- build --bundles nsis` 可生成 Windows x64 安装包，产物位于 `src-tauri/target/release/bundle/nsis/`。

运行 `npm run dev` 后，可以用安装了 Playwright 的 Python 环境执行 `python tests/ui_smoke.py`；本机 Python 版本较低时，也可以用 Node 执行 `node tests/ui_smoke.mjs`（需要 `npm install --no-save playwright-core`）。两个脚本覆盖的用例一致。脚本使用隔离的 Edge 测试配置，验证录入、撤销、复制、变量替换、热区隔离、双栏阈值、主题及重载。运行 Rust 检查前执行 `npm run build`，然后在 `src-tauri` 执行 `cargo test --release --locked --features custom-protocol`。

## 验证记录

2026-12-02，在 Windows 10 x64（19045）和系统 WebView2 上构建并启动正式版。确认主窗以 380 × 570 逻辑像素停靠右侧，首次启动写出本地 JSON，`Alt+Space` 隐藏和呼出有效，右侧贴边收起后可悬停展开、移开收起。Edge 联测及 3 项 Rust 单元测试通过。Windows 11 磨砂效果待该系统实机验证。
