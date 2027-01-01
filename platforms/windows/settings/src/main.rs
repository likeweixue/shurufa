// 测试时保持控制台子系统，便于断言输出。
#![cfg_attr(not(test), windows_subsystem = "windows")]

// 与安装程序共用一套零依赖 Win32 声明。
#[path = "../../installer/src/win.rs"]
mod win;
#[path = "../../src/sound.rs"]
mod sound;
mod ui;

fn main() {
    ui::run();
}
