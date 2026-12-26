//! 普通话拼音音节表与归一化规则。
//!
//! 所有数据均为静态常量，无运行时分配，保证核心引擎体积足够小。

/// 全部标准普通话音节（不含声调），按字典序排列。
pub const SYLLABLES: &[&str] = &[
    "a", "ai", "an", "ang", "ao",
    "ba", "bai", "ban", "bang", "bao", "bei", "ben", "beng", "bi", "bian", "biao", "bie", "bin", "bing", "bo", "bu",
    "ca", "cai", "can", "cang", "cao", "ce", "cen", "ceng", "cha", "chai", "chan", "chang", "chao", "che", "chen", "cheng", "chi", "chong", "chou", "chu", "chua", "chuai", "chuan", "chuang", "chui", "chun", "chuo", "ci", "cong", "cou", "cu", "cuan", "cui", "cun", "cuo",
    "da", "dai", "dan", "dang", "dao", "de", "dei", "den", "deng", "di", "dia", "dian", "diao", "die", "ding", "diu", "dong", "dou", "du", "duan", "dui", "dun", "duo",
    "e", "ei", "en", "eng", "er",
    "fa", "fan", "fang", "fei", "fen", "feng", "fiao", "fo", "fou", "fu",
    "ga", "gai", "gan", "gang", "gao", "ge", "gei", "gen", "geng", "gong", "gou", "gu", "gua", "guai", "guan", "guang", "gui", "gun", "guo",
    "ha", "hai", "han", "hang", "hao", "he", "hei", "hen", "heng", "hong", "hou", "hu", "hua", "huai", "huan", "huang", "hui", "hun", "huo",
    "ji", "jia", "jian", "jiang", "jiao", "jie", "jin", "jing", "jiong", "jiu", "ju", "juan", "jue", "jun",
    "ka", "kai", "kan", "kang", "kao", "ke", "kei", "ken", "keng", "kong", "kou", "ku", "kua", "kuai", "kuan", "kuang", "kui", "kun", "kuo",
    "la", "lai", "lan", "lang", "lao", "le", "lei", "leng", "li", "lia", "lian", "liang", "liao", "lie", "lin", "ling", "liu", "lo", "long", "lou", "lu", "luan", "lun", "luo", "lv", "lve",
    "ma", "mai", "man", "mang", "mao", "me", "mei", "men", "meng", "mi", "mian", "miao", "mie", "min", "ming", "miu", "mo", "mou", "mu",
    "na", "nai", "nan", "nang", "nao", "ne", "nei", "nen", "neng", "ni", "nian", "niang", "niao", "nie", "nin", "ning", "niu", "nong", "nou", "nu", "nuan", "nuo", "nv", "nve",
    "o", "ou",
    "pa", "pai", "pan", "pang", "pao", "pei", "pen", "peng", "pi", "pian", "piao", "pie", "pin", "ping", "po", "pou", "pu",
    "qi", "qia", "qian", "qiang", "qiao", "qie", "qin", "qing", "qiong", "qiu", "qu", "quan", "que", "qun",
    "ran", "rang", "rao", "re", "ren", "reng", "ri", "rong", "rou", "ru", "rua", "ruan", "rui", "run", "ruo",
    "sa", "sai", "san", "sang", "sao", "se", "sen", "seng", "sha", "shai", "shan", "shang", "shao", "she", "shei", "shen", "sheng", "shi", "shou", "shu", "shua", "shuai", "shuan", "shuang", "shui", "shun", "shuo", "si", "song", "sou", "su", "suan", "sui", "sun", "suo",
    "ta", "tai", "tan", "tang", "tao", "te", "teng", "ti", "tian", "tiao", "tie", "ting", "tong", "tou", "tu", "tuan", "tui", "tun", "tuo",
    "wa", "wai", "wan", "wang", "wei", "wen", "weng", "wo", "wu",
    "xi", "xia", "xian", "xiang", "xiao", "xie", "xin", "xing", "xiong", "xiu", "xu", "xuan", "xue", "xun",
    "ya", "yan", "yang", "yao", "ye", "yi", "yin", "ying", "yo", "yong", "you", "yu", "yuan", "yue", "yun",
    "za", "zai", "zan", "zang", "zao", "ze", "zei", "zen", "zeng", "zha", "zhai", "zhan", "zhang", "zhao", "zhe", "zhei", "zhen", "zheng", "zhi", "zhong", "zhou", "zhu", "zhua", "zhuai", "zhuan", "zhuang", "zhui", "zhun", "zhuo", "zi", "zong", "zou", "zu", "zuan", "zui", "zun", "zuo",
];

