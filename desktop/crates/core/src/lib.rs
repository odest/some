//! Everything Some does that isn't its interface: getting videos and music from YouTube and
//! YouTube Music, without an account.
//!
//! Calls that reach the network block until the answer is there, so they belong on a thread made
//! for waiting.

mod cache;
mod error;
pub mod hls;
mod http;
mod innertube;
mod json;
mod numbers;
pub mod youtube;

pub use cache::FileCache;
pub use error::{Error, Result};
pub use http::Http;
