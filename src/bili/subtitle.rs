use crate::error::Result;
use super::{wbi, Client};

#[derive(Debug, Clone)]
pub struct Track {
    pub lan: String,
    pub lan_doc: String,
    pub url: String,
}

#[derive(Debug, Clone)]
pub struct Line {
    pub from: f64,
    pub to: f64,
    pub content: String,
}

/// 回退链：显式 lang 精确匹配 → ai-zh → 任何 ai- 前缀 → 任何人工字幕 → None
pub fn pick<'a>(tracks: &'a [Track], lang: Option<&str>) -> Option<&'a Track> {
    if let Some(want) = lang {
        return tracks.iter().find(|t| t.lan == want);
    }
    if let Some(t) = tracks.iter().find(|t| t.lan == "ai-zh") {
        return Some(t);
    }
    if let Some(t) = tracks.iter().find(|t| t.lan.starts_with("ai-")) {
        return Some(t);
    }
    tracks.first()
}

/// WBI 签名请求 player/wbi/v2，返回字幕轨列表。keys 由调用方获取一次复用（密钥约每天轮换）。
pub async fn list_tracks(
    client: &Client,
    keys: &(String, String),
    aid: i64,
    cid: i64,
) -> Result<Vec<Track>> {
    let (img, sub) = keys;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let signed = wbi::sign_params(
        &[
            ("aid".to_string(), aid.to_string()),
            ("cid".to_string(), cid.to_string()),
        ],
        &img,
        &sub,
        now,
    );
    let query = signed
        .iter()
        .map(|(k, v)| format!("{}={}", k, urlencoding_escape(v)))
        .collect::<Vec<_>>()
        .join("&");
    let url = format!("https://api.bilibili.com/x/player/wbi/v2?{}", query);
    let v = client.get_json(&url, &[]).await?;
    let arr = v["data"]["subtitle"]["subtitles"].as_array();
    let tracks = match arr {
        Some(arr) => arr
            .iter()
            .filter_map(|s| {
                Some(Track {
                    lan: s["lan"].as_str()?.to_string(),
                    lan_doc: s["lan_doc"].as_str().unwrap_or("").to_string(),
                    url: normalize_url(s["subtitle_url"].as_str()?),
                })
            })
            .collect(),
        None => vec![],
    };
    Ok(tracks)
}

/// 协议相对 URL 补 https: 前缀，保留全部 query 参数（含 auth_key）。
fn normalize_url(u: &str) -> String {
    if u.starts_with("//") {
        format!("https:{}", u)
    } else {
        u.to_string()
    }
}

fn urlencoding_escape(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// 下载字幕 JSON，解析 body，按 from 排序。空 body 返回空 Vec。
pub async fn download(client: &Client, track: &Track) -> Result<Vec<Line>> {
    let v: serde_json::Value = client.get_raw_json(&track.url).await?;
    let arr = v["body"].as_array();
    let mut lines: Vec<Line> = match arr {
        Some(arr) => arr
            .iter()
            .filter_map(|b| {
                Some(Line {
                    from: b["from"].as_f64()?,
                    to: b["to"].as_f64()?,
                    content: b["content"].as_str().unwrap_or("").to_string(),
                })
            })
            .collect(),
        None => vec![],
    };
    lines.sort_by(|a, b| a.from.partial_cmp(&b.from).unwrap_or(std::cmp::Ordering::Equal));
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(lan: &str) -> Track {
        Track { lan: lan.to_string(), lan_doc: lan.to_string(), url: String::new() }
    }

    #[test]
    fn pick_prefers_ai_zh_over_human() {
        let tracks = vec![t("zh-CN"), t("ai-zh")];
        assert_eq!(pick(&tracks, None).unwrap().lan, "ai-zh");
    }

    #[test]
    fn pick_falls_back_to_any_ai() {
        let tracks = vec![t("ai-en"), t("zh-CN")];
        assert_eq!(pick(&tracks, None).unwrap().lan, "ai-en");
    }

    #[test]
    fn pick_falls_back_to_human() {
        let tracks = vec![t("zh-CN")];
        assert_eq!(pick(&tracks, None).unwrap().lan, "zh-CN");
    }

    #[test]
    fn pick_empty_is_none() {
        assert!(pick(&[], None).is_none());
    }

    #[test]
    fn explicit_lang_no_fallback() {
        let tracks = vec![t("zh-CN")];
        assert!(pick(&tracks, Some("ai-zh")).is_none());
        let tracks2 = vec![t("ai-zh"), t("ai-en")];
        assert_eq!(pick(&tracks2, Some("ai-en")).unwrap().lan, "ai-en");
    }

    #[test]
    fn protocol_relative_url_gets_https() {
        assert_eq!(
            normalize_url("//i0.hdslb.com/sub.ai-zh.json?auth_key=abc"),
            "https://i0.hdslb.com/sub.ai-zh.json?auth_key=abc"
        );
    }
}
