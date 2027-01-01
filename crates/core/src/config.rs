//! 极简本地配置（自研 TOML 子集解析，零第三方依赖）。

use std::fs;
use std::io;
use std::path::Path;

/// 拼音输入方案。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinyinScheme {
    /// 全拼：直接输入完整拼音串。
    Quanpin,
    /// 双拼：微软拼音双拼方案，两键一个音节。
    Shuangpin,
    /// 九键：数字小键盘 2-9 按九宫格映射（T9）输入拼音。
    Nine,
}

impl PinyinScheme {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Quanpin => "quanpin",
            Self::Shuangpin => "shuangpin",
            Self::Nine => "nine",
        }
    }
}

/// 候选栏外观样式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiStyle {
    /// 现代：深色胶囊 + 绿色胶囊首选项。
    Modern,
    /// 经典：白底方框、蓝色编码、红色首候选。
    Classic,
    /// 简约：浅色无框、纯文字候选。
    Minimal,
}

impl UiStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Modern => "modern",
            Self::Classic => "classic",
            Self::Minimal => "minimal",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Modern => "现代",
            Self::Classic => "经典",
            Self::Minimal => "简约",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// 是否开启 zh/z、ch/c、sh/s、in/ing、n/l 等常见模糊音。
    pub fuzzy_pinyin: bool,
    /// 每页候选词数量（1-10）。
    pub page_size: usize,
    /// 是否自动记忆用户选词。
    pub auto_learn: bool,
    /// 是否优先按英文原样输入（不触发拼音候选）。
    pub english_mode: bool,
    /// 全拼 / 双拼。
    pub scheme: PinyinScheme,
    /// 候选栏样式。
    pub ui_style: UiStyle,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            fuzzy_pinyin: true,
            page_size: 5,
            auto_learn: true,
            english_mode: false,
            scheme: PinyinScheme::Quanpin,
            ui_style: UiStyle::Modern,
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Self {
        let mut cfg = Self::default();
        if let Ok(text) = fs::read_to_string(path) {
            for line in text.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') || line.starts_with('[') {
                    continue;
                }
                let Some((key, value)) = line.split_once('=') else {
                    continue;
                };
                let key = key.trim();
                let value = value.split('#').next().unwrap_or("").trim();
                match key {
                    "fuzzy_pinyin" => cfg.fuzzy_pinyin = parse_bool(value, cfg.fuzzy_pinyin),
                    "page_size" => {
                        if let Ok(n) = value.parse::<usize>() {
                            cfg.page_size = n.clamp(1, 10);
                        }
                    }
                    "auto_learn" => cfg.auto_learn = parse_bool(value, cfg.auto_learn),
                    "english_mode" => cfg.english_mode = parse_bool(value, cfg.english_mode),
                    "pinyin_scheme" => {
                        cfg.scheme = match value.to_ascii_lowercase().as_str() {
                            "shuangpin" => PinyinScheme::Shuangpin,
                            "nine" | "jiujian" | "t9" => PinyinScheme::Nine,
                            _ => PinyinScheme::Quanpin,
                        }
                    }
                    "ui_style" => {
                        cfg.ui_style = match value.to_ascii_lowercase().as_str() {
                            "classic" => UiStyle::Classic,
                            "minimal" => UiStyle::Minimal,
                            _ => UiStyle::Modern,
                        }
                    }
                    _ => {}
                }
            }
        }
        cfg
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let text = format!(
            concat!(
                "# 输入法配置\n",
                "# 模糊音（zh/z、ch/c、sh/s、in/ing、en/eng、ang/an、n/l）\n",
                "fuzzy_pinyin = {}\n",
                "# 每页候选数量（1-10）\n",
                "page_size = {}\n",
                "# 自动记忆用户选词\n",
                "auto_learn = {}\n",
                "# 默认英文输入模式\n",
                "english_mode = {}\n",
                "# 拼音方案：quanpin（全拼）/ shuangpin（微软双拼）/ nine（九键）\n",
                "pinyin_scheme = {}\n",
                "# 候选栏样式：modern（现代）/ classic（经典）/ minimal（简约）\n",
                "ui_style = {}\n",
            ),
            self.fuzzy_pinyin,
            self.page_size,
            self.auto_learn,
            self.english_mode,
            self.scheme.as_str(),
            self.ui_style.as_str(),
        );
        fs::write(path, text)
    }
}

fn parse_bool(s: &str, default: bool) -> bool {
    match s.to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => true,
        "false" | "0" | "no" | "off" => false,
        _ => default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_save_config() {
        let dir = std::env::temp_dir().join("shurufa_cfg_test");
        let path = dir.join("config.toml");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&path, "fuzzy_pinyin = false\npage_size = 5\nunknown = 1\n").unwrap();
        let mut cfg = Config::load(&path);
        assert!(!cfg.fuzzy_pinyin);
        assert_eq!(cfg.page_size, 5);
        assert!(cfg.auto_learn);
        cfg.fuzzy_pinyin = true;
        cfg.save(&path).unwrap();
        assert!(Config::load(&path).fuzzy_pinyin);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn new_fields_roundtrip() {
        let dir = std::env::temp_dir().join("shurufa_cfg_new_test");
        let path = dir.join("config.toml");
        fs::create_dir_all(&dir).unwrap();
        let mut cfg = Config::default();
        assert_eq!(cfg.page_size, 5);
        assert_eq!(cfg.ui_style, UiStyle::Modern);
        cfg.scheme = PinyinScheme::Shuangpin;
        cfg.ui_style = UiStyle::Classic;
        cfg.page_size = 7;
        cfg.save(&path).unwrap();
        let loaded = Config::load(&path);
        assert_eq!(loaded.scheme, PinyinScheme::Shuangpin);
        assert_eq!(loaded.ui_style, UiStyle::Classic);
        assert_eq!(loaded.page_size, 7);
        let _ = fs::remove_dir_all(&dir);
    }
}
