use std::collections::VecDeque;

pub(super) const MAX_GALLERY_THUMBNAILS: usize = 48;
pub(super) const MAX_GALLERY_THUMBNAIL_BYTES: usize = 64 * 1024 * 1024;

struct Entry<K, V> {
    key: K,
    value: V,
    bytes: usize,
}

pub(super) struct LruCache<K, V> {
    entries: VecDeque<Entry<K, V>>,
    bytes: usize,
}

impl<K, V> Default for LruCache<K, V> {
    fn default() -> Self {
        Self {
            entries: VecDeque::new(),
            bytes: 0,
        }
    }
}

impl<K: PartialEq, V: Clone> LruCache<K, V> {
    pub(super) fn get(&mut self, key: &K) -> Option<V> {
        let index = self.entries.iter().position(|entry| &entry.key == key)?;
        let entry = self.entries.remove(index)?;
        let value = entry.value.clone();
        self.entries.push_back(entry);
        Some(value)
    }

    pub(super) fn contains_key(&self, key: &K) -> bool {
        self.entries.iter().any(|entry| &entry.key == key)
    }

    pub(super) fn insert(&mut self, key: K, value: V, bytes: usize) -> bool {
        if bytes == 0 || bytes > MAX_GALLERY_THUMBNAIL_BYTES {
            return false;
        }
        self.remove(&key);
        while self.entries.len() >= MAX_GALLERY_THUMBNAILS
            || self.bytes.saturating_add(bytes) > MAX_GALLERY_THUMBNAIL_BYTES
        {
            let Some(evicted) = self.entries.pop_front() else {
                return false;
            };
            self.bytes = self.bytes.saturating_sub(evicted.bytes);
        }
        self.bytes = self.bytes.saturating_add(bytes);
        self.entries.push_back(Entry { key, value, bytes });
        true
    }

    fn remove(&mut self, key: &K) {
        if let Some(index) = self.entries.iter().position(|entry| &entry.key == key)
            && let Some(removed) = self.entries.remove(index)
        {
            self.bytes = self.bytes.saturating_sub(removed.bytes);
        }
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }

    #[cfg(test)]
    pub(super) fn bytes(&self) -> usize {
        self.bytes
    }
}

#[cfg(test)]
mod tests {
    use super::{LruCache, MAX_GALLERY_THUMBNAIL_BYTES, MAX_GALLERY_THUMBNAILS};

    #[test]
    fn cache_reuses_values_and_evicts_the_least_recently_used_entry() {
        let mut cache = LruCache::default();
        for index in 0..MAX_GALLERY_THUMBNAILS {
            cache.insert(index, index, 1);
        }

        assert_eq!(cache.get(&0), Some(0));
        cache.insert(MAX_GALLERY_THUMBNAILS, MAX_GALLERY_THUMBNAILS, 1);

        assert_eq!(cache.get(&0), Some(0));
        assert_eq!(cache.get(&1), None);
    }

    #[test]
    fn cache_enforces_both_entry_and_decoded_byte_caps() {
        let mut cache = LruCache::default();
        for index in 0..MAX_GALLERY_THUMBNAILS {
            cache.insert(index, index, 1);
        }
        cache.insert(MAX_GALLERY_THUMBNAILS, MAX_GALLERY_THUMBNAILS, 1);
        assert_eq!(cache.len(), MAX_GALLERY_THUMBNAILS);
        assert_eq!(cache.get(&0), None);

        let mut bytes = LruCache::default();
        let half = MAX_GALLERY_THUMBNAIL_BYTES / 2;
        bytes.insert(1, 1, half);
        bytes.insert(2, 2, half);
        bytes.insert(3, 3, 1);
        assert_eq!(bytes.bytes(), half + 1);
        assert_eq!(bytes.get(&1), None);
        assert_eq!(bytes.get(&2), Some(2));
        assert!(!bytes.insert(4, 4, MAX_GALLERY_THUMBNAIL_BYTES + 1));
    }
}
