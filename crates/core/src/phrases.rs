//! 快捷短语：`phrase.txt` 中 `编码<TAB>文本` 的本地映射。
//!
//! 输入编码后候选栏首位直接出现对应文本，适合长句、个性签名等高频内容。

use std::fs;
use std::io;
use std::path::Path;

/// 一条快捷短语。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phrase {
    pub code: String,
    pub text: String,
}

/// 规范化编码：去空白、转小写，仅保留字母与数字。
pub fn normalize_code(raw: &str) -> String {
    raw.trim()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

/// 解析短语文件内容。
pub fn parse(text: &str) -> Vec<Phrase> {
    let mut out: Vec<Phrase> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((code, text)) = line.split_once('\t') else {
            continue;
        };
        let code = normalize_code(code);
        let text = text.trim().to_string();
        if code.is_empty() || code.len() > 32 || text.is_empty() {
            continue;
        }
        if let Some(existing) = out.iter_mut().find(|p| p.code == code) {
            existing.text = text;
        } else {
            out.push(Phrase { code, text });
        }
    }
    out
}

/// 从磁盘加载短语；文件不存在或不可读时返回空列表。
pub fn load(path: &Path) -> Vec<Phrase> {
    match fs::read_to_string(path) {
        Ok(text) => parse(&text),
        Err(_) => Vec::new(),
    }
}

/// 保存短语到磁盘。
pub fn save(path: &Path, phrases: &[Phrase]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut out = String::from("# 输入法快捷短语\n# 格式：编码<TAB>文本（输入编码后候选栏首项出现该短语）\n");
    for p in phrases {
        let code = normalize_code(&p.code);
        let text = p.text.replace(['\t', '\r', '\n'], " ");
        let text = text.trim();
        if code.is_empty() || text.is_empty() {
            continue;
        }
        out.push_str(&format!("{code}\t{text}\n"));
    }
    fs::write(path, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_normalize() {
        let ps = parse("# 注释\nSH\t社会你麻哥，未来无所不能\n\nfoo\t第一条\nfoo\t覆盖\n");
        assert_eq!(ps.len(), 2);
        assert_eq!(ps[0].code, "sh");
        assert_eq!(ps[0].text, "社会你麻哥，未来无所不能");
        assert_eq!(ps[1].code, "foo");
        assert_eq!(ps[1].text, "覆盖");
    }
}
