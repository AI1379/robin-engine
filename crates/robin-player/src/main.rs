mod app;
mod canvas;
mod playback;
mod renderer;
mod ui;

use std::{env, fs};

use anyhow::{Context, Result, ensure};
use robin_core::Story;

const DEMO: &str = include_str!("../../../assets/last-frame.json");
const USAGE: &str = "用法：robin-player [--check] [剧本.json]";

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1).peekable();
    if args.peek().is_some_and(|s| s == "--help" || s == "-h") {
        println!("{USAGE}\n--check  仅验证剧情图，不启动图形界面");
        return Ok(());
    }
    let check = args.next_if(|s| s == "--check").is_some();
    let path = args.next();
    ensure!(args.next().is_none(), USAGE);
    let story = match path {
        Some(path) => {
            let source = fs::read_to_string(&path).with_context(|| format!("无法读取 {path:?}"))?;
            Story::from_json(&source)?
        }
        None => Story::from_json(DEMO)?,
    };
    if check {
        println!(
            "《{}》剧情图校验通过，共 {} 个节点。",
            story.title(),
            story.nodes().len()
        );
        return Ok(());
    }
    app::run(&story)
}