/// 判断字符串是否为合法音节。
pub fn is_syllable(s: &str) -> bool {
    SYLLABLES.binary_search(&s).is_ok()
}

/// 将用户输入归一化：转小写，`ü` 统一写作 `v`，剔除空格与分隔符。
pub fn normalize_input(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            'ü' | 'Ü' => out.push('v'),
            c if c.is_ascii_whitespace() || c == '\'' || c == '-' => continue,
            c => out.extend(c.to_lowercase()),
        }
    }
    out
}

/// 模糊音归一化：把常见易混淆声母/韵母折叠到同一形式。
pub fn canonical(syllable: &str, fuzzy: bool) -> String {
    if !fuzzy {
        return syllable.to_string();
    }
    let mut s = syllable.to_string();
    // 平翘舌声母
    for (from, to) in [("zh", "z"), ("ch", "c"), ("sh", "s")] {
        if let Some(rest) = s.strip_prefix(from) {
            s = format!("{to}{rest}");
            break;
        }
    }
    // 前后鼻音与鼻边音
    if let Some(rest) = s.strip_prefix('n') {
        if !rest.is_empty() && !rest.starts_with('v') {
            s = format!("l{rest}");
        }
    }
    for (from, to) in [
        ("iang", "ian"),
        ("uang", "uan"),
        ("ing", "in"),
        ("eng", "en"),
        ("ang", "an"),
    ] {
        if let Some(head) = s.strip_suffix(from) {
            s = format!("{head}{to}");
            break;
        }
    }
    s
}

/// 把拼音串按贪心最长音节切分；隔音符号 `'` / `-` 作为强制分隔。
pub fn split_syllables(input: &str) -> Vec<String> {
    let mut result = Vec::new();
    for part in input.split(|c: char| c == '\'' || c == '-') {
        let clean = normalize_input(part);
        let bytes = clean.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            let mut matched = None;
            for len in (1..=6).rev() {
                if i + len <= bytes.len() {
                    let candidate = &clean[i..i + len];
                    if is_syllable(candidate) {
                        matched = Some(len);
                        break;
                    }
                }
            }
            match matched {
                Some(len) => {
                    result.push(clean[i..i + len].to_string());
                    i += len;
                }
                None => {
                    // 无法识别的字符作为独立片段保留，避免丢字
                    let ch = clean[i..].chars().next().unwrap();
                    result.push(ch.to_string());
                    i += ch.len_utf8();
                }
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn syllable_table_is_sorted_and_unique() {
        assert!(SYLLABLES.windows(2).all(|w| w[0] < w[1]));
        assert!(is_syllable("ni"));
        assert!(is_syllable("zhuang"));
        assert!(!is_syllable("nii"));
    }

    #[test]
    fn normalize_handles_umlaut_and_case() {
        assert_eq!(normalize_input("Ni  Hao!"), "nihao!");
        assert_eq!(normalize_input("lv"), "lv");
    }

    #[test]
    fn fuzzy_canonical_folds_common_confusions() {
        assert_eq!(canonical("zhi", true), "zi");
        assert_eq!(canonical("zhi", false), "zhi");
        assert_eq!(canonical("jing", true), "jin");
    }

    #[test]
    fn split_syllables_greedy() {
        assert_eq!(split_syllables("nihao"), vec!["ni", "hao"]);
        assert_eq!(split_syllables("xian"), vec!["xian"]);
        assert_eq!(split_syllables("xi'an"), vec!["xi", "an"]);
    }
}
