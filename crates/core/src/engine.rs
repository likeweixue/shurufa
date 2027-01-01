//! 输入状态机与候选词排序。

use std::path::{Path, PathBuf};

use crate::config::{Config, PinyinScheme};
use crate::dict::{Dictionary, Entry};
use crate::phrases::Phrase;
use crate::pinyin::{canonical, normalize_input};

/// 一个候选词。
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub text: String,
    pub pinyin: String,
    /// 词条自身权重（词频）。
    pub weight: f64,
    /// 本次输入的匹配得分（仅用于排序）。
    pub score: f64,
    pub is_user: bool,
}

/// 输入法对单个按键的响应。
#[derive(Clone, Debug, PartialEq)]
pub enum FeedResult {
    /// 仍在拼写中，附当前页候选。
    Composing(Vec<Candidate>),
    /// 直接上屏的文本（英文、标点或拼音串原样输出）。
    Commit(String),
}

/// 输入法引擎实例（单实例对应一个输入会话，纯本地、无网络）。
pub struct Engine {
    dict: Dictionary,
    config: Config,
    phrases: Vec<Phrase>,
    data_dir: PathBuf,
    buffer: String,
    matches: Vec<Candidate>,
    page: usize,
    dirty: bool,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    /// 使用默认本地数据目录创建引擎。
    pub fn new() -> Self {
        Self::with_data_dir(default_data_dir()).expect("failed to initialize engine")
    }

    /// 使用指定数据目录创建引擎，便于测试、便携模式或平台沙盒。
    pub fn with_data_dir(data_dir: impl AsRef<Path>) -> std::io::Result<Self> {
        let data_dir = data_dir.as_ref().to_path_buf();
        let config = Config::load(&data_dir.join("config.toml"));
        let phrases = crate::phrases::load(&data_dir.join("phrases.txt"));
        let dict = Dictionary::with_user_file(&data_dir.join("user_dict.txt"))?;
        let mut engine = Self {
            dict,
            config,
            phrases,
            data_dir,
            buffer: String::new(),
            matches: Vec::new(),
            page: 0,
            dirty: false,
        };
        engine.recompute();
        Ok(engine)
    }

    /// 输入一个字符；若不是当前方案的有效编码则连同缓冲一起原样上屏。
    pub fn feed(&mut self, ch: char) -> FeedResult {
        if self.config.english_mode {
            let mut raw = std::mem::take(&mut self.buffer);
            raw.push(ch);
            self.clear();
            return FeedResult::Commit(raw);
        }
        if self.config.scheme == PinyinScheme::Wubi {
            if ch.is_ascii_alphabetic() {
                self.buffer.push(ch.to_ascii_lowercase());
                self.recompute();
                return FeedResult::Composing(self.page_candidates());
            }
            let mut raw = std::mem::take(&mut self.buffer);
            raw.push(ch);
            self.clear();
            return FeedResult::Commit(raw);
        }
        if self.config.scheme == PinyinScheme::Nine {
            if ('1'..='9').contains(&ch) {
                if ch == '1' {
                    // 九键 1 没有对应字母：拼写中忽略，空闲时按原样输出。
                    if self.buffer.is_empty() {
                        return FeedResult::Commit("1".into());
                    }
                    return FeedResult::Composing(self.page_candidates());
                }
                self.buffer.push(ch);
                self.recompute();
                return FeedResult::Composing(self.page_candidates());
            }
            // 九键之外的字符：把数字编码原样上屏并附带该字符。
            let mut raw = std::mem::take(&mut self.buffer);
            raw.push(ch);
            self.clear();
            return FeedResult::Commit(raw);
        }
        if !is_pinyin_key(ch) {
            let mut raw = std::mem::take(&mut self.buffer);
            raw.push(ch);
            self.clear();
            return FeedResult::Commit(raw);
        }
        if ch == '\'' || ch == '-' {
            // 音节分隔符：仅在已有输入时忽略
            if !self.buffer.is_empty() {
                return FeedResult::Composing(self.page_candidates());
            }
            return FeedResult::Commit(ch.to_string());
        }
        self.buffer.push(ch.to_ascii_lowercase());
        self.recompute();
        FeedResult::Composing(self.page_candidates())
    }

