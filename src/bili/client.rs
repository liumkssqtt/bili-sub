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
        // 风控/拦截可能返回 HTML 挑战页而非 JSON，先看状态码再解析
        let status = resp.status();
        let v: serde_json::Value = match resp.json().await {
            Ok(v) => v,
            Err(_) => {
                return Err(match status.as_u16() {
                    412 | 403 => crate::error::Error::with_hint(
                        format!("触发B站风控（HTTP {}，返回非 JSON）", status.as_u16()),
                        "请稍后再试，或更换网络环境",
                    ),
                    other => crate::error::Error::new(format!(
                        "B站接口返回非 JSON 响应（HTTP {}）",
                        other
                    )),
                })
            }
        };
        let code = v.get("code").and_then(|c| c.as_i64());
        match code {
            Some(0) => Ok(v),
            None => Err(crate::error::Error::new(
                "B站接口返回中没有 code 字段（响应结构可能已变）",
            )),
            Some(-101) => Err(crate::error::Error::with_hint("未登录或 cookie 失效", "请更新 SESSDATA（获取方法见 README）")),
            Some(-404) => Err(crate::error::Error::new("视频不存在（code -404）")),
            Some(-412) => Err(crate::error::Error::with_hint("触发B站风控（code -412）", "请稍后再试，或更换网络环境")),
            Some(other) => {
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
