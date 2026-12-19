//! A Rust client for the KLIPY GIF and sticker API.
//!
//! Requests go to `https://api.klipy.com/api/v1/{app_key}/gifs/...` or
//! `.../stickers/...` with `page`, `per_page`, `q`, `customer_id`, `locale`,
//! `content_filter` and `format_filter` query parameters, and every response
//! wraps `result` around a `data` payload. The API is documented at
//! <https://docs.klipy.com>.

use std::sync::Arc;

use reqwest::Client;
use serde::Deserialize;
use thiserror::Error;

pub const DEFAULT_BASE_URL: &str = "https://api.klipy.com";
pub const DEFAULT_LIMIT: u8 = 24;
pub const MAX_LIMIT: u8 = 50;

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

/// The content safety filter level.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ContentFilter {
    #[default]
    Off,
    Low,
    Medium,
    High,
}

impl ContentFilter {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

/// A media format a response can carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Gif,
    Webp,
    Jpg,
    Mp4,
    Webm,
}

impl Format {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gif => "gif",
            Self::Webp => "webp",
            Self::Jpg => "jpg",
            Self::Mp4 => "mp4",
            Self::Webm => "webm",
        }
    }
}

/// Optional query parameters shared by the endpoints.
#[derive(Debug, Default, Clone)]
pub struct Parameters {
    pub page: Option<u32>,
    pub per_page: Option<u8>,
    pub q: Option<String>,
    pub customer_id: Option<String>,
    pub locale: Option<String>,
    pub content_filter: Option<ContentFilter>,
    pub format_filter: Option<Vec<Format>>,
}

impl Parameters {
    pub fn to_query(&self) -> Vec<(&'static str, String)> {
        let mut out = Vec::new();
        if let Some(page) = self.page {
            out.push(("page", page.to_string()));
        }
        if let Some(per_page) = self.per_page {
            out.push(("per_page", per_page.to_string()));
        }
        if let Some(q) = &self.q {
            out.push(("q", q.clone()));
        }
        if let Some(customer_id) = &self.customer_id {
            out.push(("customer_id", customer_id.clone()));
        }
        if let Some(locale) = &self.locale {
            out.push(("locale", locale.clone()));
        }
        if let Some(content_filter) = self.content_filter {
            out.push(("content_filter", content_filter.as_str().to_string()));
        }
        if let Some(formats) = &self.format_filter {
            let joined = formats
                .iter()
                .map(|format| format.as_str())
                .collect::<Vec<_>>()
                .join(",");
            out.push(("format_filter", joined));
        }
        out
    }
}

/// The outer envelope every response uses.
#[derive(Debug, Clone, Deserialize)]
pub struct Response<T> {
    pub result: bool,
    pub data: T,
}

/// A page of results.
#[derive(Debug, Clone, Deserialize)]
pub struct Page<T> {
    pub data: Vec<T>,
    pub current_page: u32,
    pub per_page: u32,
    pub has_next: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Item {
    pub id: u64,
    pub slug: String,
    pub title: String,
    pub file: FileFormats,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(rename = "type", default)]
    pub media_type: String,
    #[serde(default)]
    pub blur_preview: String,
}

/// The four size tiers of a result.
#[derive(Debug, Clone, Deserialize)]
pub struct FileFormats {
    pub hd: MediaSet,
    pub md: MediaSet,
    pub sm: MediaSet,
    pub xs: MediaSet,
}

