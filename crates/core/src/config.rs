//! 极简本地配置（自研 TOML 子集解析，零第三方依赖）。

use std::fs;
use std::io;
use std::path::Path;

#[derive(Clone, Debug)]
pub struct Config {
    /// 是否开启 zh/z、ch/c、sh/s、in/ing、n/l 等常见模糊音。
    pub fuzzy_pinyin: bool,
    /// 每页候选词数量。
    pub page_size: usize,
    /// 是否自动记忆用户选词。
    pub auto_learn: bool,
    /// 是否优先按英文原样输入（不触发拼音候选）。
    pub english_mode: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            fuzzy_pinyin: true,
            page_size: 9,
            auto_learn: true,
            english_mode: false,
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
                            cfg.page_size = n.clamp(1, 50);
                        }
                    }
                    "auto_learn" => cfg.auto_learn = parse_bool(value, cfg.auto_learn),
                    "english_mode" => cfg.english_mode = parse_bool(value, cfg.english_mode),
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
                "# 每页候选数量（1-50）\n",
                "page_size = {}\n",
                "# 自动记忆用户选词\n",
                "auto_learn = {}\n",
                "# 默认英文输入模式\n",
                "english_mode = {}\n",
            ),
            self.fuzzy_pinyin, self.page_size, self.auto_learn, self.english_mode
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
}
