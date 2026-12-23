use serde_json::Value;

/// A picture as YouTube lists it, in one of the sizes it has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Image {
    pub url: String,
    pub width: u32,
    pub height: u32,
}

impl Image {
    /// Whether it is a square cover, give or take a few pixels, rather than a video's frame.
    pub fn is_square(&self) -> bool {
        self.width > 0 && self.width.abs_diff(self.height) <= self.width.max(self.height) / 20
    }
}

/// Reads YouTube's answers, which nest deeply and leave out what doesn't apply. A path that isn't
/// there reads as `null`, so only what must be there has to be checked.
pub(crate) trait Json {
    /// The value at `path`: keys and positions with a dot between them.
    fn at(&self, path: &str) -> &Value;
    /// The text at `path`, unless it is empty.
    fn string(&self, path: &str) -> Option<String>;
    /// The list at `path`.
    fn list(&self, path: &str) -> &[Value];
    /// The words at `path`, in any of the three ways YouTube writes them.
    fn words(&self, path: &str) -> Option<String>;
    /// The largest of the pictures listed at `path`.
    fn picture(&self, path: &str) -> Option<Image>;
    /// The smallest of them that is at least `height` high, or the largest.
    fn picture_from(&self, path: &str, height: u32) -> Option<Image>;
    /// Whether there is anything at `path`.
    fn has(&self, path: &str) -> bool;
}

static NOTHING: Value = Value::Null;

impl Json for Value {
    fn at(&self, path: &str) -> &Value {
        path.split('.')
            .filter(|step| !step.is_empty())
            .fold(self, |value, step| {
                match value {
                    Value::Array(list) => step.parse::<usize>().ok().and_then(|at| list.get(at)),
                    other => other.get(step),
                }
                .unwrap_or(&NOTHING)
            })
    }

    fn string(&self, path: &str) -> Option<String> {
        self.at(path)
            .as_str()
            .filter(|text| !text.trim().is_empty())
            .map(str::to_owned)
    }

    fn list(&self, path: &str) -> &[Value] {
        self.at(path).as_array().map_or(&[], Vec::as_slice)
    }

    fn words(&self, path: &str) -> Option<String> {
        let value = self.at(path);
        let text = if let Some(text) = value.as_str() {
            text.to_owned()
        } else if let Some(text) = value
            .get("simpleText")
            .or_else(|| value.get("content"))
            .and_then(Value::as_str)
        {
            text.to_owned()
        } else {
            value
                .list("runs")
                .iter()
                .filter_map(|run| run.at("text").as_str())
                .collect()
        };
        (!text.trim().is_empty()).then_some(text)
    }

    fn picture(&self, path: &str) -> Option<Image> {
        self.picture_from(path, u32::MAX)
    }

    fn picture_from(&self, path: &str, height: u32) -> Option<Image> {
        let images = self.list(path).iter().rev().filter_map(|image| {
            let url = image.string("url")?;
            // Some addresses come without the scheme.
            let url = if url.starts_with("//") {
                format!("https:{url}")
            } else {
                url
            };
            let side = |name| image.at(name).as_u64().unwrap_or(0) as u32;
            Some(Image {
                url,
                width: side("width"),
                height: side("height"),
            })
        });
        // The last of those as large, which is the largest where the sizes aren't told.
        images.min_by_key(|image| (image.height < height, image.height.abs_diff(height)))
    }

    fn has(&self, path: &str) -> bool {
        !self.at(path).is_null()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn paths_reach_into_lists_and_missing_ones_are_nothing() {
        let value = json!({"a": [{"b": "first"}, {"b": "second"}]});
        assert_eq!(value.string("a.1.b").as_deref(), Some("second"));
        assert!(value.at("a.2.b").is_null());
        assert!(!value.has("c.d"));
        assert!(value.list("a.0").is_empty());
    }

    #[test]
    fn words_are_read_however_they_are_written() {
        let value = json!({
            "simple": {"simpleText": "one"},
            "runs": {"runs": [{"text": "two "}, {"text": "parts"}]},
            "content": {"content": "three"},
            "blank": {"simpleText": " "},
        });
        assert_eq!(value.words("simple").as_deref(), Some("one"));
        assert_eq!(value.words("runs").as_deref(), Some("two parts"));
        assert_eq!(value.words("content").as_deref(), Some("three"));
        assert_eq!(value.words("blank"), None);
    }

    #[test]
    fn the_largest_picture_is_taken_with_its_scheme() {
        let value = json!([{"url": "//a/s", "width": 4, "height": 3}, {"url": "https://a/l", "width": 8, "height": 6}, {"width": 9}]);
        assert_eq!(
            value.picture(""),
            Some(Image {
                url: "https://a/l".into(),
                width: 8,
                height: 6
            })
        );
        assert_eq!(value.picture_from("", 3).unwrap().height, 3);
        assert_eq!(value.picture_from("", 4).unwrap().height, 6);
        assert_eq!(value.picture_from("", 9).unwrap().height, 6);
        assert_eq!(
            json!([{"url": "//a/s"}]).picture("").unwrap().url,
            "https://a/s"
        );
    }
}
