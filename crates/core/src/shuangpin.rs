//! 微软拼音双拼方案：两键一个音节，解码为连续全拼串供引擎查询。
//!
//! 声母键：`zh=v`、`ch=i`、`sh=u`，`o` 表示零声母；其余声母用自身键。
//! 韵母键按微软拼音方案排布，部分键位随声母（`j/q/x/y`、`g/k/h` 等）取不同韵母。

/// 声母键解码（返回空串表示零声母）。
fn initial(key: u8) -> &'static str {
    match key {
        b'b' => "b",
        b'p' => "p",
        b'm' => "m",
        b'f' => "f",
        b'd' => "d",
        b't' => "t",
        b'n' => "n",
        b'l' => "l",
        b'g' => "g",
        b'k' => "k",
        b'h' => "h",
        b'j' => "j",
        b'q' => "q",
        b'x' => "x",
        b'r' => "r",
        b'z' => "z",
        b'c' => "c",
        b's' => "s",
        b'y' => "y",
        b'w' => "w",
        b'v' => "zh",
        b'i' => "ch",
        b'u' => "sh",
        b'o' => "",
        _ => "",
    }
}

/// 韵母键解码；`sm` 为声母键字节，用于消歧。
fn final_for(key: u8, sm: u8) -> &'static str {
    let palatal = matches!(sm, b'j' | b'q' | b'x' | b'y');
    let zero = sm == b'o';
    let guttural = matches!(sm, b'g' | b'k' | b'h' | b'v' | b'i' | b'u');
    match key {
        b'a' => "a",
        b'b' => "ou",
        b'c' => "iao",
        b'd' => {
            if palatal || matches!(sm, b'l' | b'n') {
                "iang"
            } else {
                "uang"
            }
        }
        b'e' => "e",
        b'f' => "en",
        b'g' => "eng",
        b'h' => "ang",
        b'i' => "i",
        b'j' => "an",
        b'k' => "ao",
        b'l' => "ai",
        b'm' => "ian",
        b'n' => "in",
        b'o' => "uo",
        b'p' => "un",
        b'q' => "ing",
        b'r' => "uan",
        b's' => {
            if palatal {
                "iong"
            } else {
                "ong"
            }
        }
        b't' => "ue",
        b'u' => "u",
        b'v' => {
            if palatal || matches!(sm, b'l' | b'n') {
                "v"
            } else {
                "ui"
            }
        }
        b'w' => {
            if guttural || zero {
                "ua"
            } else {
                "ia"
            }
        }
        b'x' => "ie",
        b'y' => {
            if palatal || matches!(sm, b'l' | b'n') {
                "v"
            } else {
                "uai"
            }
        }
        b'z' => "ei",
        _ => "",
    }
}

/// 把双拼编码串解码为连续全拼串；末尾不足两键的残键忽略（渐进输入）。
pub fn decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = String::with_capacity(raw.len() * 3);
    let mut i = 0;
    while i + 1 < bytes.len() {
        let sm = bytes[i];
        let fk = bytes[i + 1];
        if !sm.is_ascii_lowercase() || !fk.is_ascii_lowercase() {
            break;
        }
        out.push_str(initial(sm));
        out.push_str(final_for(fk, sm));
        i += 2;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::decode;

    #[test]
    fn decode_common_words() {
        // 你好 = ni + hk(k=ao) → nihao
        assert_eq!(decode("nihk"), "nihao");
        // 中国 = vg(zh+eng) + go(g+uo) → zhengguo；一般写作 vg + go
        assert_eq!(decode("vggo"), "zhengguo");
        assert_eq!(decode("vgo"), "zheng");
    }

    #[test]
    fn odd_length_keeps_complete_pairs() {
        assert_eq!(decode("n"), "");
        assert_eq!(decode("nih"), "ni");
    }

    #[test]
    fn zero_initial() {
        assert_eq!(decode("oj"), "an");
        assert_eq!(decode("ol"), "ai");
    }
}
