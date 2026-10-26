use std::hash::Hash;

use chrono::Utc;
use dashmap::DashMap;

pub type Ref<'a, K, V> = dashmap::mapref::one::Ref<'a, K, (V, i64)>;

pub struct Cache<K: Eq + Hash + Clone, V: Clone> {
    values: DashMap<K, (V, i64)>,
}

impl<K: Eq + Hash + Clone, V: Clone> Cache<K, V> {
    pub fn new() -> Self {
        Self {
            values: DashMap::new(),
        }
    }

    pub fn set(&self, key: K, value: V, ttl_secs: i64) -> Option<V> {
        let timestamp = Utc::now().timestamp() + ttl_secs;
        self.values.insert(key, (value, timestamp)).map(|r| r.0)
    }

    pub fn get(&self, key: &K) -> Option<Ref<'_, K, V>> {
        let now = Utc::now().timestamp();
        let found = self.values.get(key);
        if found.as_ref().is_some_and(|v| v.value().1 <= now) {
            drop(found);
            self.values.remove(key);
            None
        } else {
            found
        }
    }
}

impl<K: Eq + Hash + Clone, V: Clone> Default for Cache<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn cache_invalidation() {
        let cache = Cache::new();
        cache.set("key", "value", 1);
        thread::sleep(Duration::from_secs(1));
        assert!(cache.get(&"key").is_none());
    }
}
