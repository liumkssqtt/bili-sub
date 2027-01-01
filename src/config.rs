use std::path::PathBuf;

use crate::error::{Error, Result};

pub fn config_path() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("bili-sub").join("config.toml")
}

/// 宽容解析用户粘贴的 cookie 串：去首尾引号、去换行、去空段、段内去多余空白。
pub fn normalize_cookie(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('"').trim_matches('\'').trim();
    trimmed
        .split([';', ',', '\r', '\n'])
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(""))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("; ")
}

fn cookie_hint() -> String {
    "获取方法：Chrome 登录 bilibili.com → F12 → Application → Cookies → https://www.bilibili.com \
     → 复制 SESSDATA 的值，写入配置文件的 cookie 字段（见 README）"
        .to_string()
}

fn read_from_file(path: &std::path::Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(|e| {
        Error::with_hint(
            format!("读取 cookie 文件失败: {}", e),
            format!("确认文件路径正确: {}", path.display()),
        )
    })
}

/// 优先级：显式字符串/文件路径 > %APPDATA%\bili-sub\config.toml 的 cookie 字段。
pub fn load(explicit: Option<&str>) -> Result<String> {
    let raw = if let Some(e) = explicit {
        let p = PathBuf::from(e);
        if p.is_file() {
            read_from_file(&p)?
        } else {
            e.to_string()
        }
    } else {
        let path = config_path();
        if !path.is_file() {
            return Err(Error::with_hint("未配置 cookie", cookie_hint()));
        }
        let text = read_from_file(&path)?;
        let value: toml::Value = text
            .parse()
            .map_err(|e| Error::with_hint(format!("配置文件解析失败: {}", e), format!("文件: {}", path.display())))?;
        value
            .get("cookie")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string()
    };

    let cookie = normalize_cookie(&raw);
    if cookie.is_empty() {
        return Err(Error::with_hint("cookie 为空", cookie_hint()));
    }
    Ok(cookie)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_pair_passthrough() {
        assert_eq!(normalize_cookie("SESSDATA=abc"), "SESSDATA=abc");
    }

    #[test]
    fn multiline_and_empty_segments_cleaned() {
        assert_eq!(
            normalize_cookie("  SESSDATA=abc;\n bili_jct=def ;; "),
            "SESSDATA=abc; bili_jct=def"
        );
    }

    #[test]
    fn surrounding_quotes_stripped() {
        assert_eq!(normalize_cookie("\"SESSDATA=abc\""), "SESSDATA=abc");
    }

    #[test]
    fn blank_input_yields_empty() {
        assert_eq!(normalize_cookie("  \n ;  ;"), "");
    }

    #[test]
    fn newline_separated_without_semicolons() {
        assert_eq!(
            normalize_cookie("SESSDATA=abc\nbili_jct=def"),
            "SESSDATA=abc; bili_jct=def"
        );
    }
}
