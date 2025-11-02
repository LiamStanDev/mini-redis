use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::RwLock;

pub struct Storage {
    container: RwLock<HashMap<String, Entry>>,
}

impl Storage {
    pub fn new() -> Storage {
        Storage {
            container: RwLock::new(HashMap::new()),
        }
    }

    pub async fn get(&self, key: &str) -> Option<Arc<String>> {
        let container = self.container.read().await;

        if let Some(entry) = container.get(key) {
            if let Some(timestamp) = entry.expire_at {
                if timestamp <= Instant::now() {
                    return None;
                }
            }
            Some(entry.val.clone())
        } else {
            None
        }
    }

    pub async fn set(&self, key: &str, val: &str, expiry: Option<Duration>) {
        let mut container = self.container.write().await;
        let entry = Entry {
            val: Arc::new(val.to_string()),
            expire_at: expiry.map(|dur| Instant::now() + dur),
        };

        container.insert(key.to_string(), entry);
    }

    pub async fn cleanup_expired(&self) {
        let mut container = self.container.write().await;

        container.retain(|_, entry| entry.expire_at.is_none_or(|t| t > Instant::now()));
    }
}

struct Entry {
    val: Arc<String>,
    expire_at: Option<Instant>,
}
