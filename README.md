# gifcities

A Rust client for [GifCities](https://gifcities.org), the Internet Archive's
search over archived GeoCities GIFs.

```rust
use gifcities::GifCities;

#[tokio::main]
async fn main() {
    let gifs = GifCities::new().search("dragon").await.unwrap();
    for gif in gifs {
        println!("{} ({}x{})", gif.url, gif.width, gif.height);
    }
}
```

GifCities has no JSON API, so the crate reads its HTML search page
(`/search?q=...`) and extracts each GIF's blob URL, dimensions and the archived
GeoCities page it came from. `Parameters` exposes the site's pagination,
ranking flavor, NSFW level and size filters.
