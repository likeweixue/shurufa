# 更新日志

## v0.1.3

- Windows 安装包新增 ASCII 入口 `install.bat` / `uninstall.bat` / `check.bat`，避免非中文系统或解压工具下中文文件名乱码
- 修复 `ITfEditSession::QueryInterface` 对 `IID_IUnknown` 的返回，符合 COM 规范
- 修复 Release 发布任务缺少 `checkout` 步骤导致 `gh release create` 报错；发布流水线不再被 macOS runner 排队阻塞

## v0.1.2

- 修复 Windows 输入法安装：改为通过官方 TSF COM 接口在 HKLM 注册 TIP 与类别，
  并调用 `input.dll!InstallLayoutOrTip` / 用户语言列表把输入法加入 Win+空格 切换列表
- 新增 `安装输入法.bat` / `卸载输入法.bat` / `检查安装.bat`，双击即可运行（自动提权，绕过执行策略）
- PowerShell 脚本统一添加 UTF-8 BOM，避免中文显示名称乱码
- 命令行工具可执行文件由 `shurufa` 更名为 `shurufa-cli`，避免误当成系统输入法运行

## v0.1.1

- Windows 宿主升级为完整 TSF 文本服务：实现 `DllGetClassObject` / `IClassFactory`、
  `ITfTextInputProcessor` / `ITfTextInputProcessorEx`、`ITfKeyEventSink`、
  `ITfThreadMgrEventSink` 与 `ITfCompositionSink`
- 支持在任意 TSF 应用中内联显示拼音编码、上屏候选词、退格/取消/数字选词与自动学习
- 新增仿原生黑色圆角候选栏（绿色高亮首候选，支持鼠标点击选词）
- 新增 `install.ps1` / `uninstall.ps1` 用户级安装卸载脚本（无需管理员权限）
- Release 的 Windows 产物改为可直接安装的 `shurufa-windows.zip`

## v0.1.0

- 建立 Rust workspace：`shurufa-core`（纯 Rust 零第三方依赖）与 `shurufa-cli`
- 内置 411 个标准普通话音节、2200+ 词条（常用单字 + 高频词）
- 支持全拼、简拼、混合输入、前缀匹配与可配置模糊音
- 本地用户词库自动学习、`config.toml` 配置、纯文本词库导入导出
- 提供 C ABI（`crates/core/include/shurufa.h`）供各平台宿主调用
- macOS InputMethodKit 宿主 `输入法.app`（本地编译验证通过）
- Android `InputMethodService` + JNI + Gradle 工程
- Windows TSF 注册表与核心会话模块
- iOS 自定义键盘扩展源码
- GitHub Actions CI（多平台测试与构建）与 tag 触发的 Release 自动发布
