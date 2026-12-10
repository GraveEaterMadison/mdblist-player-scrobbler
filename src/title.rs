use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MediaItem {
    pub title: String,
    pub year: Option<u16>,
    pub media_type: String,
    pub player: String,
    pub track_id: Option<String>,
}

pub fn clean_title(input: &str) -> (String, Option<u16>) {
    let stem = Path::new(input).file_stem().and_then(|s| s.to_str()).unwrap_or(input);
    let normalized = stem.replace('.', " ").replace('_', " ").replace('-', " ");
    let tokens: Vec<&str> = normalized.split_whitespace().collect();
    let mut year = None;
    let mut title_tokens = Vec::new();
    for token in tokens {
        let candidate = token.trim_matches(|c: char| !c.is_ascii_digit());
        if year.is_none() && candidate.len() == 4 {
            if let Ok(value) = candidate.parse::<u16>() {
                if (1900..=2099).contains(&value) {
                    year = Some(value);
                    continue;
                }
            }
        }
        let upper = token.to_ascii_uppercase();
        if ["480P", "720P", "1080P", "2160P", "WEB-DL", "WEBDL", "BLURAY", "X264", "X265", "HEVC", "AAC"].contains(&upper.as_str()) {
            break;
        }
        title_tokens.push(token);
    }
    (title_tokens.join(" ").trim().to_string(), year)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_release_name() {
        assert_eq!(clean_title("Arrival.2016.1080p.BluRay.x264.mkv"), ("Arrival".into(), Some(2016)));
    }

    #[test]
    fn keeps_parenthesized_year_out_of_title() {
        assert_eq!(clean_title("The Grand Budapest Hotel (2014).mp4"), ("The Grand Budapest Hotel".into(), Some(2014)));
    }
}
