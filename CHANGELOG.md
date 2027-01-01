# 更新日志

## v0.6.0

- **品牌更名：产品统一更名为「人民的输入法」**——Windows 语言栏/TIP 显示名、COM 描述、安装程序标题与向导、卸载列表名称、设置中心标题与关于页、托盘提示与关于弹窗、五笔/拼音说明；macOS `人民的输入法.app`（CFBundleName/Executable）、Android 应用名同步更新
- 兼容说明：CLSID / PROFILE GUID、安装目录（`Shurufa`）、配置目录（`%APPDATA%\shurufa`）保持不变，直接覆盖安装即可保留配置与用户词库；安装程序会重新注册新的显示名并清理旧注册
- 版本号同步到 0.6.0（macOS Info.plist 版本号也更新到 0.6.0）

## v0.5.0

- **修复全拼候选排序（重要）**：输入 `zai` 时「障碍（zhang ai）」这类两字词靠「简拼 + 全拼」混合匹配压过精确单音节，导致「在」不在首位、全拼出现两字候选。现降低简拼权重、权重系数由 0.12 调为 0.08，并对「输入与整词全拼完全一致」额外加分；`zai` 首位恢复为「在」，`nihao` 首位为「你好」
- **新增快捷短语**：设置中心「快捷短语」页可添加/删除多条 `编码 → 整句`（如 `sh` → `社会你麻哥，未来无所不能`）；输入编码后候选栏首项直接出现短语，空格/数字上屏；配置存 `%APPDATA%\shurufa\phrases.txt`，保存即时生效
- **新增按键音效**：内嵌 Cherry MX 红轴 / 青轴 / 茶轴真实录音 WAV（MIT 许可，来自 Clacketier / Mechvibes），按键时用 `PlaySound` 异步播放，带随机按键变体；设置中心「音效」页可开关、选轴体、试听
- **新增五笔输入（86 版）**：内置 7.5 万条五笔 86 码表（MIT 许可，来自 WindInputDicts），`khlg`=中国、`dhfd`=在；设置中心「拼音方案」新增「五笔」，1–4 位字母编码、`1-9`/空格选词
- **新增自定义快捷键**：设置中心「快捷键」页可点击录制新的「切换中英文」组合键（默认 `Ctrl + Shift`），支持 Ctrl/Alt/Shift/Win 组合；配置热更新、即时生效
- **设置菜单「UI 设置」改为「皮肤」**，更通俗；菜单新增 快捷短语 / 音效 / 快捷键 页面，关于页补充资源署名
- 第三方位声明整理到 `THIRD_PARTY_NOTICES.md`（均为 MIT）

## v0.4.0

- **修复 Chrome 等应用打字几个词后卡死并自动退出（重要）**：TSF 回调里对「借用」的 COM 指针误用 `ComPtr::from_raw(...).clone()`，`clone()` 加的引用被临时对象析构抵消，实际每次按键多调用一次 `Release()`；`ITfContext` / `ITfThreadMgr` 引用计数被偷减，几次输入后上下文被提前释放、宿主进程崩溃。现改为 `ComPtr::add_ref_from_raw()` 正确加引用
- **修复 `ITfTextInputProcessorEx` 虚表缺槽**：补全继承自 `ITfTextInputProcessor` 的 `Activate` / `Deactivate` 槽位（之前 `ActivateEx` 位于第 4 槽，TSF 调用会读到错误函数指针）
- **编辑会话改堆分配 + 正确 COM 引用计数**（支持 TSF 异步调度，不再使用栈上临时对象），并改为 `TF_ES_ASYNCDONTCARE` 避免同步回调重入
- **按键路径不再同步写盘**：选词 / 上屏不再每次 `serialize_user + fs::write`；自动学习词库改为最多 20 秒节流保存一次，失活/卸载时强制落盘
- **FFI 边界加 `catch_unwind` 防护**，`panic` 策略改回 `unwind`：输入法内部异常不再直接带走宿主进程；release 优化级别调到 `opt-level = 2` 提升按键路径速度
- **现代样式改为等间距苹果胶囊**：外框圆角 = 窗高/2、内边距与项间距统一为 6px，每个候选项自身为独立胶囊（圆角 = 项高/2），数字与词在胶囊内水平、垂直居中；设置页预览同步更新
- **新增九键拼音（T9）**：设置中心「拼音方案」新增「九键」；用**右侧数字小键盘 2–9** 按九宫格映射输入（2=abc、3=def、4=ghi、5=jkl、6=mno、7=pqrs、8=tuv、9=wxyz），主键盘 1–9 仍用于选词；`pinyin_scheme = nine`

## v0.3.0

- **修复打字卡顿 / Chrome 输入几个字后自动退出（重要）**：完全版 6 万词条下，`Dictionary::upsert` 是线性查找，加载词库退化为 O(n²)；`Engine::recompute` 每次按键又对全量词条做堆分配动态规划。DLL 被加载到每个应用进程（含 Chrome 多进程），初始化与每次按键都造成秒级卡顿，宿主进程被判定无响应而退出。现改为哈希索引去重（O(n) 加载）、按首字母倒排索引缩小查询集、固定栈上 DP 表（零堆分配），并缓存候选栏 GDI 字体；完全版 release 下初始化 + 14 次按键合计 0.24s
- **修复候选栏固定在屏幕左上角**：`ITfContextView` 不能从 `ITfContext` 上 QueryInterface，必须通过 `ITfContext::GetActiveView()` 获取；此前该调用恒失败、光标矩形恒为 0，候选栏被放到 (0,0)。现正确取 `GetTextExt`，应用不给坐标时退回鼠标位置，绝不再落左上角
- **三种候选栏样式**：`现代`（深色胶囊窗体 + 绿色胶囊首选项）、`经典`（白底方框 + 蓝色拼音编码 + 红色首候选 + ‹ › 翻页）、`简约`（浅色圆角纯文字）。经典样式支持点击箭头与 `↑`/`↓` 翻页
- **设置中心 `shurufa-settings.exe`**：Win32 原生白色扁平窗口，灰色表头菜单、选中项白色（Wordpowered 风格），最右「关于」；三页——基本设置（全拼/微软双拼、候选数默认 5、模糊音、自动学习）、UI 设置（三样式卡片与预览）、关于（GitHub 地址、WorkBuddy & likeweixue、MIT）。配置存 `%APPDATA%\shurufa\config.toml`，**保存后即时生效**，无需重启输入法
- **双拼支持**：微软拼音双拼方案（`zh=v`、`ch=i`、`sh=u`、零声母 `o`，两键一音节），在设置里切换
- 状态条第 4 个按钮「设」与托盘菜单「打开设置」启动设置中心；安装程序内嵌并写出 `shurufa-settings.exe`，卸载时一并清理；`check.ps1 -Strict` 新增设置中心检查项
- 候选数默认从 9 改为 5；配置新增 `pinyin_scheme` / `ui_style` 字段并向下兼容旧配置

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
