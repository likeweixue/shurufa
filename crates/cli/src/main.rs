//! 输入法命令行体验与词库管理工具。
//!
//! 直接输入拼音可查看候选；不带参数进入交互式模拟输入；
//! 也可通过子命令管理本地词库与配置。

use std::env;
use std::fs;
use std::io::{self, Write};
use std::process::ExitCode;

use shurufa_core::{Engine, FeedResult};

type AppResult<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const BANNER: &str = "人民的输入法 · 轻量离线拼音引擎";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let result = match args.get(1).map(String::as_str) {
        Some("add") => cmd_add(&args[2..]),
        Some("import") => cmd_import(&args[2..]),
        Some("dict") => cmd_dict(&args[2..]),
        Some("config") => cmd_config(&args[2..]),
        Some("path") => cmd_path(),
        Some("help") | Some("-h") | Some("--help") => {
            print_help();
            Ok(())
        }
        Some("--version") | Some("-V") => {
            println!("shurufa {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some(query) if !query.starts_with('-') => cmd_query(query),
        _ => repl(),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("错误：{err}");
            ExitCode::FAILURE
        }
    }
}

fn print_help() {
    println!(
        "{BANNER} v{}\n\
         \n\
         用法：\n\
           shurufa                      进入交互式模拟输入\n\
           shurufa <拼音>               查询候选词（如 shurufa nihao）\n\
           shurufa add <词> <拼音>      添加用户词（自动保存到本地）\n\
           shurufa import <词库文件>    导入文本词库（每行：拼音\\t词\\t权重）\n\
           shurufa dict [拼音]          查看词库统计或按拼音前缀检索\n\
           shurufa config [--fuzzy on|off] [--page N] [--learn on|off] [--english on|off]\n\
           shurufa path                 显示本地数据目录\n\
         \n\
         数据目录可用环境变量 SHURUFA_DATA_DIR 覆盖。",
        env!("CARGO_PKG_VERSION")
    );
}

fn cmd_query(query: &str) -> AppResult<()> {
    let mut engine = Engine::new();
    let mut committed = String::new();
    for ch in query.chars() {
        match engine.feed(ch) {
            FeedResult::Composing(_) => {}
            FeedResult::Commit(text) => committed.push_str(&text),
        }
    }
    if !committed.is_empty() {
        println!("直出文本：{committed}");
    }
    if !engine.is_composing() {
        return Ok(());
    }
    let cands = engine.all_candidates();
    if cands.is_empty() {
        println!("没有匹配候选：{}", engine.buffer());
        return Ok(());
    }
    println!("[{}] 候选 {} 条：", engine.buffer(), cands.len());
    for (i, c) in cands.iter().take(50).enumerate() {
        let tag = if c.is_user { "用户" } else { "内置" };
        println!("{:>2}. {:<12} {:<20} {}", i + 1, c.text, c.pinyin, tag);
    }
    Ok(())
}

fn cmd_add(args: &[String]) -> AppResult<()> {
    if args.len() < 2 {
        return Err("用法：shurufa add <词> <拼音>".into());
    }
    let mut engine = Engine::new();
    engine
        .add_word(&args[0], &args[1])
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    println!("已添加用户词：{} ({})", args[0], args[1]);
    Ok(())
}

fn cmd_import(args: &[String]) -> AppResult<()> {
    let path = args.first().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "用法：shurufa import <词库文件>"))?;
    let text = fs::read_to_string(path)?;
    let mut engine = Engine::new();
    let n = engine.import_dict(&text);
    engine.save()?;
    println!("已导入 {n} 条词条");
    Ok(())
}

fn cmd_dict(args: &[String]) -> AppResult<()> {
    let engine = Engine::new();
    let entries = engine.dictionary().entries();
    let user_count = entries.iter().filter(|e| e.user).count();
    if args.is_empty() {
        println!("词条总数：{}（内置 {}，用户 {}）", entries.len(), entries.len() - user_count, user_count);
        println!("数据目录：{}", engine.data_dir().display());
        return Ok(());
    }
    let prefix = args[0].to_ascii_lowercase();
    let matched: Vec<_> = entries
        .iter()
        .filter(|e| e.pinyin().replace(' ', "").starts_with(&prefix))
        .collect();
    println!("拼音以「{prefix}」开头：{} 条", matched.len());
    for e in matched.iter().take(50) {
        println!("  {:<20} {:<12} {}", e.pinyin(), e.word, e.weight.round() as i32);
    }
    Ok(())
}

