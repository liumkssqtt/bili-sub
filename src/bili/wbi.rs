use crate::error::{Error, Result};
use super::Client;

const MIXIN_KEY_ENC_TAB: [usize; 64] = [
    46, 47, 18, 2, 53, 8, 23, 32, 15, 50, 10, 31, 58, 3, 45, 35, 27, 43, 5, 49, 33, 9, 42, 19, 29,
    28, 14, 39, 12, 38, 41, 13, 37, 48, 7, 16, 24, 55, 40, 61, 26, 17, 0, 1, 60, 51, 30, 4, 22, 25,
    54, 21, 56, 59, 6, 63, 57, 62, 11, 36, 20, 34, 44, 52,
];

pub fn mixin_key(img: &str, sub: &str) -> String {
    let orig = format!("{}{}", img, sub);
    MIXIN_KEY_ENC_TAB
        .iter()
        .map(|&i| orig.chars().nth(i).unwrap_or('?'))
        .collect::<String>()[..32]
        .to_string()
}

pub fn sign_params(
    params: &[(String, String)],
    img_key: &str,
    sub_key: &str,
    wts: i64,
) -> Vec<(String, String)> {
    let mixin = mixin_key(img_key, sub_key);
    let mut sorted: Vec<(String, String)> = params.to_vec();
    sorted.push(("wts".to_string(), wts.to_string()));
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let filtered: Vec<(String, String)> = sorted
        .into_iter()
        .map(|(k, v)| {
            let v: String = v.chars().filter(|c| !"!'()*".contains(*c)).collect();
            (k, v)
        })
        .collect();
    let query = filtered
        .iter()
        .map(|(k, v)| format!("{}={}", k, v))
        .collect::<Vec<_>>()
        .join("&");
    let digest = md5::Md5::new();
    use md5::Digest;
    use md5::digest::Update;
    let out = digest.chain(query.as_bytes()).chain(mixin.as_bytes()).finalize();
    let w_rid = out.iter().map(|b| format!("{:02x}", b)).collect::<String>();
    let mut out = filtered;
    out.push(("w_rid".to_string(), w_rid));
    out
}

pub async fn fetch_keys(client: &Client) -> Result<(String, String)> {
    let v = client
        .get_json("https://api.bilibili.com/x/web-interface/nav", &[])
        .await?;
    parse_keys(&v).ok_or_else(|| Error::new("nav 返回缺少 wbi_img 密钥"))
}

/// 从 nav 响应解析 img/sub key。纯函数，便于测试。
pub fn parse_keys(v: &serde_json::Value) -> Option<(String, String)> {
    let extract = |url: &str| -> Option<String> {
        url.rsplit('/').next()?.split('.').next().map(|s| s.to_string())
    };
    let img = v["data"]["wbi_img"]["img_url"].as_str().and_then(extract)?;
    let sub = v["data"]["wbi_img"]["sub_url"].as_str().and_then(extract)?;
    Some((img, sub))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixin_key_is_32_chars() {
        let k = mixin_key("7cd084941338484aae1ad9425b84077c", "4932caff0ff746eab6f01bf08b70ac45");
        assert_eq!(k.len(), 32);
        // 独立用 Python 参考实现验证过的前 32 位
        assert_eq!(k, "ea1db124af3c7062474693fa704f4ff8");
    }

    #[test]
    fn sign_params_deterministic_and_wellformed() {
        let params = vec![
            ("foo".to_string(), "114".to_string()),
            ("bar".to_string(), "514".to_string()),
            ("baz".to_string(), "1919810".to_string()),
        ];
        let signed = sign_params(
            &params,
            "7cd084941338484aae1ad9425b84077c",
            "4932caff0ff746eab6f01bf08b70ac45",
            1702204169,
        );
        // 与 Python 参考实现对同一输入的结果一致
        assert_eq!(
            signed,
            vec![
                ("bar".to_string(), "514".to_string()),
                ("baz".to_string(), "1919810".to_string()),
                ("foo".to_string(), "114".to_string()),
                ("wts".to_string(), "1702204169".to_string()),
                ("w_rid".to_string(), "6149fdadf571698ca7e6a567265cd0ee".to_string()),
            ]
        );
    }

    #[test]
    fn sign_params_filters_special_chars_and_sorts() {
        let params = vec![("a".to_string(), "x!'()*y".to_string())];
        let signed = sign_params(&params, "0".repeat(32).as_str(), "1".repeat(32).as_str(), 100);
        let a = signed.iter().find(|(k, _)| k == "a").unwrap();
        assert_eq!(a.1, "xy");
        let keys: Vec<&str> = signed.iter().map(|(k, _)| k.as_str()).collect();
        // w_rid 附加在末尾（协议要求），其余参数按 key 排序
        assert_eq!(&keys[..keys.len() - 1], {
            let mut s = keys[..keys.len() - 1].to_vec();
            s.sort();
            s
        });
        assert_eq!(keys[keys.len() - 1], "w_rid");
    }
}
