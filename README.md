# klipy-rs

A Rust client for the [KLIPY](https://docs.klipy.com) GIF and sticker API,
modelled on the `tenor` crate.

```rust
use klipy_rs::Klipy;

#[tokio::main]
async fn main() {
    let klipy = Klipy::new(std::env::var("KLIPY_APP_KEY").unwrap());
    let response = klipy.gifs_search("rust").await.unwrap();
    for item in response.data.data {
        println!("{}: {}", item.title, item.file.hd.gif.unwrap().url);
    }
}
```

Endpoints: `gifs/` and `stickers/` `search`, `trending` and `categories`,
with the shared `Parameters` for pagination, locale, content filtering and
format filtering.