/// The media formats within one size tier; a `format_filter` can drop some.
#[derive(Debug, Clone, Deserialize)]
pub struct MediaSet {
    pub gif: Option<MediaFormat>,
    pub webp: Option<MediaFormat>,
    pub jpg: Option<MediaFormat>,
    pub mp4: Option<MediaFormat>,
    pub webm: Option<MediaFormat>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MediaFormat {
    pub url: String,
    pub width: u32,
    pub height: u32,
    pub size: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Categories {
    pub locale: String,
    pub categories: Vec<Category>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Category {
    pub category: String,
    pub query: String,
    pub preview_url: String,
}

/// A KLIPY API client holding the app key.
#[derive(Clone)]
pub struct Klipy {
    app_key: String,
    base_url: String,
    client: Client,
}

impl Klipy {
    pub fn new(app_key: impl Into<String>) -> Self {
        Self::with_base_url(app_key, DEFAULT_BASE_URL)
    }

    pub fn with_base_url(app_key: impl Into<String>, base_url: impl Into<String>) -> Self {
        Self {
            app_key: app_key.into(),
            base_url: base_url.into(),
            client: Client::new(),
        }
    }

    fn url(&self, path: &str) -> String {
        format!(
            "{}/api/v1/{}/{path}",
            self.base_url.trim_end_matches('/'),
            self.app_key
        )
    }

    async fn get<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        parameters: &Parameters,
    ) -> Result<Response<T>, Error> {
        let request = self
            .client
            .get(self.url(path))
            .query(&parameters.to_query());
        tracing::debug!("fetching {path}");
        let response = request.send().await?;
        let body = response.text().await?;
        Ok(serde_json::from_str(&body)?)
    }

    pub async fn gifs_search(&self, query: &str) -> Result<Response<Page<Item>>, Error> {
        self.gifs_search_with_parameters(Parameters {
            q: Some(query.to_string()),
            ..Parameters::default()
        })
        .await
    }

    pub async fn gifs_search_with_parameters(
        &self,
        parameters: Parameters,
    ) -> Result<Response<Page<Item>>, Error> {
        self.get("gifs/search", &parameters).await
    }

    pub async fn gifs_trending(&self) -> Result<Response<Page<Item>>, Error> {
        self.gifs_trending_with_parameters(Parameters::default())
            .await
    }

    pub async fn gifs_trending_with_parameters(
        &self,
        parameters: Parameters,
    ) -> Result<Response<Page<Item>>, Error> {
        self.get("gifs/trending", &parameters).await
    }

    pub async fn gifs_categories(
        &self,
        locale: Option<&str>,
    ) -> Result<Response<Categories>, Error> {
        let parameters = Parameters {
            locale: locale.map(str::to_string),
            ..Parameters::default()
        };
        self.get("gifs/categories", &parameters).await
    }

    pub async fn stickers_search(&self, query: &str) -> Result<Response<Page<Item>>, Error> {
        self.stickers_search_with_parameters(Parameters {
            q: Some(query.to_string()),
            ..Parameters::default()
        })
        .await
    }

    pub async fn stickers_search_with_parameters(
        &self,
        parameters: Parameters,
    ) -> Result<Response<Page<Item>>, Error> {
        self.get("stickers/search", &parameters).await
    }

    pub async fn stickers_trending(&self) -> Result<Response<Page<Item>>, Error> {
        self.stickers_trending_with_parameters(Parameters::default())
            .await
    }

    pub async fn stickers_trending_with_parameters(
        &self,
        parameters: Parameters,
    ) -> Result<Response<Page<Item>>, Error> {
        self.get("stickers/trending", &parameters).await
    }

    pub async fn stickers_categories(
        &self,
        locale: Option<&str>,
    ) -> Result<Response<Categories>, Error> {
        let parameters = Parameters {
            locale: locale.map(str::to_string),
            ..Parameters::default()
        };
        self.get("stickers/categories", &parameters).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parameters_build_queries() {
        let parameters = Parameters {
            page: Some(2),
            per_page: Some(8),
            q: Some("hello".to_string()),
            customer_id: Some("user".to_string()),
            locale: Some("us".to_string()),
            content_filter: Some(ContentFilter::Medium),
            format_filter: Some(vec![Format::Gif, Format::Mp4]),
        };
        assert_eq!(
            parameters.to_query(),
            [
                ("page", "2".to_string()),
                ("per_page", "8".to_string()),
                ("q", "hello".to_string()),
                ("customer_id", "user".to_string()),
                ("locale", "us".to_string()),
                ("content_filter", "medium".to_string()),
                ("format_filter", "gif,mp4".to_string()),
            ]
        );
        assert!(Parameters::default().to_query().is_empty());
    }

    #[test]
    fn endpoints_name_the_key_and_path() {
        let klipy = Klipy::new("KEY");
        assert_eq!(
            klipy.url("gifs/search"),
            "https://api.klipy.com/api/v1/KEY/gifs/search"
        );
        let klipy = Klipy::with_base_url("KEY", "https://example.com/");
        assert_eq!(
            klipy.url("stickers/trending"),
            "https://example.com/api/v1/KEY/stickers/trending"
        );
    }

    #[test]
    fn responses_deserialize() {
        let json = r#"{"result":true,"data":{"data":[{"id":1,"slug":"hello","title":"Hello","file":{"hd":{"gif":{"url":"https://static.klipy.com/a.gif","width":2,"height":3,"size":4}},"md":{},"sm":{},"xs":{}},"tags":["hi"],"type":"gif","blur_preview":"data"}],"current_page":1,"per_page":24,"has_next":false}}"#;
        let response: Response<Page<Item>> = serde_json::from_str(json).unwrap();
        assert!(response.result);
        assert_eq!(response.data.data.len(), 1);
        let item = &response.data.data[0];
        assert_eq!(item.id, 1);
        assert_eq!(item.media_type, "gif");
        assert_eq!(item.file.hd.gif.as_ref().unwrap().size, 4);
        assert!(item.file.xs.webp.is_none());
        assert!(!response.data.has_next);
    }

    #[test]
    fn categories_deserialize() {
        let json = r#"{"result":true,"data":{"locale":"en_US","categories":[{"category":"smile","query":"smile","preview_url":"https://static.klipy.com/a.gif"}]}}"#;
        let response: Response<Categories> = serde_json::from_str(json).unwrap();
        assert_eq!(response.data.locale, "en_US");
        assert_eq!(response.data.categories[0].query, "smile");
    }
}
