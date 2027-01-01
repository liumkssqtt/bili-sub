use super::{Client, REFERER, UA};
use crate::error::Result;

impl Client {
    pub fn new(cookie: String) -> Self {
        Client {
            http: reqwest::Client::new(),
            cookie,
        }
    }

    /// GET 一个 B 站 API，返回 JSON。code != 0 时映射为可操作的错误。
    pub async fn get_json(&self, url: &str, params: &[(&str, String)]) -> Result<serde_json::Value> {
        let resp = self
            .http
            .get(url)
            .query(params)
            .header("User-Agent", UA)
            .header("Referer", REFERER)
            .header("Cookie", &self.cookie)
            .send()
            .await?;
        let v: serde_json::Value = resp.json().await?;
        let code = v.get("code").and_then(|c| c.as_i64()).unwrap_or(0);
        match code {
            0 => Ok(v),
            -101 => Err(crate::error::Error::with_hint("未登录或 cookie 失效", "请更新 SESSDATA（获取方法见 README）")),
            -404 => Err(crate::error::Error::new("视频不存在（code -404）")),
            -412 => Err(crate::error::Error::with_hint("触发B站风控（code -412）", "请稍后再试，或更换网络环境")),
            other => {
                let msg = v.get("message").and_then(|m| m.as_str()).unwrap_or("未知错误");
                Err(crate::error::Error::new(format!("B站接口返回 code {}: {}", other, msg)))
            }
        }
    }
}

impl Client {
    /// GET 一个非 B 站 API 域名的 JSON（如字幕 CDN），只带 UA/Referer，不检查 code。
    pub async fn get_raw_json(&self, url: &str) -> Result<serde_json::Value> {
        let resp = self
            .http
            .get(url)
            .header("User-Agent", super::UA)
            .header("Referer", super::REFERER)
            .header("Cookie", &self.cookie)
            .send()
            .await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(crate::error::Error::new(format!("下载字幕失败: HTTP {}", status)));
        }
        let v: serde_json::Value = resp.json().await?;
        Ok(v)
    }
}
