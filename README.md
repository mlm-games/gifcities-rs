# gifcities

A Rust client for [GifCities](https://gifcities.org), the Internet Archive's
search over archived GeoCities GIFs.

```rust
use gifcities::GifCities;

#[tokio::main]
async fn main() {
    let gifs = GifCities::new().search("dragon").await.unwrap();
    for gif in gifs {
        println!("{} ({}x{})", gif.blob_url(), gif.width, gif.height);
    }
}
```

The client calls `https://gifcities.archive.org/api/v1/gifsearch?q=`, which
needs no key and returns a JSON array of matches. Each `Gif` carries the
Wayback capture path (`wayback_url()`), the archived page it appeared on, the
surrounding text, the blob checksum (`blob_url()`), dimensions and weight.
