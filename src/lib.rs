//! A Rust client for [GifCities](https://gifcities.org), the Internet
//! Archive's search over archived GeoCities GIFs.
//!
//! The search endpoint is `https://gifcities.archive.org/api/v1/gifsearch?q=`,
//! which returns a JSON array of matches: the Wayback capture path of the GIF,
//! the archived page it appeared on, the text around it, its checksum,
//! dimensions and weight. No key is needed.

use std::sync::Arc;

use reqwest::Client;
use serde::Deserialize;
use thiserror::Error;

pub const API_URL: &str = "https://gifcities.archive.org/api/v1/gifsearch";
pub const WAYBACK_URL: &str = "https://web.archive.org/web";
pub const BLOB_URL: &str = "https://blob.gifcities.org/gifcities";

#[derive(Error, Debug, Clone)]
pub enum Error {
    #[error(transparent)]
    Request(Arc<reqwest::Error>),
    #[error(transparent)]
    Serialization(Arc<serde_json::Error>),
}

impl From<reqwest::Error> for Error {
    fn from(value: reqwest::Error) -> Self {
        Error::Request(Arc::new(value))
    }
}

impl From<serde_json::Error> for Error {
    fn from(value: serde_json::Error) -> Self {
        Error::Serialization(Arc::new(value))
    }
}

/// One GIF in the results.
#[derive(Debug, Clone, Deserialize)]
pub struct Gif {
    /// The Wayback capture path: timestamp then the original GeoCities URL.
    pub gif: String,
    /// The archived page the GIF was found on.
    pub page: String,
    /// The text around the GIF on that page.
    pub url_text: String,
    /// The GIF's checksum in the Internet Archive's blob storage.
    pub checksum: String,
    pub width: u32,
    pub height: u32,
    pub weight: u32,
}

impl Gif {
    /// The GIF on the Wayback Machine.
    pub fn wayback_url(&self) -> String {
        format!("{WAYBACK_URL}/{}", self.gif)
    }

    /// The GIF in the Internet Archive's blob storage.
    pub fn blob_url(&self) -> String {
        format!("{BLOB_URL}/{}.gif", self.checksum)
    }
}

/// A GifCities client.
#[derive(Clone)]
pub struct GifCities {
    api_url: String,
    client: Client,
}

impl Default for GifCities {
    fn default() -> Self {
        Self::new()
    }
}

impl GifCities {
    pub fn new() -> Self {
        Self::with_api_url(API_URL)
    }

    pub fn with_api_url(api_url: impl Into<String>) -> Self {
        Self {
            api_url: api_url.into(),
            client: Client::new(),
        }
    }

    pub fn search_url(&self, query: &str) -> String {
        format!("{}?q={query}", self.api_url)
    }

    pub async fn search(&self, query: &str) -> Result<Vec<Gif>, Error> {
        let url = self.search_url(query);
        tracing::debug!("fetching {url}");
        let body = self.client.get(url).send().await?.text().await?;
        Ok(serde_json::from_str(&body)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RESULTS: &str = r#"[
        {"url_text": "ra heel ru hail dragon b", "weight": 278, "gif": "20090829032420/http://geocities.com/raheel_ruhail/dragonb.gif", "checksum": "74AKVWSVEFSCOT6XLPYZ4UCZHLGCUUXO", "height": 100, "width": 100, "page": "https://web.archive.org/web/20090829064632/http://geocities.com/raheel_ruhail/deepluv.html"},
        {"url_text": "dragon tongue", "weight": 218, "gif": "20091027050155/http://geocities.com/DragonTongueNZ/animgif/chrome_flare_blk1.gif", "checksum": "CULTCBVQQWGHPFVWPMP23KKWZKEFIIJ7", "height": 16, "width": 425, "page": "https://web.archive.org/web/20090830091600/http://geocities.com/DragonTongueNZ/"}
    ]"#;

    #[test]
    fn parses_results() {
        let gifs: Vec<Gif> = serde_json::from_str(RESULTS).unwrap();
        assert_eq!(gifs.len(), 2);
        assert_eq!((gifs[0].width, gifs[0].height), (100, 100));
        assert_eq!(gifs[0].weight, 278);
        assert_eq!(
            gifs[0].wayback_url(),
            "https://web.archive.org/web/20090829032420/http://geocities.com/raheel_ruhail/dragonb.gif"
        );
        assert_eq!(
            gifs[0].blob_url(),
            "https://blob.gifcities.org/gifcities/74AKVWSVEFSCOT6XLPYZ4UCZHLGCUUXO.gif"
        );
        assert!(gifs[0].page.starts_with("https://web.archive.org/web/"));
    }

    #[test]
    fn empty_results_deserialize() {
        let gifs: Vec<Gif> = serde_json::from_str("[]").unwrap();
        assert!(gifs.is_empty());
    }

    #[test]
    fn query_builds_the_search_url() {
        let client = GifCities::new();
        assert_eq!(
            client.search_url("snowglobe"),
            "https://gifcities.archive.org/api/v1/gifsearch?q=snowglobe"
        );
        let client = GifCities::with_api_url("https://example.com/search");
        assert_eq!(client.search_url("cat"), "https://example.com/search?q=cat");
    }
}
