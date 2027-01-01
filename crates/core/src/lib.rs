//! # 输入法核心引擎（shurufa-core）
//!
//! 轻量、离线、零第三方依赖的拼音输入核心：
//! - 覆盖全部标准普通话音节的常用字与高频词库
//! - 支持全拼、简拼、混合输入、前缀匹配与模糊音
//! - 用户词库本地持久化，自动记忆选词习惯
//! - 通过 C ABI 供 macOS / Windows / Android / iOS 原生宿主调用
//!
//! ```rust
//! use shurufa_core::Engine;
//!
//! let mut engine = Engine::default();
//! for ch in "nihao".chars() { engine.feed(ch); }
//! assert_eq!(engine.all_candidates()[0].text, "你好");
//! assert_eq!(engine.select(0).as_deref(), Some("你好"));
//! ```

pub mod config;
pub mod dict;
pub mod engine;
pub mod ffi;
pub mod pinyin;
pub mod phrases;
pub mod shuangpin;
pub mod t9;
pub mod wubi;

pub use config::Config;
pub use dict::{Dictionary, Entry};
pub use engine::{default_data_dir, Candidate, Engine, FeedResult};
