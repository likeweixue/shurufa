# 人民的输入法

> 轻量、离线、单机的跨平台拼音输入法。不登录、不联网、不收集任何输入内容，装好就能用。

由 **WorkBuddy** 与 **likeweixue** 联合开发 · MIT License · 仓库：<https://github.com/likeweixue/shurufa>

## 为什么做这个

- **穷，买不起服务器**：没有账号系统、没有云端同步、没有网络请求，所有词频与输入习惯只保存在本机。
- **轻量**：核心引擎纯 Rust、零第三方依赖，Release 静态库数百 KB，输入延迟亚毫秒级。
- **安装即用**：一套核心引擎 + 各平台原生薄宿主，各自打包成系统输入法插件 / 应用。
- **开源可改**：词库、配置、用户词典都是纯文本，随时备份、导入、手工编辑。

## 架构

```text
                    ┌───────────────────────────────┐
                    │   shurufa-core（纯 Rust 零依赖） │
                    │  拼音解析 · 词库 · 排序 · 学习   │
                    │  配置 · 离线用户词典             │
                    └──────────────┬────────────────┘
                                   │ C ABI (crates/core/include/shurufa.h)
        ┌──────────────┬───────────┼──────────────┬──────────────┐
        ▼              ▼           ▼              ▼              ▼
  macOS IME      Windows TSF   Android IME    iOS 键盘扩展    CLI / 工具
  InputMethodKit COM+候选栏    JNI + Service  UIInputVC      shurufa-cli
```

| 模块 | 路径 | 说明 |
| --- | --- | --- |
| 核心引擎 | `crates/core` | 纯 Rust，411 个标准音节；轻量版 2,200+ 词条 / 完全版 60,000+ 词条（`full-dict`），C FFI |
| 命令行工具 | `crates/cli` | 候选查询、模拟输入、用户词与词库管理 |
| macOS 宿主 | `platforms/macos` | InputMethodKit 插件，Swift 直接链接静态库 |
| Windows 宿主 | `platforms/windows` | 原生 TSF COM 文本服务 + 三样式候选栏 + 白色方角状态条 / 托盘图标 + 快捷短语 / 键盘音效 / 五笔 / 九键 / 自定义快捷键 + 原生 exe 安装/卸载程序与设置中心 |
| Android 宿主 | `platforms/android` | Kotlin `InputMethodService` + JNI 适配层 |
| iOS 宿主 | `platforms/ios` | Swift 自定义键盘扩展 + 核心静态库构建脚本 |
| 自动构建 | `.github/workflows` | CI 多平台测试构建；打 `v*` tag 自动发 Release |

## 平台进度

| 平台 | 状态 | 说明 |
| --- | --- | --- |
| 命令行 / 核心库 | 可用 | 全拼、简拼、混合输入、模糊音、自动学习均已通过单元测试 |
| macOS | 可编译、可安装 | 静态链接的自包含 `人民的输入法.app`，本地与 CI 均构建通过；系统设置中启用即可 |
| Android | 可安装 | Kotlin IME + JNI + Gradle，CI 自动构建 arm64-v8a APK |
| Windows | 可安装 | 原生 TSF 输入法（内联编码 + 跟随光标的三样式候选栏 + 白色方角状态条 / 托盘图标 + 设置中心），双击 exe 图形安装程序即可，支持「应用和功能」干净卸载 |
| iOS | 源码就绪 | 自定义键盘扩展源码；受系统限制需 Xcode 打包签名，无法替代系统输入法 |

> iOS 系统不允许第三方安装系统级输入法，只能提供在指定 App 内手动切换的自定义键盘；这不是实现问题，而是平台限制。

## 快速开始

### 编译核心与命令行工具

```bash
cargo test --workspace
cargo build --release -p shurufa-cli
./target/release/shurufa-cli nihao        # 查询候选
./target/release/shurufa-cli              # 交互式模拟输入
```

> 注意：`shurufa-cli` 只是终端里的候选查询/词库管理工具，**不是系统输入法**；系统输入法请安装下方对应平台的插件。

常用子命令：

```bash
shurufa-cli add 输入法 shurufa            # 添加用户词
shurufa-cli import my_dict.txt            # 导入外部词库
shurufa-cli dict                          # 查看词库统计
shurufa-cli dict ni                       # 按拼音前缀检索
shurufa-cli config --fuzzy off --page 9   # 修改配置
shurufa-cli path                          # 显示本地数据目录
```

### macOS 安装

```bash
./platforms/macos/build.sh
./platforms/macos/install.sh
```

然后在「系统设置 → 键盘 → 人民的输入法」中点击「+」添加「人民的输入法」，按 `Ctrl + Space` 切换。
快捷键：数字 `1-9` 选词、`Space` / `Return` 选首候选、`↑/↓` 翻页、`Backspace` 退格、`Esc` 取消。

### Android 构建

在装有 Android SDK/NDK 的环境：

```bash
rustup target add aarch64-linux-android
# 1. 构建 libshurufa_core.so 并放入 platforms/android/app/src/main/jniLibs/arm64-v8a/
# 2. cd platforms/android && gradle assembleDebug
```

安装 APK 后在「系统设置 → 键盘 → 管理键盘」中启用「人民的输入法」。

### Windows 安装

从 Release 下载 **exe 安装程序**（不要下 `shurufa-cli-windows-x64.zip`，那是命令行工具）：

| 安装包 | 词库 | 说明 |
| --- | --- | --- |
| `shurufa-setup-lite.exe` | 轻量版 · 约 2,200 条 | 约 500KB，装完即用 |
| `shurufa-setup-full.exe` | 完全版 · 约 60,000 条 | 约 1.5MB，覆盖常见词与专业词汇 |

