//! Everything Some does that isn't its interface: getting videos and music from YouTube and
//! YouTube Music, without an account, and moving files between the devices on a network.
//!
//! Calls that reach the network block until the answer is there, so they belong on a thread made
//! for waiting.

mod cache;
mod download;
mod error;
mod files;
pub mod hls;
mod http;
mod innertube;
mod json;
pub mod library;
pub mod media;
mod mp4;
pub mod music;
pub mod nearby;
mod numbers;
mod page;
pub mod recognition;
pub mod releases;
mod segments;
pub mod sponsorblock;
mod store;
mod subscriptions;
pub mod sync;
mod tags;
pub mod youtube;

pub use cache::FileCache;
pub use download::{Saving, place, place_file};
pub use error::{Error, Result};
pub use files::File;
pub use http::Http;
pub use page::Page;
pub use store::Store;
pub use subscriptions::{Subscription, read_subscriptions, write_subscriptions};
pub use tags::{Tags, read_cover, read_tags, write_tags};