    /// 退格：删除拼音缓冲最后一个字符。
    pub fn backspace(&mut self) -> Vec<Candidate> {
        self.buffer.pop();
        self.recompute();
        self.page_candidates()
    }

    /// 清空当前拼音缓冲。
    pub fn clear(&mut self) {
        self.buffer.clear();
        self.matches.clear();
        self.page = 0;
    }

    /// 当前拼写串（未归一化，保留原始输入）。
    pub fn buffer(&self) -> &str {
        &self.buffer
    }

    /// 是否处于拼写状态。
    pub fn is_composing(&self) -> bool {
        !self.buffer.is_empty()
    }

    /// 全部候选（跨页）。
    pub fn all_candidates(&self) -> &[Candidate] {
        &self.matches
    }

    /// 当前页候选。
    pub fn page_candidates(&self) -> Vec<Candidate> {
        let size = self.config.page_size.max(1);
        let start = self.page * size;
        if start >= self.matches.len() {
            return Vec::new();
        }
        self.matches[start..(start + size).min(self.matches.len())].to_vec()
    }

    pub fn page(&self) -> usize {
        self.page
    }

    pub fn page_count(&self) -> usize {
        let size = self.config.page_size.max(1);
        self.matches.len().div_ceil(size)
    }

    /// 翻页，返回新页候选。
    pub fn flip_page(&mut self, delta: i32) -> Vec<Candidate> {
        let count = self.page_count() as i32;
        if count <= 0 {
            return Vec::new();
        }
        self.page = (self.page as i32 + delta).clamp(0, count - 1) as usize;
        self.page_candidates()
    }

    /// 选择当前页第 `index` 个候选（0-based），自动学习并结束本次拼写。
    pub fn select(&mut self, index: usize) -> Option<String> {
        let cand = self.page_candidates().get(index)?.clone();
        if self.config.auto_learn {
            self.dirty |= self.dict.learn(&cand.text);
        }
        self.clear();
        Some(cand.text)
    }

    /// 放弃拼写，把当前拼音缓冲原样上屏。
    pub fn commit_raw(&mut self) -> String {
        std::mem::take(&mut self.buffer)
    }

    /// 添加一个用户词（如 `add_word("输入法", "shurufa")`），并立即保存。
    pub fn add_word(&mut self, word: &str, pinyin: &str) -> Result<(), String> {
        self.dict.add_word(word, pinyin, 800.0)?;
        self.dirty = true;
        self.save().map_err(|e| e.to_string())?;
        self.recompute();
        Ok(())
    }

