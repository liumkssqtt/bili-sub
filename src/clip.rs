use std::io::Write;
use std::process::{Command, Stdio};

use crate::error::{Error, Result};

/// 调 Windows clip.exe 复制文本到剪贴板。失败只 warn，不中断。
pub fn copy(text: &str) -> Result<()> {
    let mut child = Command::new("clip.exe")
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| Error::with_hint(format!("启动 clip.exe 失败: {}", e), "剪贴板复制不可用，可忽略"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(text.as_bytes());
    }
    let status = child
        .wait()
        .map_err(|e| Error::new(format!("等待 clip.exe 失败: {}", e)))?;
    if !status.success() {
        eprintln!("警告: 剪贴板复制失败（不影响字幕文件）");
    }
    Ok(())
}
