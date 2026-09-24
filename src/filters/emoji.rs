// src/filters/emoji.rs

use std::collections::HashSet;

use tera::{Filter, Value, to_value};

pub fn scan_emoji_names() -> Vec<String> {
    let mut names: Vec<String> = scan_emoji_dir().into_iter().collect();
    names.sort();
    names
}

pub fn build_emoji_filter() -> impl Filter {
    let known = scan_emoji_dir();
    move |value: &Value, _args: &std::collections::HashMap<String, Value>| {
        let text = match value.as_str() {
            Some(s) => s,
            None => return Ok(value.clone()),
        };
        Ok(to_value(substitute(text, &known)).unwrap())
    }
}

fn scan_emoji_dir() -> HashSet<String> {
    let mut known = HashSet::new();
    let dir = std::path::Path::new("static/emojis");
    if !dir.is_dir() {
        return known;
    }
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    known.insert(stem.to_owned());
                }
            }
        }
    }
    known
}

fn substitute(text: &str, known: &HashSet<String>) -> String {
    let mut result = String::with_capacity(text.len());
    let mut remaining = text;

    while let Some(start) = remaining.find(':') {
        result.push_str(&remaining[..start]);
        remaining = &remaining[start + 1..];

        match remaining.find(':') {
            None => {
                result.push(':');
                break;
            }
            Some(end) => {
                let name = &remaining[..end];
                if !name.is_empty() && !name.contains(' ') && known.contains(name) {
                    result.push_str(&format!(
                        r#"<img src="/static/emojis/{name}.gif" alt=":{name}:" class="emoji">"#
                    ));
                } else {
                    result.push(':');
                    result.push_str(&remaining[..end]);
                    remaining = &remaining[end..];
                    continue;
                }
                remaining = &remaining[end + 1..];
            }
        }
    }

    result.push_str(remaining);
    result
}
