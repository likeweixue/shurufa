# 第三方资源声明

本项目源代码采用 MIT 许可证。以下第三方数据/资源同样采用 MIT 许可，随仓库一起分发：

## 词库与码表

### jieba 词频表 + pypinyin（完全版拼音词库）
- 用途：生成 `crates/core/data/builtin_full.txt` 的词频与拼音注音
- 仓库：https://github.com/fxsjy/jieba 、https://github.com/mozillazg/python-pinyin
- 许可证：MIT

### 清风输入法词库源数据（WindInputDicts，五笔 86 码表）
- 用途：生成 `crates/core/data/wubi86.txt`（由 `scripts/build_wubi_dict.py` 构建）
- 仓库：https://github.com/huanfeng/WindInputDicts
- 许可证：MIT（Copyright (c) 2026 WindInput contributors, Copyright (c) Kyle Bing）
- 来源说明：派生自 https://github.com/KyleBing/rime-wubi86-jidian（MIT）

## 键盘音效

### Clacketier / Mechvibes 机械键盘实录
- 位置：`platforms/windows/assets/sounds/mx-{red,blue,brown}/*.wav`
- 仓库：https://github.com/vipulgupta2048/clacketier
- 原始音源：Mechvibes `cherrymx-{blue,brown,red}-abs`（https://github.com/hainguyents13/mechvibes）
- 许可证：MIT（Copyright (c) 2026 Hải Nguyễn，完整文本见 `platforms/windows/assets/sounds/LICENSE`）