fn cmd_config(args: &[String]) -> AppResult<()> {
    let mut engine = Engine::new();
    let mut cfg = engine.config().clone();
    let mut i = 0;
    while i < args.len() {
        let key = args[i].as_str();
        let value = args.get(i + 1).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, format!("选项 {key} 缺少值"))
        })?;
        match key {
            "--fuzzy" => cfg.fuzzy_pinyin = parse_bool(value)?,
            "--learn" => cfg.auto_learn = parse_bool(value)?,
            "--english" => cfg.english_mode = parse_bool(value)?,
            "--page" => {
                cfg.page_size = value
                    .parse::<usize>()
                    .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "page_size 需为整数"))?
                    .clamp(1, 50);
            }
            _ => return Err(format!("未知选项：{key}").into()),
        }
        i += 2;
    }
    engine.set_config(cfg);
    let c = engine.config();
    println!(
        "fuzzy_pinyin = {}\npage_size = {}\nauto_learn = {}\nenglish_mode = {}\n配置文件：{}",
        c.fuzzy_pinyin,
        c.page_size,
        c.auto_learn,
        c.english_mode,
        engine.data_dir().join("config.toml").display()
    );
    Ok(())
}

fn cmd_path() -> AppResult<()> {
    println!("{}", shurufa_core::default_data_dir().display());
    Ok(())
}

fn parse_bool(s: &str) -> AppResult<bool> {
    match s.to_ascii_lowercase().as_str() {
        "on" | "true" | "1" | "yes" => Ok(true),
        "off" | "false" | "0" | "no" => Ok(false),
        _ => Err(format!("布尔值请填 on/off：{s}").into()),
    }
}

fn repl() -> AppResult<()> {
    let mut engine = Engine::new();
    let mut committed = String::new();
    println!("{BANNER} v{}", env!("CARGO_PKG_VERSION"));
    println!("输入拼音后回车查看候选；输入序号选词，0 原样上屏，n/p 翻页，q 退出，空行输出已上屏文本。");

    loop {
        print!("拼音> ");
        io::stdout().flush()?;
        let mut line = String::new();
        if io::stdin().read_line(&mut line)? == 0 {
            break;
        }
        let line = line.trim();
        if line.eq_ignore_ascii_case("q") || line.eq_ignore_ascii_case("quit") {
            break;
        }
        if line.is_empty() {
            println!("已上屏：{committed}");
            continue;
        }
        for ch in line.chars() {
            if let FeedResult::Commit(text) = engine.feed(ch) {
                committed.push_str(&text);
            }
        }
        if !engine.is_composing() {
            continue;
        }
        loop {
            let page = engine.page_candidates();
            if page.is_empty() {
                println!("无候选，按 0 原样上屏");
            } else {
                println!("[{}] 第 {}/{} 页：", engine.buffer(), engine.page() + 1, engine.page_count());
                for (i, c) in page.iter().enumerate() {
                    let mark = if c.is_user { "*" } else { " " };
                    print!(" {}. {}{}", i + 1, c.text, mark);
                }
                println!();
            }
            print!("选择> ");
            io::stdout().flush()?;
            let mut choice = String::new();
            if io::stdin().read_line(&mut choice)? == 0 {
                return Ok(());
            }
            match choice.trim() {
                "n" | "+" => {
                    engine.flip_page(1);
                }
                "p" | "-" => {
                    engine.flip_page(-1);
                }
                "0" | "" => {
                    committed.push_str(&engine.commit_raw());
                    break;
                }
                s => {
                    if let Ok(idx) = s.parse::<usize>() {
                        if idx >= 1 && idx <= page.len() {
                            if let Some(text) = engine.select(idx - 1) {
                                committed.push_str(&text);
                            }
                            break;
                        }
                    }
                    println!("请输入 1-{}、0、n 或 p", page.len().max(1));
                }
            }
        }
        engine.save()?;
    }
    println!("已上屏：{committed}");
    Ok(())
}
