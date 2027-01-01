
pub mod view;
pub mod wbi;
pub mod subtitle;
pub mod client;



pub const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36";
pub const REFERER: &str = "https://www.bilibili.com/";

pub struct Client {
    http: reqwest::Client,
    cookie: String,
}
