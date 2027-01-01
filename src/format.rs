use crate::bili::subtitle::Line;

/// 秒 → `[mm:ss]` 或超过一小时 `[h:mm:ss]`
pub fn timestamp(secs: f64) -> String {
    let total = secs.max(0.0) as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{:02}:{:02}:{:02}", h, m, s)
    } else {
        format!("{:02}:{:02}", m, s)
    }
}

fn srt_time(secs: f64) -> String {
    let total_ms = (secs.max(0.0) * 1000.0).round() as u64;
    let h = total_ms / 3_600_000;
    let m = (total_ms % 3_600_000) / 60_000;
    let s = (total_ms % 60_000) / 1000;
    let ms = total_ms % 1000;
    format!("{:02}:{:02}:{:02},{:03}", h, m, s, ms)
}

/// 带 [mm:ss] 时间戳的行式纯文本，跳过空内容行。
pub fn to_txt(lines: &[Line]) -> String {
    let mut out = String::new();
    for l in lines {
        let content = l.content.trim();
        if content.is_empty() {
            continue;
        }
        out.push_str(&format!("[{}] {}\n", timestamp(l.from), content));
    }
    out
}

/// 标准 SRT 字幕。
pub fn to_srt(lines: &[Line]) -> String {
    let mut out = String::new();
    let mut idx = 1usize;
    for l in lines {
        let content = l.content.trim();
        if content.is_empty() {
            continue;
        }
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            idx,
            srt_time(l.from),
            srt_time(l.to),
            content
        ));
        idx += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bili::subtitle::Line;

    fn l(from: f64, to: f64, content: &str) -> Line {
        Line { from, to, content: content.to_string() }
    }

    #[test]
    fn timestamp_formats() {
        assert_eq!(timestamp(0.0), "00:00");
        assert_eq!(timestamp(65.0), "01:05");
        assert_eq!(timestamp(3661.0), "01:01:01");
    }

    #[test]
    fn txt_lines_with_timestamps_and_skip_empty() {
        let lines = vec![l(0.0, 2.5, "你好"), l(2.5, 3.0, "  "), l(3661.0, 3662.0, "世界")];
        assert_eq!(to_txt(&lines), "[00:00] 你好\n[01:01:01] 世界\n");
    }

    #[test]
    fn srt_format() {
        let lines = vec![l(0.0, 2.5, "你好")];
        let s = to_srt(&lines);
        assert!(s.contains("1\n"), "序号从1开始: {}", s);
        assert!(s.contains("00:00:00,000 --> 00:00:02,500"), "时间轴: {}", s);
        assert!(s.contains("你好"));
    }
}
