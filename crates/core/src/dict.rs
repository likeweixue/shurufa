//! 词库加载、解析、导入与用户词库持久化。
//!
//! 词库文件为纯 UTF-8 文本，便于用户直接查看和手工编辑：
//! ```text
//! ni hao	你好	100
//! shurufa	输入法	680
//! ```

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::Path;

use crate::pinyin::{is_syllable, normalize_input, split_syllables};

/// 内置词库：默认轻量版（约 2,200 条）；启用 `full-dict` 时编译完全版（约 6 万条）。
#[cfg(feature = "full-dict")]
pub const BUILTIN_DICT: &str = include_str!("../data/builtin_full.txt");
#[cfg(not(feature = "full-dict"))]
pub const BUILTIN_DICT: &str = include_str!("../data/builtin.txt");

/// 一条词库记录。
#[derive(Clone, Debug)]
pub struct Entry {
    pub word: String,
    pub syllables: Vec<String>,
    pub weight: f64,
    pub user: bool,
}

impl Entry {
    pub fn pinyin(&self) -> String {
        self.syllables.join(" ")
    }
}

/// 词典：内置词库 + 用户词库。
///
/// 建立三份索引避免完全版（6 万条）在加载与每次按键时的线性扫描：
/// - `by_key` 让导入/去重成为 O(1)，消除 O(n²) 初始化；
/// - `by_initial` 让候选查询只需扫描与首字母相关的词条；
/// - `by_word` 让自动学习按词定位。
#[derive(Clone, Debug)]
pub struct Dictionary {
    entries: Vec<Entry>,
    /// 用户自动学习条目的上限，防止长时间使用导致词库无限膨胀。
    pub max_user_entries: usize,
    by_key: HashMap<(String, String), usize>,
    by_word: HashMap<String, Vec<usize>>,
    by_initial: HashMap<char, Vec<usize>>,
    user_count: usize,
}

impl Default for Dictionary {
    fn default() -> Self {
        Self::builtin()
    }
}

impl Dictionary {
    /// 仅加载内置词库。
    pub fn builtin() -> Self {
        let mut dict = Self {
            entries: Vec::new(),
            max_user_entries: 5_000,
            by_key: HashMap::new(),
            by_word: HashMap::new(),
            by_initial: HashMap::new(),
            user_count: 0,
        };
        dict.import_text(BUILTIN_DICT, false);
        dict
    }

    /// 加载内置词库并叠加用户词库文件（文件不存在时视为空）。
    pub fn with_user_file(path: &Path) -> io::Result<Self> {
        let mut dict = Self::builtin();
        if path.exists() {
            let text = fs::read_to_string(path)?;
            dict.import_text(&text, true);
        }
        Ok(dict)
    }

    /// 导入文本词库，返回成功导入的条数。
    ///
    /// 支持 `拼音\t词\t权重`、`词\t拼音\t权重`、`拼音 词` 等常见格式。
    pub fn import_text(&mut self, text: &str, user: bool) -> usize {
        let mut count = 0;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(entry) = parse_line(line, user) {
                self.upsert(entry);
                count += 1;
            }
        }
        count
    }

    /// 新增或更新一条词条；同词同拼音时取较高权重并保留用户标记。O(1) 哈希定位。
    pub fn upsert(&mut self, entry: Entry) {
        let key = (entry.word.clone(), entry.syllables.join(" "));
        if let Some(&idx) = self.by_key.get(&key) {
            let existing = &mut self.entries[idx];
            if entry.weight > existing.weight {
                existing.weight = entry.weight;
            }
            if entry.user && !existing.user {
                self.user_count += 1;
            }
            existing.user |= entry.user;
        } else {
            if entry.user {
                self.user_count += 1;
            }
            let idx = self.entries.len();
            self.by_key.insert(key, idx);
            self.by_word.entry(entry.word.clone()).or_default().push(idx);
            if let Some(first) = entry.syllables.first().and_then(|s| s.chars().next()) {
                self.by_initial.entry(first).or_default().push(idx);
            }
            self.entries.push(entry);
        }
    }

    /// 添加一个用户词，拼音可写全拼或简拼以外的连续拼音，自动切分音节。
    pub fn add_word(&mut self, word: &str, pinyin: &str, weight: f64) -> Result<(), String> {
        let word = word.trim();
        if word.is_empty() {
            return Err("词条不能为空".into());
        }
        let raw = normalize_input(pinyin);
        if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_lowercase()) {
            return Err("拼音只能包含 a-z（ü 请写 v）".into());
        }
        let syllables = split_syllables(&raw);
        if syllables.iter().any(|s| !is_syllable(s)) {
            return Err("拼音无法完整切分为合法音节".into());
        }
        self.upsert(Entry {
            word: word.to_string(),
            syllables,
            weight: weight.max(400.0),
            user: true,
        });
        Ok(())
    }

    /// 用户选中某个候选后提升其权重（auto_learn 开启时调用）。
    pub fn learn(&mut self, word: &str) -> bool {
        let idxs = self.by_word.get(word).cloned().unwrap_or_default();
        if let Some(&i) = idxs.iter().find(|&&i| self.entries[i].user) {
            self.entries[i].weight = (self.entries[i].weight + 20.0).min(2000.0);
            return true;
        }
        if self.user_count >= self.max_user_entries {
            return false;
        }
        let source = idxs
            .iter()
            .find(|&&i| !self.entries[i].user)
            .map(|&i| (self.entries[i].word.clone(), self.entries[i].syllables.clone(), self.entries[i].weight));
        if let Some((word, syllables, weight)) = source {
            self.upsert(Entry {
                word,
                syllables,
                weight: (weight + 60.0).min(2000.0),
                user: true,
            });
            return true;
        }
        false
    }

    /// 按用户词库格式序列化。
    pub fn serialize_user(&self) -> String {
        let mut out = String::from("# 输入法用户词库（可手工编辑）\n# 格式：拼音(音节空格分隔)\\t词\\t权重\n");
        let mut user_entries: Vec<&Entry> = self.entries.iter().filter(|e| e.user).collect();
        user_entries.sort_by(|a, b| a.pinyin().cmp(&b.pinyin()).then(a.word.cmp(&b.word)));
        for entry in user_entries {
            out.push_str(&format!(
                "{}\t{}\t{}\n",
                entry.pinyin(),
                entry.word,
                entry.weight.round() as i32
            ));
        }
        out
    }

    /// 保存用户词库到指定路径。
    pub fn save_user_file(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, self.serialize_user())
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// 内置首字母倒排索引（加载时构建，查询零成本）。
    pub fn index_by_initial(&self) -> &HashMap<char, Vec<usize>> {
        &self.by_initial
    }

    /// 与指定首字母相关的词条下标；首字母桶外无需扫描。
    pub fn initial_bucket(&self, initial: char) -> &[usize] {
        self.by_initial
            .get(&initial)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }
}

