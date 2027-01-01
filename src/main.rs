use std::path::PathBuf;

use clap::Parser;

mod bili;
mod cache;
mod cli;
mod clip;
mod config;
mod error;
mod format;

use error::{Error, Result};

#[tokio::main]
async fn main() {
    let args = cli::Args::parse();
    if let Err(e) = run(args).await {
        eprintln!("错误: {}", e);
        std::process::exit(1);
    }
}

async fn run(args: cli::Args) -> Result<()> {
    let cookie = config::load(args.cookie.as_deref())?;
    let client = bili::Client::new(cookie);

    let info = bili::view::fetch(&client, &args.target).await?;
    println!("视频: {}", info.title);

    let pages: Vec<&bili::view::Page> = if args.all_pages {
        info.pages.iter().collect()
    } else {
        info.pages.iter().take(1).collect()
    };

    let ext = match args.format {
        cli::Format::Txt => "txt",
        cli::Format::Srt => "srt",
    };
    let base_title = cache::sanitize(&info.title);
    let cache_dir = cache::cache_dir()?;
    let out_dir = args
        .output
        .clone()
        .unwrap_or(cache_dir.clone());

    let mut all_text = String::new();
    let mut saved: Vec<PathBuf> = Vec::new();
    // WBI 密钥每进程取一次，多 P 循环复用（密钥约每天轮换，避免逐 P 重复请求触发风控）
    let mut wbi_keys: Option<(String, String)> = None;

    for (i, page) in pages.iter().enumerate() {
        let keys = match &wbi_keys {
            Some(k) => k.clone(),
            None => {
                let k = bili::wbi::fetch_keys(&client).await?;
                wbi_keys = Some(k.clone());
                k
            }
        };
        let tracks = bili::subtitle::list_tracks(&client, &keys, info.aid, page.cid).await?;
        if args.list {
            println!("P{} [{}] 可用字幕轨:", i + 1, page.part);
            if tracks.is_empty() {
                println!("  （无字幕。若视频网页上显示有AI字幕，多为 cookie 未配置或失效）");
            }
            for t in &tracks {
                println!("  {} ({})", t.lan, t.lan_doc);
            }
            continue;
        }
        let track = bili::subtitle::pick(&tracks, args.lang.as_deref()).ok_or_else(|| {
            Error::with_hint(
                format!("P{} 没有匹配的字幕轨", i + 1),
                "用 --list 查看可用字幕轨；AI字幕需登录 cookie",
            )
        })?;
        let fname = if pages.len() > 1 {
            format!("{}-P{}.{}", base_title, i + 1, ext)
        } else {
            format!("{}.{}", base_title, ext)
        };
        // -o 是文件还是目录：多 P 一定是目录；单 P 且路径带扩展名且不是已存在目录 → 文件
        let user_file = match &args.output {
            Some(o) if pages.len() == 1 => {
                o.extension().is_some() && !o.is_dir()
            }
            _ => false,
        };
        let path = if user_file {
            args.output.clone().unwrap()
        } else {
            out_dir.join(&fname)
        };

        let text = if !args.refresh && !user_file {
            if let Some(cached) = cache::read(&path) {
                eprintln!("P{}: 使用缓存 {}（--refresh 可强制重下）", i + 1, path.display());
                Some(cached)
            } else {
                None
            }
        } else {
            None
        };

        let text = match text {
            Some(t) => t,
            None => {
                let lines = bili::subtitle::download(&client, track).await?;
                if lines.is_empty() {
                    return Err(Error::with_hint(
                        format!("P{} 字幕内容为空", i + 1),
                        "该视频可能确实没有此字幕，换一个 --lang 试试",
                    ));
                }
                let t = match args.format {
                    cli::Format::Txt => format::to_txt(&lines),
                    cli::Format::Srt => format::to_srt(&lines),
                };
                cache::write(&path, &t)?;
                eprintln!(
                    "P{}: 已下载 {} ({} 句, 语言: {})",
                    i + 1,
                    path.display(),
                    lines.len(),
                    track.lan
                );
                t
            }
        };
        all_text.push_str(&text);
        saved.push(path);
    }

    if args.list {
        return Ok(());
    }

    if !args.no_clipboard && !all_text.is_empty() {
        clip::copy(&all_text)?;
        println!("全文已复制到剪贴板（{} 字符），可直接粘贴给大模型", all_text.chars().count());
    }
    for p in &saved {
        println!("文件: {}", p.display());
    }
    Ok(())
}
