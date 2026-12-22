use serde_json::Value;

use super::YouTube;
use crate::json::Json;
use crate::{Error, Result};

impl YouTube {
    /// What YouTube suggests searching for once `words` are typed, for `language`, such as "tr".
    pub fn suggestions(&self, words: &str, language: &str) -> Result<Vec<String>> {
        let url = format!(
            "https://suggestqueries-clients6.youtube.com/complete/search?client=youtube&ds=yt&xhr=t&hl={language}&gl={}&ie=utf-8&oe=utf-8&q={}",
            self.0.region(),
            encoded(words),
        );
        let headers = [
            ("Origin", "https://www.youtube.com"),
            ("Referer", "https://www.youtube.com"),
        ];
        suggestions(&serde_json::from_str(&self.0.http.text(&url, &headers)?)?)
    }
}

/// The answer is a list: the words, then a list of suggestions, each a list that starts with it.
fn suggestions(answer: &Value) -> Result<Vec<String>> {
    let list = answer
        .at("1")
        .as_array()
        .ok_or_else(|| Error::unreadable("no suggestions"))?;
    Ok(list
        .iter()
        .filter_map(|suggestion| suggestion.string("0"))
        .collect())
}

/// `text` as it goes into an address.
pub(crate) fn encoded(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn suggestions_are_the_first_of_each_list() {
        let answer =
            json!(["daft p", [["daft punk", 0, [512]], ["daft punk one more time", 0]], {"k": 1}]);
        assert_eq!(
            suggestions(&answer).unwrap(),
            ["daft punk", "daft punk one more time"]
        );
        assert!(suggestions(&json!({})).is_err());
    }

    #[test]
    fn words_go_into_addresses_whole() {
        assert_eq!(encoded("şarkı & söz"), "%C5%9Fark%C4%B1%20%26%20s%C3%B6z");
    }

    #[test]
    #[ignore = "asks YouTube"]
    fn youtube_still_answers_suggestions_this_way() {
        let youtube = YouTube::new(crate::Http::default(), "TR");
        let found = youtube.suggestions("türkçe şark", "tr").unwrap();
        assert!(
            found.iter().any(|words| words.contains("şarkı")),
            "{found:?}"
        );
    }
}
