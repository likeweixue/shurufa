#!/usr/bin/env python3
"""生成「完全版」内置词库 crates/core/data/builtin_full.txt。

数据来源（均为 MIT 许可，可自由再分发）：
- jieba 词频表 (https://github.com/fxsjy/jieba) —— 词条与词频
- pypinyin (https://github.com/mozillazg/python-pinyin) —— 词组拼音标注

用法：
    PYTHONPATH=/path/to/pypinyin:/path/to/jieba python3 scripts/build_full_dict.py
"""

from __future__ import annotations

import math
import re
import sys
from pathlib import Path

try:
    from pypinyin import Style, lazy_pinyin
except ImportError as exc:
    sys.exit("请先安装 pypinyin 与 jieba：pip install pypinyin jieba\n" + str(exc))

ROOT = Path(__file__).resolve().parent.parent
CORE = ROOT / "crates" / "core"
DICT_JIEBA = Path(sys.path[-1])  # 由调用方通过 PYTHONPATH 指定，下面做自动查找
PY_DIR = Path("/tmp/shurufa_py")


def find_jieba_dict() -> Path:
    for base in [PY_DIR, *[Path(p) for p in sys.path if p]]:
        candidate = base / "jieba" / "dict.txt"
        if candidate.is_file():
            return candidate
    sys.exit("找不到 jieba/dict.txt，请设置 PYTHONPATH 指向已安装 jieba 的目录")


def load_syllables() -> set[str]:
    src = (CORE / "src" / "pinyin.rs").read_text(encoding="utf-8")
    block = src.split("pub const SYLLABLES: &[&str] = &[", 1)[1].split("];", 1)[0]
    return set(re.findall(r'"([a-z]+)"', block))


def main() -> None:
    syllables = load_syllables()
    dict_path = find_jieba_dict()
    lite = (CORE / "data" / "builtin.txt").read_text(encoding="utf-8")
    existing = set()
    for line in lite.splitlines():
        if not line or line.startswith("#"):
            continue
        cols = line.split("\t")
        if len(cols) >= 2:
            existing.add(cols[1])

    han = re.compile(r"^[\u4e00-\u9fff]{2,6}$")
    raw: list[tuple[int, str]] = []
    with dict_path.open(encoding="utf-8") as f:
        for line in f:
            parts = line.split()
            if len(parts) < 2:
                continue
            word, freq = parts[0], int(parts[1])
            if freq < 30 or not han.match(word) or word in existing:
                continue
            raw.append((freq, word))
    # 词频降序，取前 N 条
    raw.sort(key=lambda x: -x[0])
    selected = raw[:100_000]
    max_freq = selected[0][0] if selected else 1

    out_lines = [
        "# 输入法 · 完全版内置词库（自动生成）",
        "# 数据：jieba 词频表 + pypinyin 词组拼音（均为 MIT 许可）",
        "# 格式：拼音<TAB>词语<TAB>权重",
    ]
    for line in lite.splitlines():
        if line and not line.startswith("#"):
            out_lines.append(line)

    skipped = 0
    for freq, word in selected:
        py = lazy_pinyin(word, style=Style.NORMAL, errors="ignore")
        if len(py) != len(word) or any(s not in syllables for s in py):
            skipped += 1
            continue
        # log 缩放映射到 [110, 620]，不压过轻量版高频核心词
        weight = 110.0 + 510.0 * (math.log(freq) - math.log(30)) / (
            math.log(max_freq) - math.log(30)
        )
        out_lines.append(f"{' '.join(py)}\t{word}\t{weight:.1f}")

    target = CORE / "data" / "builtin_full.txt"
    target.write_text("\n".join(out_lines) + "\n", encoding="utf-8")
    print(f"已生成 {target}：{len(out_lines) - 3} 条（跳过 {skipped} 条），"
          f"{target.stat().st_size / 1024:.1f} KB")


if __name__ == "__main__":
    main()
