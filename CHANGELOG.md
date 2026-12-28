# 更新日志

## v0.2.2

- **修复安装后输入法不生效（重要）**：安装程序 `Guid::parse()` 只按固定位置解析裸 GUID，却传入了带花括号的 CLSID / Profile 字符串，导致 `ITfInputProcessorProfiles::Register`、`AddLanguageProfile`、`EnableLanguageProfile` 与 `ITfCategoryMgr::RegisterCategory` 全部注册到错位 GUID 上；只有 `InstallLayoutOrTip` 用的是正确字符串，因此切换列表里能看到「输入法」但系统实际加载不了 TSF DLL。现兼容花括号格式并新增单元测试
- 安装改为幂等：注册前先清理一次旧注册，覆盖安装 / 重复安装不会留下失效项
- **修复安装向导按钮文字白底**：`DrawTextW` 未设置透明背景，白色文字被默认白色矩形盖住导致绿色按钮只剩白块；许可证页也一并清晰
- **简化许可证界面**：移除只读文本框的灰色背景、边框线与滚动条，改为直接在白色面板上绘制许可证正文
- **CI 真机验证 exe 注册路径**：新增 `--silent` 静默注册模式与 `check.ps1 -Strict` 严格诊断；CI 现在直接运行 exe 安装程序并断言 DLL / COM / TSF 配置 / 键盘类别 / 用户启用列表全部 OK，不再只验证 PowerShell 脚本路径
- 升级提示：装过 v0.2.0 / v0.2.1 的建议先卸载旧版再安装本版（新安装程序也会自动清理旧注册）

## v0.2.1

- **新增常驻输入法状态条**：白色方角置顶小面板，四个蓝色图标按钮——中/英切换、中文标点开关、打开本地词库目录、关于；支持鼠标悬停高亮与拖动位置，不启动额外进程，与托盘图标并存
- **中文标点开关**：中文态下把常用标点键直接上屏为全角标点（`，。；、【】‘·`），Shift 组合键与拼音拼写中自动透传，不干扰正常输入
- 托盘菜单同步加入「切换为中文/英文标点」

## v0.2.0

- **修复严重崩溃**：Windows COM 对象创建时 `Box` 提前释放导致 TSF 拿到悬垂指针，切换输入法会黑屏/卡死；同时修复候选栏把 HWND 当成对象指针的错误，移除未实现接口所需的 TSF 能力类别
- **新增轻量版 / 完全版**：轻量版保留 2,237 条内置词库；完全版内置 60,000+ 词条（数据源 jieba + pypinyin，均为 MIT 许可），由 `full-dict` 编译特性切换
- **Windows 改用原生 exe 图形安装程序**：白色方角带阴影面板，三步向导（介绍含 GitHub 地址与开发者署名 → MIT 许可证直接下一步 → 选择安装位置），自动提权完成 HKLM COM/TSF 注册；提供 `shurufa-setup-lite.exe` 与 `shurufa-setup-full.exe`
- **干净卸载**：安装程序自身复制为 `uninstall.exe`，登记到「应用和功能」，卸载时清理 TSF 注册、用户输入法列表、注册表项与程序文件，无后台常驻进程
- **任务栏状态图标**：白色方块蓝色「中 / A」托盘图标，左键菜单支持中英文切换、打开本地词库目录、关于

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
