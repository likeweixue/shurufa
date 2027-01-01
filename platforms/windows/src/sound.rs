//! 键盘按键音效：内嵌 Cherry MX 红轴 / 青轴 / 茶轴实录 WAV。
//!
//! 音效来自 Clacketier（MIT）从 Mechvibes 音效包截取的按键声，
//! 详见 `platforms/windows/assets/sounds/LICENSE`。播放使用 `winmm` 的
//! `PlaySoundW(SND_MEMORY | SND_ASYNC)`，不落临时文件、不阻塞按键。

use std::sync::atomic::{AtomicUsize, Ordering};

pub const PACK_RED: &str = "red";
pub const PACK_BLUE: &str = "blue";
pub const PACK_BROWN: &str = "brown";

pub const KIND_KEY: u8 = 0;
pub const KIND_SPACE: u8 = 1;
pub const KIND_ENTER: u8 = 2;
pub const KIND_BACKSPACE: u8 = 3;

/// 可选音色：(配置值, 显示名)。
pub const PACKS: [(&str, &str); 3] = [
    (PACK_RED, "红轴"),
    (PACK_BLUE, "青轴"),
    (PACK_BROWN, "茶轴"),
];

const RED_KEYS: [&[u8]; 4] = [
    include_bytes!("../assets/sounds/mx-red/key-1.wav"),
    include_bytes!("../assets/sounds/mx-red/key-2.wav"),
    include_bytes!("../assets/sounds/mx-red/key-3.wav"),
    include_bytes!("../assets/sounds/mx-red/key-4.wav"),
];
const RED_SPACE: &[u8] = include_bytes!("../assets/sounds/mx-red/space.wav");
const RED_ENTER: &[u8] = include_bytes!("../assets/sounds/mx-red/enter.wav");
const RED_BACKSPACE: &[u8] = include_bytes!("../assets/sounds/mx-red/backspace.wav");

const BLUE_KEYS: [&[u8]; 4] = [
    include_bytes!("../assets/sounds/mx-blue/key-1.wav"),
    include_bytes!("../assets/sounds/mx-blue/key-2.wav"),
    include_bytes!("../assets/sounds/mx-blue/key-3.wav"),
    include_bytes!("../assets/sounds/mx-blue/key-4.wav"),
];
const BLUE_SPACE: &[u8] = include_bytes!("../assets/sounds/mx-blue/space.wav");
const BLUE_ENTER: &[u8] = include_bytes!("../assets/sounds/mx-blue/enter.wav");
const BLUE_BACKSPACE: &[u8] = include_bytes!("../assets/sounds/mx-blue/backspace.wav");

const BROWN_KEYS: [&[u8]; 4] = [
    include_bytes!("../assets/sounds/mx-brown/key-1.wav"),
    include_bytes!("../assets/sounds/mx-brown/key-2.wav"),
    include_bytes!("../assets/sounds/mx-brown/key-3.wav"),
    include_bytes!("../assets/sounds/mx-brown/key-4.wav"),
];
const BROWN_SPACE: &[u8] = include_bytes!("../assets/sounds/mx-brown/space.wav");
const BROWN_ENTER: &[u8] = include_bytes!("../assets/sounds/mx-brown/enter.wav");
const BROWN_BACKSPACE: &[u8] = include_bytes!("../assets/sounds/mx-brown/backspace.wav");

static VARIANT: AtomicUsize = AtomicUsize::new(0);

const SND_ASYNC: u32 = 0x0001;
const SND_NODEFAULT: u32 = 0x0002;
const SND_MEMORY: u32 = 0x0004;

#[cfg(target_os = "windows")]
#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(psz_sound: *const u16, hmod: usize, fdw_sound: u32) -> i32;
}

/// 播放一次按键音效；非 Windows 平台为空实现，便于核心/测试交叉编译。
pub fn play(pack: &str, kind: u8) {
    #[cfg(target_os = "windows")]
    {
        let (keys, space, enter, backspace) = match pack {
            PACK_BLUE => (&BLUE_KEYS[..], BLUE_SPACE, BLUE_ENTER, BLUE_BACKSPACE),
            PACK_BROWN => (&BROWN_KEYS[..], BROWN_SPACE, BROWN_ENTER, BROWN_BACKSPACE),
            _ => (&RED_KEYS[..], RED_SPACE, RED_ENTER, RED_BACKSPACE),
        };
        let data: &'static [u8] = match kind {
            KIND_SPACE => space,
            KIND_ENTER => enter,
            KIND_BACKSPACE => backspace,
            _ => {
                let i = VARIANT.fetch_add(1, Ordering::Relaxed) % keys.len();
                keys[i]
            }
        };
        unsafe {
            PlaySoundW(
                data.as_ptr() as *const u16,
                0,
                SND_ASYNC | SND_MEMORY | SND_NODEFAULT,
            );
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (pack, kind);
    }
}
