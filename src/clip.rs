use std::io::Write;
use std::process::{Command, Stdio};

use crate::error::{Error, Result};

/// 调 Windows 剪贴板复制文本。
///
/// 直接写 UTF-8 给 clip.exe 会被按控制台代码页（中文系统 cp936/GBK）解码导致乱码，
/// 因此先 `chcp 65001` 切到 UTF-8 代码页再调 clip。写失败只 warn，不中断。
pub fn copy(text: &str) -> Result<()> {
    let mut child = Command::new("cmd")
        .args(["/c", "chcp 65001 >nul & clip"])
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| Error::with_hint(format!("启动剪贴板进程失败: {}", e), "剪贴板复制不可用，可忽略"))?;
    let mut write_failed = false;
    if let Some(mut stdin) = child.stdin.take() {
        if stdin.write_all(text.as_bytes()).is_err() {
            write_failed = true;
        }
    }
    let status = child
        .wait()
        .map_err(|e| Error::new(format!("等待剪贴板进程失败: {}", e)))?;
    if write_failed || !status.success() {
        eprintln!("警告: 剪贴板复制失败（不影响字幕文件）");
    }
    Ok(())
}