    /// 导入外部文本词库（不落盘，可随后调用 `save` 持久化用户词）。
    pub fn import_dict(&mut self, text: &str) -> usize {
        let n = self.dict.import_text(text, true);
        self.dirty |= n > 0;
        self.recompute();
        n
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// 从磁盘重新读取配置与快捷短语（不回写文件，便于宿主做无副作用的热更新）。
    /// 返回是否发生变化。
    pub fn reload_config(&mut self) -> bool {
        let cfg = Config::load(&self.data_dir.join("config.toml"));
        let phrases = crate::phrases::load(&self.data_dir.join("phrases.txt"));
        if cfg == self.config && phrases == self.phrases {
            return false;
        }
        self.config = cfg;
        self.phrases = phrases;
        self.recompute();
        true
    }

    /// 当前快捷短语列表。
    pub fn phrases(&self) -> &[Phrase] {
        &self.phrases
    }

    pub fn set_config(&mut self, config: Config) {
        self.config = config;
        let _ = self.config.save(&self.data_dir.join("config.toml"));
        self.recompute();
    }

    pub fn dictionary(&self) -> &Dictionary {
        &self.dict
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// 将用户词库同步写入本地磁盘。
    pub fn save(&mut self) -> std::io::Result<()> {
        if self.dirty {
            self.dict.save_user_file(&self.data_dir.join("user_dict.txt"))?;
            self.dirty = false;
        }
        Ok(())
    }

    fn recompute(&mut self) {
        self.page = 0;
        if self.buffer.is_empty() {
            self.matches.clear();
            return;
        }
        // 快捷短语：输入与短语编码完全一致时，短语排在候选最前。
        let raw = normalize_input(&self.buffer).to_ascii_lowercase();
        let mut phrase_cands: Vec<Candidate> = self
            .phrases
            .iter()
            .filter(|p| p.code == raw)
            .map(|p| Candidate {
                text: p.text.clone(),
                pinyin: p.code.clone(),
                weight: 9999.0,
                score: 1.0e9,
                is_user: false,
            })
            .collect();
        let mut scored = match self.config.scheme {
            PinyinScheme::Nine => {
                let digits: String = self
                    .buffer
                    .chars()
                    .filter(|c| ('2'..='9').contains(c))
                    .collect();
                if digits.is_empty() || digits.len() > 32 {
                    Vec::new()
                } else {
                    self.score_t9(&digits)
                }
            }
            PinyinScheme::Wubi => {
                let query: String = self
                    .buffer
                    .chars()
                    .filter(|c| c.is_ascii_lowercase())
                    .collect();
                if query.is_empty() || query.len() > 4 {
                    Vec::new()
                } else {
                    self.score_wubi(&query)
                }
            }
            PinyinScheme::Quanpin | PinyinScheme::Shuangpin => {
                let normalized = normalize_input(&self.buffer);
                let query = match self.config.scheme {
                    PinyinScheme::Shuangpin => crate::shuangpin::decode(&normalized),
                    _ => normalized,
                };
                if query.is_empty() || query.len() > 64 {
                    Vec::new()
                } else {
                    self.score_pinyin(&query)
                }
            }
        };
        scored.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then(b.weight.total_cmp(&a.weight))
                .then(a.text.cmp(&b.text))
        });
        scored.truncate(200);
        if !phrase_cands.is_empty() {
            phrase_cands.append(&mut scored);
            phrase_cands.truncate(250);
            self.matches = phrase_cands;
        } else {
            self.matches = scored;
        }
    }

    /// 全拼 / 双拼候选：只扫描首字母相关的词条桶。
    fn score_pinyin(&self, query: &str) -> Vec<Candidate> {
        let fuzzy = self.config.fuzzy_pinyin;
        let first = query.chars().next().unwrap_or('\0');
        // 只扫描首字母相关的词条桶（模糊音 n/l 互通时补一桶），
        // 完全版 6 万条下把每次按键的比较量压缩到约 1/20。
        let mut buckets: Vec<&[usize]> = Vec::with_capacity(2);
        buckets.push(self.dict.initial_bucket(first));
        if fuzzy && (first == 'n' || first == 'l') {
            buckets.push(self.dict.initial_bucket(if first == 'n' { 'l' } else { 'n' }));
        }
        let entries = self.dict.entries();
        buckets
            .iter()
            .flat_map(|bucket| bucket.iter().copied())
            .filter_map(|idx| {
                let entry = &entries[idx];
                let score = match_score(query, entry, fuzzy)?;
                Some(Candidate {
                    text: entry.word.clone(),
                    pinyin: entry.pinyin(),
                    weight: entry.weight,
                    score,
                    is_user: entry.user,
                })
            })
            .collect()
    }

    /// 九键（T9）候选：按数字对应的声母字母取桶，再逐字母比对数字串。
    fn score_t9(&self, digits: &str) -> Vec<Candidate> {
        let Some(first) = digits.as_bytes().first().copied() else {
            return Vec::new();
        };
        let entries = self.dict.entries();
        let mut scored: Vec<Candidate> = Vec::new();
        for letter in crate::t9::letters_of(first).chars() {
            for &idx in self.dict.initial_bucket(letter) {
                let entry = &entries[idx];
                let Some(score) = t9_score(digits, entry) else {
                    continue;
                };
                scored.push(Candidate {
                    text: entry.word.clone(),
                    pinyin: entry.pinyin(),
                    weight: entry.weight,
                    score,
                    is_user: entry.user,
                });
            }
        }
        scored
    }

