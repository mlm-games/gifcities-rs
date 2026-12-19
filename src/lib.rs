//! A Rust client for [GifCities](https://gifcities.org), the Internet
//! Archive's search over archived GeoCities GIFs.
//!
//! The site has no JSON API: search results are server-rendered HTML at
//! `/search?q=...&offset=...&page_size=...&flavor=...&nsfw=...`, where each
//! result is an `<img width height src="https://blob.gifcities.org/...gif">`
//! linking to the archived GeoCities page. This crate fetches that page and
//! extracts the results.

use std::sync::Arc;

use reqwest::Client;
use thiserror::Error;

pub const BASE_URL: &str = "https://gifcities.org";
pub const DEFAULT_PAGE_SIZE: u32 = 20;

#[derive(Error, Debug, Clone)]
pub enum Error {
    #[error(transparent)]
    Request(Arc<reqwest::Error>),
}

impl From<reqwest::Error> for Error {
    fn from(value: reqwest::Error) -> Self {
        Error::Request(Arc::new(value))
    }
}

/// The search ranking the site offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flavor {
    Lexical,
    Semantic,
}

impl Flavor {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lexical => "lexical",
            Self::Semantic => "semantic",
        }
    }
}

/// One GIF in the results.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gif {
    /// The GIF on the Internet Archive's blob storage.
    pub url: String,
    pub width: u32,
    pub height: u32,
    /// The archived GeoCities page the GIF came from.
    pub source_page: Option<String>,
}

/// Search parameters, as the site's pagination uses them.
#[derive(Debug, Clone)]
pub struct Parameters {
    pub query: String,
    pub offset: Option<u32>,
    pub page_size: Option<u32>,
    pub flavor: Option<Flavor>,
    pub nsfw: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

impl Parameters {
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            offset: None,
            page_size: None,
            flavor: None,
            nsfw: None,
            width: None,
            height: None,
        }
    }

    pub fn to_query(&self) -> Vec<(&'static str, String)> {
        let mut out = vec![("q", self.query.clone())];
        if let Some(offset) = self.offset {
            out.push(("offset", offset.to_string()));
        }
        if let Some(page_size) = self.page_size {
            out.push(("page_size", page_size.to_string()));
        }
        if let Some(flavor) = self.flavor {
            out.push(("flavor", flavor.as_str().to_string()));
        }
        if let Some(nsfw) = &self.nsfw {
            out.push(("nsfw", nsfw.clone()));
        }
        if let Some(width) = self.width {
            out.push(("width", width.to_string()));
        }
        if let Some(height) = self.height {
            out.push(("height", height.to_string()));
        }
        out
    }
}

/// A GifCities client.
#[derive(Clone)]
pub struct GifCities {
    base_url: String,
    client: Client,
}

impl Default for GifCities {
    fn default() -> Self {
        Self::new()
    }
}

impl GifCities {
    pub fn new() -> Self {
        Self::with_base_url(BASE_URL)
    }

    pub fn with_base_url(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            client: Client::new(),
        }
    }

    pub fn search_url(&self, parameters: &Parameters) -> String {
        let mut url = format!("{}/search", self.base_url.trim_end_matches('/'));
        for (index, (name, value)) in parameters.to_query().iter().enumerate() {
            url.push(if index == 0 { '?' } else { '&' });
            url.push_str(name);
            url.push('=');
            url.push_str(value);
        }
        url
    }

    pub async fn search(&self, query: &str) -> Result<Vec<Gif>, Error> {
        self.search_with_parameters(&Parameters::new(query)).await
    }

    pub async fn search_with_parameters(&self, parameters: &Parameters) -> Result<Vec<Gif>, Error> {
        let url = self.search_url(parameters);
        tracing::debug!("fetching {url}");
        let body = self.client.get(url).send().await?.text().await?;
        Ok(parse_gifs(&body))
    }
}

fn attribute(tag: &str, name: &str) -> Option<u32> {
    let pattern = format!("{name}=\"");
    let at = tag.find(&pattern)? + pattern.len();
    let end = tag[at..].find('"')? + at;
    tag[at..end].parse().ok()
}

fn quoted(html: &str, from: usize) -> &str {
    let end = html[from..]
        .find('"')
        .map(|end| from + end)
        .unwrap_or(html.len());
    &html[from..end]
}

/// Extracts the GIFs from a search page.
pub fn parse_gifs(html: &str) -> Vec<Gif> {
    const SRC: &str = "src=\"https://blob.gifcities.org/";
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(found) = html[at..].find(SRC) {
        let src_at = at + found + "src=\"".len();
        let url = quoted(html, src_at).to_string();
        let tag_start = html[..src_at].rfind("<img").unwrap_or(src_at);
        let tag = &html[tag_start..src_at + url.len()];
        let source_page = html[..tag_start]
            .rfind("<a href=\"")
            .map(|start| quoted(html, start + "<a href=\"".len()).to_string());
        out.push(Gif {
            url,
            width: attribute(tag, "width").unwrap_or(0),
            height: attribute(tag, "height").unwrap_or(0),
            source_page,
        });
        at = src_at;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r#"
    <div class="gif">
      <!-- <a href="/detail/335B6FX6CFWUBMVW5SGHLCWMAAF6UF4D"> -->
      <a href="https://web.archive.org/web/20090803134443/http://geocities.com/HotSprings/Spa/5856/eddie.html" target="_blank">
        <img width="45" height="52" src="https://blob.gifcities.org/gifcities/335B6FX6CFWUBMVW5SGHLCWMAAF6UF4D.gif">
      </a>
    </div>
    <div class="gif">
      <a href="https://web.archive.org/web/20090902002113/http://geocities.com/tcaud/index.html" target="_blank">
        <img width="88" height="31" src="https://blob.gifcities.org/gifcities/3BUU2WYUR7GCQYCJRJXMXWWJQWMLMU5Y.gif">
      </a>
    </div>
    "#;

    #[test]
    fn parses_search_results() {
        let gifs = parse_gifs(PAGE);
        assert_eq!(gifs.len(), 2);
        assert_eq!(
            gifs[0].url,
            "https://blob.gifcities.org/gifcities/335B6FX6CFWUBMVW5SGHLCWMAAF6UF4D.gif"
        );
        assert_eq!((gifs[0].width, gifs[0].height), (45, 52));
        assert_eq!(
            gifs[0].source_page.as_deref(),
            Some(
                "https://web.archive.org/web/20090803134443/http://geocities.com/HotSprings/Spa/5856/eddie.html"
            )
        );
        assert_eq!((gifs[1].width, gifs[1].height), (88, 31));
    }

    #[test]
    fn pages_without_results_are_empty() {
        assert!(parse_gifs("<html><body>no results</body></html>").is_empty());
    }

    #[test]
    fn parameters_build_the_search_url() {
        let client = GifCities::new();
        let parameters = Parameters {
            query: "dragon".to_string(),
            offset: Some(20),
            page_size: Some(10),
            flavor: Some(Flavor::Semantic),
            nsfw: Some("moderate".to_string()),
            width: Some(100),
            height: None,
        };
        assert_eq!(
            client.search_url(&parameters),
            "https://gifcities.org/search?q=dragon&offset=20&page_size=10&flavor=semantic&nsfw=moderate&width=100"
        );
        assert_eq!(
            client.search_url(&Parameters::new("cat")),
            "https://gifcities.org/search?q=cat"
        );
    }
}
