//! 五笔 86 输入：内置码表懒加载与编码前缀检索。
//!
//! 码表由 `scripts/build_wubi_dict.py` 从 WindInputDicts（MIT）生成，
//! 文件格式为 `编码<TAB>词语<TAB>权重`，首次使用五笔时才解析。

use std::sync::OnceLock;

const WUBI_DATA: &str = include_str!("../data/wubi86.txt");

#[derive(Clone, Copy)]
struct WubiEntry {
    code: &'static str,
    word: &'static str,
    weight: f32,
}

struct WubiDict {
    entries: Vec<WubiEntry>,
}

static DICT: OnceLock<WubiDict> = OnceLock::new();

fn dict() -> &'static WubiDict {
    DICT.get_or_init(|| {
        let mut entries: Vec<WubiEntry> = Vec::with_capacity(8192);
        for line in WUBI_DATA.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut cols = line.split('\t');
            let (Some(code), Some(word)) = (cols.next(), cols.next()) else {
                continue;
            };
            if code.is_empty() || word.is_empty() {
                continue;
            }
            let weight = cols
                .next()
                .and_then(|w| w.parse::<f32>().ok())
                .unwrap_or(10.0);
            entries.push(WubiEntry { code, word, weight });
        }
        entries.sort_unstable_by(|a, b| {
            a.code
                .cmp(b.code)
                .then(b.weight.total_cmp(&a.weight))
                .then(a.word.cmp(b.word))
        });
        entries.dedup_by(|a, b| a.code == b.code && a.word == b.word);
        WubiDict { entries }
    })
}

/// 一条五笔候选。
pub struct WubiCandidate {
    pub word: &'static str,
    pub code: &'static str,
    pub weight: f32,
    pub score: f64,
}

/// 内置码表条目数（测试用）。
pub fn entry_count() -> usize {
    dict().entries.len()
}

/// 按编码前缀检索五笔候选（编码 1-4 个小写字母）。
pub fn lookup(query: &str) -> Vec<WubiCandidate> {
    if query.is_empty()
        || query.len() > 4
        || !query.bytes().all(|b| b.is_ascii_lowercase())
    {
        return Vec::new();
    }
    let d = dict();
    let start = d.entries.partition_point(|e| e.code < query);
    let mut out: Vec<WubiCandidate> = Vec::new();
    for e in &d.entries[start..] {
        if !e.code.starts_with(query) {
            break;
        }
        let exact = e.code.len() == query.len();
        // 完整编码优先，前缀命中按覆盖比例排序，同分再按词频权重。
        let score = if exact {
            100.0
        } else {
            40.0 * query.len() as f64 / e.code.len() as f64
        } + e.weight as f64 * 0.5;
        out.push(WubiCandidate {
            word: e.word,
            code: e.code,
            weight: e.weight,
            score,
        });
    }
    out.sort_unstable_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then(b.weight.total_cmp(&a.weight))
            .then(a.code.cmp(b.code))
            .then(a.word.cmp(b.word))
    });
    out.truncate(200);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_table_loads() {
        assert!(entry_count() > 20_000);
    }

    #[test]
    fn exact_codes_match_common_words() {
        let hits = lookup("khlg");
        assert!(hits.iter().any(|c| c.word == "中国"));
        let hits = lookup("wqvb");
        assert!(hits.iter().any(|c| c.word == "你好"));
        let hits = lookup("dhfd");
        assert!(hits.iter().any(|c| c.word == "在"));
    }
}
