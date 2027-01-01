use std::path::PathBuf;

use clap::Parser;

#[derive(Parser, Debug)]
#[command(name = "bili-sub", about = "下载B站视频AI字幕，输出对大模型友好的文本")]
pub struct Args {
    /// B站视频链接、BV号或av号
    pub target: String,

    /// 输出目录或文件路径（默认写入缓存目录）
    #[arg(short, long)]
    pub output: Option<PathBuf>,

    /// 输出格式: txt（带[mm:ss]时间戳）或 srt
    #[arg(long, value_enum, default_value = "txt")]
    pub format: Format,

    /// 指定字幕语言代码（默认自动优先 ai-zh）
    #[arg(long)]
    pub lang: Option<String>,

    /// 只列出可用字幕轨，不下载
    #[arg(long)]
    pub list: bool,

    /// 多P视频下载全部P（默认只下第1P）
    #[arg(long)]
    pub all_pages: bool,

    /// 忽略缓存强制重新下载
    #[arg(long)]
    pub refresh: bool,

    /// 不复制全文到剪贴板
    #[arg(long)]
    pub no_clipboard: bool,

    /// 临时指定 cookie 字符串或 cookie 文件路径（覆盖配置文件）
    #[arg(long)]
    pub cookie: Option<String>,
}

#[derive(clap::ValueEnum, Clone, Debug, PartialEq)]
pub enum Format {
    Txt,
    Srt,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn defaults_with_bvid_only() {
        let a = Args::parse_from(["bili-sub", "BV1xx"]);
        assert_eq!(a.target, "BV1xx");
        assert!(matches!(a.format, Format::Txt));
        assert!(a.output.is_none());
        assert!(a.lang.is_none());
        assert!(!a.list && !a.all_pages && !a.refresh && !a.no_clipboard);
        assert!(a.cookie.is_none());
    }

    #[test]
    fn flags_parse() {
        let a = Args::parse_from([
            "bili-sub", "BV1xx", "--format", "srt", "--all-pages", "--list",
        ]);
        assert!(matches!(a.format, Format::Srt));
        assert!(a.all_pages && a.list);
    }
}