双击后按三步向导操作：介绍 → MIT 许可证（直接下一步，无需勾选同意）→ 选择安装位置 → 安装；程序会自动请求管理员权限完成系统注册。

> 装过 v0.2.2 及更早版本建议先卸载旧版再装（新安装程序也会自动清理旧注册）。安装后可用 `dist\check.bat` 或 `check.ps1 -Strict` 核对注册状态。

- 装好后按 `Win + 空格` 切换到「中文(简体，中国) → 人民的输入法」；若列表未立即刷新，注销并重新登录一次
- 输入拼音：编码内联显示在光标处，候选栏**跟随光标**弹出；三种样式在设置中心切换——`现代`（深色胶囊外框 + 等间距独立胶囊候选项，选中项绿色胶囊）、`经典`（白底方框 + 蓝色编码 + 红色首候选 + ‹ › 翻页）、`简约`（浅色圆角纯文字）
- 屏幕右下角显示**白色方角常驻状态条**，四个蓝色图标按钮：中/英切换、中文标点开关、打开本地词库目录、**设置**；可拖动位置、悬停高亮。通知区同时保留白色方块托盘图标（「中」/「A」）
- 点状态条「设」或托盘菜单「打开设置」启动设置中心：灰色表头菜单、选中白色，页面包括 基本设置（全拼 / 微软双拼 / 九键 / 五笔、候选数默认 5、模糊音、自动学习）、皮肤（三样式预览）、快捷短语、音效、快捷键、关于；**保存后即时生效**，无需重启
- **快捷短语**：在设置中心「快捷短语」添加 `编码 → 文本`（如 `sh` → `社会你麻哥，未来无所不能`），输入编码后候选栏首项直接出现整句，空格 / 数字上屏
- **按键音效**：内嵌 Cherry MX 红轴 / 青轴 / 茶轴实录（MIT），设置中心「音效」可开关、切换轴体、试听；按键被输入法接收时异步播放
- **五笔 86**：设置中心切到 `五笔` 后按 1–4 位五笔编码输入（如 `khlg`=中国、`dhfd`=在、`wqvb`=你好），内置 7.5 万条码表；`1-9` / 空格选词
- **九键（T9）**：切到 `九键` 方案后，用**右侧数字小键盘 2–9** 输入（2=abc、3=def、4=ghi、5=jkl、6=mno、7=pqrs、8=tuv、9=wxyz，`64`=ni、`64426`=nihao）；主键盘 `1-9` 仍用于选词，`Space` 选首候选、`Backspace` 退格、`Esc` 取消
- **快捷键**：设置中心「快捷键」可点击录制新的「切换中英文」组合键，默认 `Ctrl + Shift`（与系统切换输入法习惯一致；若与系统热键冲突可在语言设置中关闭）
- 中文标点态开启时，`,` `.` `;` 等标点直接上屏全角（`，。；`），Shift 组合键与拼音拼写中不拦截
- `Space` / `1-9` 选词、`↑` / `↓` 翻页、`Enter` 上屏原始拼音、`Backspace` 退格、`Esc` 取消
- **卸载**：到「设置 → 应用 → 安装的应用」中卸载「人民的输入法」，或双击安装目录下的 `uninstall.exe`；无后台常驻进程、无残留服务

自行构建：

```powershell
.\platforms\windows\build.ps1
# 产物：platforms/windows/target/release/shurufa-setup-lite.exe 与 shurufa-setup-full.exe
# 同时生成脚本版 dist/（install.bat / uninstall.bat / check.bat）供高级用户使用
```

完全版词库可用 `scripts/build_full_dict.py` 从 MIT 许可的 jieba 词频表与 pypinyin 重新生成；五笔码表可用 `scripts/build_wubi_dict.py` 从 MIT 许可的 WindInputDicts 重新生成（详见 `THIRD_PARTY_NOTICES.md`）。

## 词库与本地数据

默认数据目录（可用 `SHURUFA_DATA_DIR` 覆盖）：

| 平台 | 默认路径 |
| --- | --- |
| macOS / Linux | `~/.config/shurufa` |
| Windows | `%APPDATA%\shurufa` |
| Android | App 私有 `files/shurufa` |

目录内文件：

- `config.toml`：模糊音、每页候选数、自动学习、英文模式、拼音方案、候选栏样式、音效、快捷键
- `user_dict.txt`：用户词库，UTF-8 纯文本，格式 `拼音(音节空格分隔)\t词\t权重`，可直接手工编辑
- `phrases.txt`：快捷短语，格式 `编码\t文本`，可直接手工编辑

支持全拼、简拼、混合输入（如 `nihao`、`nh`、`nih`），以及 `zh/z`、`ch/c`、`sh/s`、`in/ing`、`en/eng`、`ang/an`、`n/l` 模糊音（可在配置中关闭）。

## 路线图

- [x] 离线拼音核心引擎、用户词库、C ABI
- [x] macOS InputMethodKit 插件与命令行工具
- [x] GitHub Actions CI 与 Release 自动构建
- [x] Windows TSF `ITfTextInputProcessor` / `ITfKeyEventSink` 实现与候选栏
- [ ] Android 候选翻页、符号与中英混输快捷键
- [ ] iOS 键盘扩展 Xcode 工程与签名打包
- [ ] 更大规模开源词库导入工具与词频调优
- [ ] 皮肤/候选栏样式、快捷输入与自定义短语
- [x] Windows 快捷短语、键盘音效、五笔 86、自定义快捷键

## 贡献

欢迎提 Issue 与 PR。词库纠错、平台适配、性能优化都是非常有价值的方向。

## 许可

[MIT](LICENSE) © 2026 machnagsheng · WorkBuddy & likeweixue
