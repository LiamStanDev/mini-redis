use std::collections::HashMap;
use std::time::{Duration, Instant};

pub struct Storage {
    container: HashMap<String, Entry>,
}

impl Storage {
    pub fn new() -> Storage {
        Storage {
            container: HashMap::new(),
        }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.container
            .get(key)
            .and_then(|Entry { val, expire_at }| {
                expire_at.map_or(Some(val.as_str()), |timestamp| {
                    if timestamp >= Instant::now() {
                        Some(val.as_str())
                    } else {
                        None
                    }
                })
            })
    }

    pub fn set(&mut self, key: &str, val: &str, expiry: Option<Duration>) {
        let entry = Entry {
            val: val.to_string(),
            expire_at: expiry.map(|dur| Instant::now() + dur),
        };

        self.container.insert(key.to_string(), entry);
    }
}

struct Entry {
    val: String,
    expire_at: Option<Instant>,
}
