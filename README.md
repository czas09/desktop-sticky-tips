# Windows 桌面小贴士

一个适用于 Windows 10 / 11 x64 的桌面小窗。它把待办、提示词、网址收藏、常用指令和可自定义分组的字符库放在同一个窗口中，条目和设置保存在本地。应用基于 Tauri 2、Vue 3 和 TypeScript。

- [应用说明与构建步骤](app/README.md)
- [开发方案](开发方案文档.md)
- [界面预览](demo/preview.html)

在 Windows 上准备 Node.js、Rust x64 MSVC 工具链和 Visual Studio C++ 构建工具后，在仓库根目录运行以下命令可构建 NSIS 安装包。

```powershell
cd app
npm ci
npm run desktop -- build --bundles nsis
```

安装包位于 `app/src-tauri/target/release/bundle/nsis/`。安装完成后，可在 Windows 的「设置 → 应用 → 启动」中管理登录自启动。