    /// 五笔 86 候选：按编码前缀检索内置码表（长度已由调用方限制在 1-4）。
    fn score_wubi(&self, query: &str) -> Vec<Candidate> {
        crate::wubi::lookup(query)
            .into_iter()
            .map(|c| Candidate {
                text: c.word.to_string(),
                pinyin: c.code.to_string(),
                weight: c.weight as f64,
                score: c.score,
                is_user: false,
            })
            .collect()
    }
}

/// 九键数字串与词条拼音的匹配得分；`None` 表示不匹配。
///
/// 输入数字必须完整匹配词条拼音从开头起的连续字母；打到完整音节边界或覆盖整词时加分。
fn t9_score(digits: &str, entry: &Entry) -> Option<f64> {
    let qb = digits.as_bytes();
    if qb.is_empty() || entry.syllables.is_empty() {
        return None;
    }
    let mut pos = 0usize;
    let mut total = 0usize;
    let mut boundary_hit = false;
    for syl in &entry.syllables {
        for &b in syl.as_bytes() {
            total += 1;
            if pos < qb.len() {
                if crate::t9::digit_of(b) != qb[pos] {
                    return None;
                }
                pos += 1;
            }
        }
        if total == qb.len() {
            boundary_hit = true;
        }
    }
    if pos != qb.len() {
        return None;
    }
    let covers_word = pos == total;
    let coverage = pos as f64 / total as f64;
    Some(
        coverage * 40.0
            + if boundary_hit { 18.0 } else { 0.0 }
            + if covers_word { 22.0 } else { 0.0 }
            + entry.weight * 0.12
            + if entry.user { 30.0 } else { 0.0 },
    )
}

/// 计算输入串与词条拼音的最优匹配得分；`None` 表示不匹配。
///
/// 使用动态规划按音节顺序消费输入：每个音节可以全拼匹配（高分）或仅匹配首字母（简拼，低分）；
/// 允许输入只覆盖词条的前若干个音节（前缀匹配），方便长词 incremental 输入。
fn match_score(query: &str, entry: &Entry, fuzzy: bool) -> Option<f64> {
    let qb = query.as_bytes();
    let n = entry.syllables.len();
    if n == 0 || n > 8 || qb.is_empty() || query.len() > 64 {
        return None;
    }
    let width = query.len() + 1;
    // 固定栈上 DP 表，避免每次按键对上万词条各做一次堆分配。
    const MAX_SYLLABLES: usize = 8;
    const MAX_QUERY: usize = 64;
    let mut best = [f64::NEG_INFINITY; (MAX_SYLLABLES + 1) * (MAX_QUERY + 1)];
    best[0] = 0.0;

    for j in 0..n {
        let syllable = &entry.syllables[j];
        let canonical_syllable = if fuzzy { canonical(syllable, true) } else { String::new() };
        let initial = syllable.as_bytes()[0] as char;
        for pos in 0..query.len() {
            let cur = best[j * width + pos];
            if cur.is_infinite() {
                continue;
            }
            // 简拼：消耗一个首字母（权重低于完整音节，避免两字词靠简拼压过精确单音节）
            if qb[pos] as char == initial {
                let next = (j + 1) * width + pos + 1;
                best[next] = best[next].max(cur + 3.0);
            }
            // 全拼：优先精确匹配整个音节
            if query[pos..].starts_with(syllable) {
                let next = (j + 1) * width + pos + syllable.len();
                best[next] = best[next].max(cur + 14.0);
            }
            // 模糊音允许长度差 1（如 zh/z、ch/c、sh/s）或同长韵母折叠（ing/in）
            if fuzzy {
                for len in [syllable.len().saturating_sub(1), syllable.len() + 1] {
                    if len == 0 || len == syllable.len() || pos + len > query.len() {
                        continue;
                    }
                    let seg = &query[pos..pos + len];
                    if crate::pinyin::is_syllable(seg) && canonical(seg, true) == canonical_syllable
                    {
                        let next = (j + 1) * width + pos + len;
                        best[next] = best[next].max(cur + 9.0);
                    }
                }
            }
        }
    }

    let full_phonetic = is_full_pinyin(query, entry);
    let mut top = f64::NEG_INFINITY;
    for j in 1..=n {
        for pos in 1..=query.len() {
            // 输入还有超过 3 个字符未消费时，不作为候选（避免前缀噪声）
            if query.len() - pos > 3 {
                continue;
            }
            let score = best[j * width + pos];
            if score.is_infinite() {
                continue;
            }
            let full_word = j == n;
            let full_input = pos == query.len();
            let coverage = pos as f64 / query.len() as f64;
            let total = score
                + j as f64 * 6.0
                + coverage * 24.0
                + entry.weight * 0.08 * if full_word { 1.0 } else { 0.35 }
                + if full_word && full_input { 16.0 } else { 0.0 }
                + if full_input { 8.0 } else { 0.0 }
                // 输入与整词全拼完全一致时额外加分：单音节「zai」应让「在」压过
                // 「障碍（z+ai 简拼全拼混合）」这类两字词。
                + if full_word && full_input && full_phonetic { 30.0 } else { 0.0 }
                + if entry.user { 30.0 } else { 0.0 };
            top = top.max(total);
        }
    }
    if top.is_infinite() {
        None
    } else {
        Some(top)
    }
}

