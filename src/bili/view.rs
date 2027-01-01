use crate::error::{Error, Result};
use super::Client;

pub struct VideoInfo {
    pub aid: i64,
    pub title: String,
    pub pages: Vec<Page>,
}

pub struct Page {
    pub cid: i64,
    pub part: String,
}

/// 从输入中提取 BV 号或 av 号。接受完整 URL、裸 BV 号、av123。
pub fn extract_id(input: &str) -> Result<String> {
    let s = input.trim();
    if let Some(c) = find_bvid(s) {
        return Ok(c.to_string());
    }
    if let Some(r) = find_av(s) {
        return Ok(format!("av{}", &s[r.start + 2..r.end]));
    }
    if s.starts_with("https://b23.tv/") || s.starts_with("http://b23.tv/") {
        return Err(Error::with_hint(
            "暂不支持 b23.tv 短链",
            "请在浏览器中打开短链后复制完整地址",
        ));
    }
    Err(Error::with_hint(
        format!("无法从输入中识别 BV 号或 av 号: {}", s),
        "支持格式: B站视频链接、BVxxxx、avxxxx",
    ))
}

fn find_bvid(s: &str) -> Option<&str> {
    let i = s.find("BV")?;
    let rest = &s[i + 2..];
    let end = rest
        .char_indices()
        .take_while(|(_, c)| c.is_ascii_alphanumeric())
        .last()
        .map(|(idx, c)| idx + c.len_utf8())
        .unwrap_or(0);
    if end == 0 {
        return None;
    }
    Some(&s[i..i + 2 + end])
}

fn find_av(s: &str) -> Option<std::ops::Range<usize>> {
    let lower = s.to_ascii_lowercase();
    let i = lower.find("av")?;
    let rest = &lower[i + 2..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    Some(i..i + 2 + digits.len())
}

/// 请求 view API 获取视频信息与分P列表。
pub async fn fetch(client: &Client, bvid_or_av: &str) -> Result<VideoInfo> {
    let id = extract_id(bvid_or_av)?;
    let params = vec![(
        if id.starts_with('B') { "bvid" } else { "aid" },
        if id.starts_with('B') { id.to_string() } else { id.trim_start_matches("av").to_string() },
    )];
    let v = client
        .get_json("https://api.bilibili.com/x/web-interface/view", &params)
        .await?;
    let data = &v["data"];
    let aid = data["aid"].as_i64().ok_or_else(|| Error::new("view 返回缺少 aid"))?;
    let title = data["title"].as_str().unwrap_or("").to_string();
    let pages_arr = data["pages"].as_array();
    let pages = match pages_arr {
        Some(arr) if !arr.is_empty() => arr
            .iter()
            .filter_map(|p| Some(Page {
                cid: p["cid"].as_i64()?,
                part: p["part"].as_str().unwrap_or("").to_string(),
            }))
            .collect(),
        _ => vec![Page {
            cid: data["cid"].as_i64().ok_or_else(|| Error::new("view 返回缺少 cid"))?,
            part: title.clone(),
        }],
    };
    Ok(VideoInfo { aid, title, pages })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_url_with_bvid() {
        assert_eq!(
            extract_id("https://www.bilibili.com/video/BV1GJ411x7h7/").unwrap(),
            "BV1GJ411x7h7"
        );
    }

    #[test]
    fn bare_bvid() {
        assert_eq!(extract_id("BV1GJ411x7h7").unwrap(), "BV1GJ411x7h7");
    }

    #[test]
    fn av_number() {
        assert_eq!(extract_id("av170001").unwrap(), "av170001");
        assert_eq!(extract_id("https://www.bilibili.com/video/av170001").unwrap(), "av170001");
    }

    #[test]
    fn short_link_rejected() {
        assert!(extract_id("https://b23.tv/x").is_err());
    }

    #[test]
    fn garbage_rejected() {
        assert!(extract_id("hello").is_err());
    }
}

#[cfg(test)]
mod extra_tests {
    use super::*;

    #[test]
    fn lowercase_bvid_in_url() {
        // 用户复制时可能整串小写化? BV 号大小写敏感，但 av 前缀常被打成 AV
        assert!(extract_id("AV170001").is_ok());
    }

    #[test]
    fn url_with_query_and_params() {
        assert_eq!(
            extract_id("https://www.bilibili.com/video/BV1GJ411x7h7?p=2&t=30").unwrap(),
            "BV1GJ411x7h7"
        );
    }

    #[test]
    fn bvid_followed_by_chinese_text() {
        assert_eq!(
            extract_id("B站 BV1GJ411x7h7 这期讲摄影").unwrap(),
            "BV1GJ411x7h7"
        );
    }

    #[test]
    fn av_inside_bvid_url_not_confused() {
        // BV号里不含 av，但 "renew" 之类词含 "av"? 检查 find_bvid 优先
        assert_eq!(extract_id("BV1uvav123").unwrap(), "BV1uvav123");
    }
}
