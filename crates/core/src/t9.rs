//! 九键（T9）数字与拼音字母映射。
//!
//! 布局与手机九宫格一致：2=abc、3=def、4=ghi、5=jkl、6=mno、7=pqrs、8=tuv、9=wxyz。

/// 字母对应的数字键（`a`-`z`，不区分大小写）；非字母返回 `0`。
pub fn digit_of(letter: u8) -> u8 {
    match letter.to_ascii_lowercase() {
        b'a' | b'b' | b'c' => b'2',
        b'd' | b'e' | b'f' => b'3',
        b'g' | b'h' | b'i' => b'4',
        b'j' | b'k' | b'l' => b'5',
        b'm' | b'n' | b'o' => b'6',
        b'p' | b'q' | b'r' | b's' => b'7',
        b't' | b'u' | b'v' => b'8',
        b'w' | b'x' | b'y' | b'z' => b'9',
        _ => 0,
    }
}

/// 数字键对应的候选声母字母。
pub fn letters_of(digit: u8) -> &'static str {
    match digit {
        b'2' => "abc",
        b'3' => "def",
        b'4' => "ghi",
        b'5' => "jkl",
        b'6' => "mno",
        b'7' => "pqrs",
        b'8' => "tuv",
        b'9' => "wxyz",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_letters_to_digits() {
        assert_eq!(digit_of(b'a'), b'2');
        assert_eq!(digit_of(b'c'), b'2');
        assert_eq!(digit_of(b'z'), b'9');
        assert_eq!(digit_of(b'v'), b'8');
        assert_eq!(digit_of(b' '), 0);
        assert_eq!(letters_of(b'6'), "mno");
        assert_eq!(letters_of(b'7'), "pqrs");
        assert_eq!(letters_of(b'1'), "");
    }
}