fn is_pinyin_field(s: &str) -> bool {
    let s = s.trim();
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_whitespace() || c == '\'' || c == '-')
}

fn parse_line(line: &str, user: bool) -> Option<Entry> {
    let cols: Vec<&str> = line.split('\t').map(str::trim).collect();
    let (pinyin, word, weight): (String, String, f64) = match cols.len() {
        3 => {
            if is_pinyin_field(cols[0]) {
                (cols[0].into(), cols[1].into(), cols[2].parse::<f64>().unwrap_or(300.0))
            } else {
                (cols[1].into(), cols[0].into(), cols[2].parse::<f64>().unwrap_or(300.0))
            }
        }
        2 => {
            if is_pinyin_field(cols[0]) {
                (cols[0].into(), cols[1].into(), 300.0)
            } else {
                (cols[1].into(), cols[0].into(), 300.0)
            }
        }
        1 => {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 2 {
                return None;
            }
            if is_pinyin_field(parts[0]) {
                (parts[0].into(), parts[1..].concat(), 300.0)
            } else {
                (
                    parts[parts.len() - 1].into(),
                    parts[..parts.len() - 1].concat(),
                    300.0,
                )
            }
        }
        _ => return None,
    };
    if word.is_empty() {
        return None;
    }
    let syllables = split_syllables(&pinyin);
    if syllables.is_empty() || syllables.iter().any(|s| !is_syllable(s)) {
        return None;
    }
    Some(Entry {
        word: word.to_string(),
        syllables,
        weight,
        user,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_dict_loads_and_covers_all_syllables() {
        let dict = Dictionary::builtin();
        assert!(dict.entries().len() > 2000);
        let covered: std::collections::HashSet<&str> = dict
            .entries()
            .iter()
            .flat_map(|e| e.syllables.iter().map(String::as_str))
            .collect();
        for syl in crate::pinyin::SYLLABLES {
            assert!(covered.contains(syl), "missing syllable: {syl}");
        }
    }

    #[test]
    fn parse_tab_and_space_formats() {
        let mut dict = Dictionary::builtin();
        let n = dict.import_text("ni hao\t你好呀\t900\n自定义词\tding yi\t500\nshi jie 世界\n", true);
        assert_eq!(n, 3);
        assert!(dict
            .entries()
            .iter()
            .any(|e| e.word == "你好呀" && e.user && e.weight == 900.0));
        assert!(dict
            .entries()
            .iter()
            .any(|e| e.word == "自定义词" && e.pinyin() == "ding yi"));
    }

    #[test]
    fn user_dict_roundtrip() {
        let mut dict = Dictionary::builtin();
        dict.add_word("输入法", "shurufa", 800.0).unwrap();
        assert!(dict.add_word("测试", "123", 500.0).is_err());
        let text = dict.serialize_user();
        let mut loaded = Dictionary::builtin();
        loaded.import_text(&text, true);
        assert!(loaded
            .entries()
            .iter()
            .any(|e| e.word == "输入法" && e.user));
    }
}
