//! GIF and sticker search policy: off by default, and a search needs explicit
//! network consent. KLIPY, GIPHY and custom endpoints also need an API key.
//!
//! The keyless providers are gifs.so (GIFs, featured feed and search, no key),
//! GifSnap (`https://gifsnap.com/api/v1`, GIF search and animated stickers) and
//! StickersAPI (`https://stickerapi.sbs/api`, stickers). They work from any
//! network without registration, so the GIF and sticker tabs fill themselves.
//! Keyed providers stay available: KLIPY (`https://api.klipy.com`, app key in
//! the path) and GIPHY (`api_key` query). A custom endpoint (for example a
//! local mock in tests) uses `{endpoint}/search?q=..&per_page=..&key=..`.
//! Response parsing accepts the nested KLIPY shape, flat `results` / `data` /
//! `items` lists, `{ "data": { "data": [...] } }` and camelCase `gifUrl` /
//! `thumbnailUrl` items. Nothing in this module touches the network.

mod parse;
mod policy;
mod providers;
mod suggestions;
mod urls;

pub use parse::*;
pub use policy::*;
pub use providers::*;
pub use suggestions::*;
pub use urls::*;

#[cfg(test)]
mod tests;
