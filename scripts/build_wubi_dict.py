#!/usr/bin/env python3
"""从清风输入法词库源数据（WindInputDicts, MIT）生成五笔 86 词典。

用法：
    python3 scripts/build_wubi_dict.py --src /path/to/WindInputDicts

源仓库：https://github.com/huanfeng/WindInputDicts（MIT，派生自 KyleBing/rime-wubi86-jidian）
输出：crates/core/data/wubi86.txt，格式为 `编码\\t词语\\t权重`。
"""
from __future__ import annotations

import argparse
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "crates/core/data/wubi86.txt"


def parse_rows(path: Path):
    """解析 rime dict.yaml：跳过文件头、注释与 ## 分组行，返回 TAB 分隔列。"""
    rows = []
    if not path.exists():
        return rows
    text = path.read_text(encoding="utf-8")
    in_header = False
    for raw in text.splitlines():
        line = raw.strip("\ufeff").rstrip()
        if not line:
            continue
        if line.strip() == "---":
            in_header = True
            continue
        if line.strip() == "...":
            in_header = False
            continue
        if in_header or line.lstrip().startswith("#") or line.startswith("##"):
            continue
        if "\t" not in line:
            continue
        rows.append([c.strip() for c in line.split("\t")])
    return rows


def is_cjk(ch: str) -> bool:
    return "\u4e00" <= ch <= "\u9fff"


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--src", required=True, help="WindInputDicts 仓库根目录")
    ap.add_argument("--out", default=str(OUT))
    args = ap.parse_args()
    src = Path(args.src)

    # 1. 单字：text, code, weight[, stem]（同一字会有简码/全码多行）
    #    full_code[char] 取最长编码，作为词组编码规则的依据。
    full_code: dict[str, str] = {}
    entries: dict[tuple[str, str], int] = {}

    def add(code: str, word: str, weight: int) -> None:
        code = code.strip().lower()
        word = word.strip()
        if not code or not word or not code.isascii() or not code.isalpha():
            return
        key = (code, word)
        if weight > entries.get(key, 0):
            entries[key] = weight

    char_files = [
        "schemes/wubi86/chars/level1.dict.yaml",
        "schemes/wubi86/chars/level2.dict.yaml",
        "schemes/wubi86/chars/level3.dict.yaml",
    ]
    for rel in char_files:
        for cols in parse_rows(src / rel):
            if len(cols) < 2:
                continue
            text, code = cols[0], cols[1].lower()
            try:
                weight = int(float(cols[2])) if len(cols) > 2 and cols[2] else 10
            except ValueError:
                weight = 10
            add(code, text, weight)
            if len(text) == 1 and is_cjk(text):
                prev = full_code.get(text)
                if prev is None or len(code) > len(prev):
                    full_code[text] = code

    # 2. 词组：text, weight（权重可空）
    word_files = [
        "words/base.dict.yaml",
        "words/extra.dict.yaml",
    ]
    word_weights: dict[str, int] = {}
    skipped = 0
    for rel in word_files:
        for cols in parse_rows(src / rel):
            word = cols[0]
            if len(word) < 2:
                continue
            weight = 10
            if len(cols) > 1 and cols[1]:
                try:
                    weight = int(float(cols[1]))
                except ValueError:
                    weight = 10
            # 只保留纯汉字词组，编码由单字全码按五笔 86 规则推出
            if not all(is_cjk(c) for c in word):
                skipped += 1
                continue
            codes = [full_code.get(c) for c in word]
            if any(c is None for c in codes):
                skipped += 1
                continue
            if len(word) == 2:
                code = codes[0][:2] + codes[1][:2]
            elif len(word) == 3:
                code = codes[0][:1] + codes[1][:1] + codes[2][:2]
            else:
                code = codes[0][:1] + codes[1][:1] + codes[2][:1] + codes[-1][:1]
            if len(code) < 2:
                continue
            add(code, word, weight)
            w = word_weights.get(word, 0)
            if weight > w:
                word_weights[word] = weight

    # 3. 规则推不出的特殊编码（容错码、简码词、符号等）
    overrides = "schemes/wubi86/overrides.dict.yaml"
    for cols in parse_rows(src / overrides):
        if len(cols) < 2:
            continue
        text, code = cols[0], cols[1]
        weight = 10
        if len(cols) > 2 and cols[2]:
            try:
                weight = int(float(cols[2]))
            except ValueError:
                weight = 10
        add(code, text, weight)

    extra_codes = "schemes/wubi86/extra_codes.dict.yaml"
    for cols in parse_rows(src / extra_codes):
        if len(cols) < 2:
            continue
        text, code = cols[0], cols[1]
        add(code, text, word_weights.get(text, 15))

    # 4. 输出
    out = Path(args.out)
    lines = [
        "# 输入法 · 五笔 86 码表（自动生成）",
        "# 数据：清风输入法词库源数据 WindInputDicts（MIT）",
        "#   https://github.com/huanfeng/WindInputDicts",
        "# 派生自 KyleBing/rime-wubi86-jidian（MIT）",
        "# 格式：编码<TAB>词语<TAB>权重",
    ]
    for (code, word), weight in sorted(entries.items()):
        lines.append(f"{code}\t{word}\t{weight}")
    out.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"写出 {out}：{len(entries)} 条，{out.stat().st_size / 1024:.0f} KB（跳过未编码词组 {skipped} 个）")


if __name__ == "__main__":
    main()
