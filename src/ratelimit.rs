use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use once_cell::sync::Lazy;

static HITS: Lazy<Mutex<HashMap<String, Vec<Instant>>>> = Lazy::new(|| Mutex::new(HashMap::new()));

pub fn allow(key: &str, max: usize, window: Duration) -> bool {
    let now = Instant::now();
    let mut map = match HITS.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };

    if map.len() > 10_000 {
        map.retain(|_, v| {
            v.last()
                .map(|t| now.duration_since(*t) < window)
                .unwrap_or(false)
        });
    }

    let entry = map.entry(key.to_string()).or_default();
    entry.retain(|t| now.duration_since(*t) < window);

    if entry.len() >= max {
        return false;
    }

    entry.push(now);
    true
}
