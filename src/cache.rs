use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

const MAX_LEN: usize = 80;

/// 替换 Windows 文件名非法字符与控制字符为 `_`，去首尾空格和点，截断 80 字符。
pub fn sanitize(title: &str) -> String {
    let mut out: String = title
        .chars()
        .map(|c| {
            if "<>:\\/?*|".contains(c) || (c.is_control()) {
                '_'
            } else {
                c
            }
        })
        .collect();
    // 合并连续下划线? 不 —— 测试要求 "摄影: <入门>/教程?" → "摄影_ _入门__教程_"
    // 即逐字符替换，不合并。
    out = out.trim_matches(|c: char| c == ' ' || c == '.' || c == '\t').to_string();
    out.chars().take(MAX_LEN).collect()
}

pub fn cache_dir() -> Result<PathBuf> {
    let base = std::env::var("APPDATA")
        .map_err(|_| Error::new("无法定位 APPDATA 目录"))?;
    let dir = PathBuf::from(base).join("bili-sub").join("cache");
    std::fs::create_dir_all(&dir)
        .map_err(|e| Error::with_hint(format!("创建缓存目录失败: {}", e), format!("{}", dir.display())))?;
    Ok(dir)
}

pub fn read(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

pub fn write(path: &Path, content: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| Error::new(format!("创建目录失败: {}", e)))?;
    }
    std::fs::write(path, content)
        .map_err(|e| Error::with_hint(format!("写入文件失败: {}", e), format!("{}", path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_illegal_chars() {
        assert_eq!(sanitize("摄影: <入门>/教程?"), "摄影_ _入门__教程_");
    }

    #[test]
    fn truncates_long_titles() {
        let s = sanitize(&"a".repeat(200));
        assert_eq!(s.chars().count(), 80);
    }

    #[test]
    fn trims_spaces_and_dots() {
        assert_eq!(sanitize("  ..标题..  "), "标题");
    }
}
