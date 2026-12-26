# 更新日志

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