/// 输入串是否恰好等于词条全部音节的全拼。
fn is_full_pinyin(query: &str, entry: &Entry) -> bool {
    let qb = query.as_bytes();
    let mut pos = 0usize;
    for syl in &entry.syllables {
        let sb = syl.as_bytes();
        if pos + sb.len() > qb.len() || &qb[pos..pos + sb.len()] != sb {
            return false;
        }
        pos += sb.len();
    }
    pos == qb.len()
}

fn is_pinyin_key(ch: char) -> bool {
    ch.is_ascii_lowercase() || ch.is_ascii_uppercase() || ch == '\'' || ch == '-'
}

/// 默认本地数据目录：优先 `SHURUFA_DATA_DIR`，其次系统配置目录。
pub fn default_data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("SHURUFA_DATA_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("shurufa");
        }
    }
    if cfg!(windows) {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("shurufa");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".config").join("shurufa");
    }
    PathBuf::from(".shurufa")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn isolated_engine() -> Engine {
        let dir = std::env::temp_dir().join(format!("shurufa_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Engine::with_data_dir(&dir).unwrap()
    }

    #[test]
    fn full_pinyin_and_abbr_ranking() {
        let mut e = isolated_engine();
        for ch in "nihao".chars() {
            e.feed(ch);
        }
        let cands = e.all_candidates();
        assert!(!cands.is_empty());
        assert_eq!(cands[0].text, "你好");

        let mut e2 = isolated_engine();
        for ch in "nh".chars() {
            e2.feed(ch);
        }
        assert_eq!(e2.all_candidates()[0].text, "你好");
    }

    #[test]
    fn single_syllable_and_backspace() {
        let mut e = isolated_engine();
        e.feed('n');
        e.feed('i');
        assert!(e.all_candidates().iter().any(|c| c.text == "你"));
        e.backspace();
        assert_eq!(e.buffer(), "n");
        assert!(e.all_candidates().iter().any(|c| c.text == "那"));
    }

    #[test]
    fn fuzzy_pinyin_matches() {
        let mut e = isolated_engine();
        for ch in "zhongguo".chars() {
            e.feed(ch);
        }
        assert_eq!(e.all_candidates()[0].text, "中国");
        let mut e2 = isolated_engine();
        for ch in "zongguo".chars() {
            e2.feed(ch);
        }
        assert_eq!(e2.all_candidates()[0].text, "中国");
    }

    #[test]
    fn select_learns_user_word_and_persists() {
        let dir = std::env::temp_dir().join(format!("shurufa_learn_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut e = Engine::with_data_dir(&dir).unwrap();
        for ch in "shurufa".chars() {
            e.feed(ch);
        }
        assert_eq!(e.select(0).as_deref(), Some("输入法"));
        e.save().unwrap();
        assert!(dir.join("user_dict.txt").exists());

        let e2 = Engine::with_data_dir(&dir).unwrap();
        assert!(e2.dictionary().entries().iter().any(|x| x.word == "输入法" && x.user));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn commit_raw_on_non_pinyin() {
        let mut e = isolated_engine();
        e.feed('n');
        assert_eq!(e.feed('!'), FeedResult::Commit("n!".into()));
        assert!(!e.is_composing());
    }

    #[test]
    fn shuangpin_feed_matches_quanpin() {
        let dir = std::env::temp_dir().join(format!("shurufa_sp_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.toml"), "pinyin_scheme = shuangpin\n").unwrap();
        let mut e = Engine::with_data_dir(&dir).unwrap();
        for ch in "nihk".chars() {
            e.feed(ch);
        }
        assert_eq!(e.buffer(), "nihk");
        assert_eq!(e.all_candidates()[0].text, "你好");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nine_key_feed_matches_pinyin() {
        let dir = std::env::temp_dir().join(format!("shurufa_t9_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.toml"), "pinyin_scheme = nine\n").unwrap();
        let mut e = Engine::with_data_dir(&dir).unwrap();
        // 64 = ni：应出现「你」等候选
        e.feed('6');
        e.feed('4');
        assert!(e.all_candidates().iter().any(|c| c.text == "你"));
        // 64426 = nihao → 你好
        for ch in "426".chars() {
            e.feed(ch);
        }
        assert_eq!(e.buffer(), "64426");
        assert!(!e.all_candidates().is_empty());
        assert!(e.all_candidates().iter().any(|c| c.text == "你好"));
        // 非数字字符：数字串原样上屏并带上该字符
        assert_eq!(e.feed('!'), FeedResult::Commit("64426!".into()));
        // 1 在空闲时原样上屏
        assert_eq!(e.feed('1'), FeedResult::Commit("1".into()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn full_syllable_ranks_above_mixed_two_char_words() {
        let mut e = isolated_engine();
        for ch in "zai".chars() {
            e.feed(ch);
        }
        assert_eq!(e.all_candidates()[0].text, "在");
        let mut e2 = isolated_engine();
        for ch in "nihao".chars() {
            e2.feed(ch);
        }
        assert_eq!(e2.all_candidates()[0].text, "你好");
    }

    #[test]
    fn quick_phrase_precedes_candidates_and_hot_reloads() {
        let dir = std::env::temp_dir().join(format!("shurufa_phrase_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("phrases.txt"), "sh\t社会你麻哥，未来无所不能\n").unwrap();
        let mut e = Engine::with_data_dir(&dir).unwrap();
        e.feed('s');
        e.feed('h');
        assert_eq!(e.all_candidates()[0].text, "社会你麻哥，未来无所不能");
        assert_eq!(e.select(0).as_deref(), Some("社会你麻哥，未来无所不能"));

        std::fs::write(dir.join("phrases.txt"), "sh\t新的快捷短语\n").unwrap();
        e.feed('s');
        e.feed('h');
        assert!(e.reload_config());
        assert_eq!(e.all_candidates()[0].text, "新的快捷短语");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn wubi_scheme_matches_codes() {
        let dir = std::env::temp_dir().join(format!("shurufa_wubi_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.toml"), "pinyin_scheme = wubi\n").unwrap();
        let mut e = Engine::with_data_dir(&dir).unwrap();
        for ch in "khlg".chars() {
            e.feed(ch);
        }
        assert_eq!(e.buffer(), "khlg");
        assert!(e.all_candidates().iter().any(|c| c.text == "中国"));
        assert_eq!(e.feed('!'), FeedResult::Commit("khlg!".into()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 防止完全版（6 万词条）退回 O(n²) 加载 / 全量 DP 查询导致输入卡顿。
    #[test]
    fn dict_load_and_lookup_are_bounded() {
        let start = std::time::Instant::now();
        let mut e = isolated_engine();
        let init = start.elapsed();
        let start = std::time::Instant::now();
        for ch in "zhongguorenmin".chars() {
            e.feed(ch);
        }
        let lookups = start.elapsed();
        assert!(init.as_millis() < 3000, "dict load too slow: {init:?}");
        assert!(lookups.as_millis() < 2000, "lookups too slow: {lookups:?}");
    }
}
