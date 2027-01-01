use clap::Parser;
mod bili;
mod cli;
mod config;
mod format;
mod error;

#[tokio::main]
async fn main() {
    let args = cli::Args::parse();
    if let Err(e) = run(args).await { eprintln!("错误: {}", e); std::process::exit(1); }
}

async fn run(args: cli::Args) -> error::Result<()> {
    let cookie = config::load(args.cookie.as_deref())?;
    let client = bili::Client::new(cookie);
    let info = bili::view::fetch(&client, &args.target).await?;
    println!("标题: {}", info.title);
    for (i, p) in info.pages.iter().enumerate() {
        println!("P{}: cid={} {}", i + 1, p.cid, p.part);
    }
    Ok(())
}
