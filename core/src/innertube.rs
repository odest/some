//! InnerTube, the interface YouTube's own apps talk to. What each client sends follows NewPipe
//! Extractor (GPL-3.0-or-later): https://github.com/TeamNewPipe/NewPipeExtractor

use std::sync::{Arc, Mutex, RwLock};

use serde_json::{Map, Value, json};

use crate::json::Json;
use crate::{Error, Http, Result};

/// The visionOS app, whose answers hold an HLS address that needs no JavaScript and no PO token.
/// What it streams must be fetched as the same app.
pub(crate) const VISIONOS_AGENT: &str =
    "com.google.visionos.youtube/1.04(RealityDevice17,1; U; CPU visionOS 26_6_0 like Mac OS X; US)";
const BROWSER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0";

/// One of YouTube's own apps, to ask as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Client {
    /// youtube.com
    Web,
    /// music.youtube.com
    Music,
    /// The YouTube app for visionOS
    VisionOs,
}

impl Client {
    fn describe(self) -> Value {
        match self {
            Self::Web => json!({
                "clientName": "WEB",
                "clientVersion": "2.20260805.01.00",
                "platform": "DESKTOP",
            }),
            Self::Music => json!({
                "clientName": "WEB_REMIX",
                "clientVersion": "1.20260804.16.00",
                "platform": "DESKTOP",
            }),
            Self::VisionOs => json!({
                "clientName": "VISIONOS",
                "clientVersion": "1.04",
                "clientScreen": "WATCH",
                "platform": "MOBILE",
                "deviceMake": "Apple",
                "deviceModel": "RealityDevice17,1",
                "osName": "visionOS",
                "osVersion": "26.6.0.23O770",
            }),
        }
    }

    fn address(self, endpoint: &str) -> String {
        match self {
            Self::Web => {
                format!("https://www.youtube.com/youtubei/v1/{endpoint}?prettyPrint=false")
            }
            Self::Music => {
                format!("https://music.youtube.com/youtubei/v1/{endpoint}?prettyPrint=false")
            }
            // The visitor comes from youtube.com, the rest from the host the app uses.
            Self::VisionOs if endpoint == "visitor_id" => {
                "https://www.youtube.com/youtubei/v1/visitor_id?prettyPrint=false".into()
            }
            Self::VisionOs => {
                format!("https://youtubei.googleapis.com/youtubei/v1/{endpoint}?prettyPrint=false")
            }
        }
    }

    fn headers(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Web => &[
                ("User-Agent", BROWSER_AGENT),
                ("Origin", "https://www.youtube.com"),
                ("Referer", "https://www.youtube.com"),
                ("X-YouTube-Client-Name", "1"),
                ("X-YouTube-Client-Version", "2.20260805.01.00"),
            ],
            Self::Music => &[
                ("User-Agent", BROWSER_AGENT),
                ("Origin", "https://music.youtube.com"),
                ("Referer", "https://music.youtube.com/"),
                ("X-YouTube-Client-Name", "67"),
                ("X-YouTube-Client-Version", "1.20260804.16.00"),
            ],
            Self::VisionOs => &[
                ("User-Agent", VISIONOS_AGENT),
                ("X-Goog-Api-Format-Version", "2"),
            ],
        }
    }
}

/// Asks InnerTube. Copies share their connections, visitor, and region.
#[derive(Clone)]
pub(crate) struct InnerTube {
    pub http: Http,
    shared: Arc<Shared>,
}

struct Shared {
    /// Two letters, such as "TR": what is popular and what may be played differ by it.
    region: RwLock<String>,
    /// Who the player thinks is asking. It is asked for once, since every video would wait for it.
    visitor: Mutex<Option<String>>,
}

impl InnerTube {
    pub fn new(http: Http, region: &str) -> Self {
        let shared = Shared {
            region: RwLock::new(region.to_owned()),
            visitor: Mutex::new(None),
        };
        Self {
            http,
            shared: Arc::new(shared),
        }
    }

    pub fn region(&self) -> String {
        self.shared.region.read().unwrap().clone()
    }

    /// The answer of `endpoint` to `fields`, asked as `client` in `language`. Fields that are null
    /// aren't sent.
    pub fn ask(
        &self,
        client: Client,
        language: &str,
        endpoint: &str,
        fields: Value,
    ) -> Result<Value> {
        self.ask_as(client, language, endpoint, fields, None)
    }

    /// As [`Self::ask`], from a visitor YouTube has given a name to, which its player asks for.
    pub fn ask_as_visitor(&self, client: Client, endpoint: &str, fields: Value) -> Result<Value> {
        // Holding the lock lets a second video wait for the first one's visitor.
        let visitor = {
            let mut known = self.shared.visitor.lock().unwrap();
            match &*known {
                Some(visitor) => visitor.clone(),
                None => {
                    let answer = self.ask(client, "en", "visitor_id", json!({}))?;
                    let visitor = answer
                        .string("responseContext.visitorData")
                        .ok_or_else(|| Error::unreadable("no visitor"))?;
                    known.insert(visitor).clone()
                }
            }
        };
        self.ask_as(client, "en", endpoint, fields, Some(&visitor))
    }

    /// Forgets the visitor, so the next video asks as a new one.
    pub fn forget_visitor(&self) {
        *self.shared.visitor.lock().unwrap() = None;
    }

    fn ask_as(
        &self,
        client: Client,
        language: &str,
        endpoint: &str,
        fields: Value,
        visitor: Option<&str>,
    ) -> Result<Value> {
        let mut about = client.describe();
        about["hl"] = language.into();
        about["gl"] = self.region().into();
        about["utcOffsetMinutes"] = 0.into();
        if let Some(visitor) = visitor {
            about["visitorData"] = visitor.into();
        }
        let mut body = Map::new();
        body.insert(
            "context".into(),
            json!({
                "client": about,
                "request": {"internalExperimentFlags": [], "useSsl": true},
                "user": {"lockedSafetyMode": false},
            }),
        );
        if let Value::Object(fields) = fields {
            body.extend(fields.into_iter().filter(|(_, value)| !value.is_null()));
        }
        self.http.post(
            &client.address(endpoint),
            client.headers(),
            &Value::Object(body),
        )
    }
}
