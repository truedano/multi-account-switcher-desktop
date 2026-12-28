use std::collections::VecDeque;

pub const MIN_POOL_CAPACITY: usize = 2;
pub const MAX_POOL_CAPACITY: usize = 5;
pub const DEFAULT_POOL_CAPACITY: usize = 3;

/// Tracks active resident WebView slot keys in LRU order.
/// Front = most recently used (MRU), Back = least recently used (LRU).
#[derive(Debug, Clone)]
pub struct LruPool<K> {
    capacity: usize,
    order: VecDeque<K>,
}

impl<K: Eq> LruPool<K> {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.clamp(MIN_POOL_CAPACITY, MAX_POOL_CAPACITY),
            order: VecDeque::new(),
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    pub fn contains(&self, key: &K) -> bool {
        self.order.iter().any(|item| item == key)
    }

    pub fn touch(&mut self, key: K) -> Vec<K> {
        if let Some(pos) = self.order.iter().position(|item| item == &key) {
            if let Some(existing) = self.order.remove(pos) {
                self.order.push_front(existing);
            }
            return Vec::new();
        }

        self.order.push_front(key);
        self.evict_overflow()
    }

    pub fn remove(&mut self, key: &K) -> bool {
        if let Some(pos) = self.order.iter().position(|item| item == key) {
            self.order.remove(pos);
            true
        } else {
            false
        }
    }

    pub fn set_capacity(&mut self, new_capacity: usize) -> Vec<K> {
        self.capacity = new_capacity.clamp(MIN_POOL_CAPACITY, MAX_POOL_CAPACITY);
        self.evict_overflow()
    }

    fn evict_overflow(&mut self) -> Vec<K> {
        let mut evicted = Vec::new();
        while self.order.len() > self.capacity {
            if let Some(oldest) = self.order.pop_back() {
                evicted.push(oldest);
            }
        }
        evicted
    }

    pub fn keys_mru_to_lru(&self) -> Vec<&K> {
        self.order.iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_capacity_to_supported_range() {
        assert_eq!(LruPool::<String>::new(0).capacity(), MIN_POOL_CAPACITY);
        assert_eq!(LruPool::<String>::new(1).capacity(), MIN_POOL_CAPACITY);
        assert_eq!(LruPool::<String>::new(3).capacity(), 3);
        assert_eq!(LruPool::<String>::new(5).capacity(), MAX_POOL_CAPACITY);
        assert_eq!(LruPool::<String>::new(25).capacity(), MAX_POOL_CAPACITY);
    }

    #[test]
    fn insert_adds_keys_in_mru_order_without_eviction_under_capacity() {
        let mut pool = LruPool::new(3);
        assert!(pool.is_empty());

        assert!(pool.touch("a").is_empty());
        assert!(pool.touch("b").is_empty());
        assert_eq!(pool.len(), 2);
        assert!(pool.contains(&"a"));
        assert!(pool.contains(&"b"));
        assert_eq!(pool.keys_mru_to_lru(), vec![&"b", &"a"]);
    }

    #[test]
    fn hitting_existing_key_moves_it_to_mru_without_duplicate() {
        let mut pool = LruPool::new(3);
        pool.touch("a");
        pool.touch("b");
        pool.touch("c");

        let evicted = pool.touch("a");
        assert!(evicted.is_empty());
        assert_eq!(pool.len(), 3);
        assert_eq!(pool.keys_mru_to_lru(), vec![&"a", &"c", &"b"]);
    }

    #[test]
    fn exceeding_capacity_evicts_least_recently_used_key() {
        let mut pool = LruPool::new(3);
        pool.touch("a");
        pool.touch("b");
        pool.touch("c");
        // Refresh "a" so "b" becomes LRU
        pool.touch("a");

        let evicted = pool.touch("d");
        assert_eq!(evicted, vec!["b"]);
        assert_eq!(pool.len(), 3);
        assert!(!pool.contains(&"b"));
        assert_eq!(pool.keys_mru_to_lru(), vec![&"d", &"a", &"c"]);
    }

    #[test]
    fn manual_remove_deletes_key_and_reports_presence() {
        let mut pool = LruPool::new(3);
        pool.touch("a");
        pool.touch("b");

        assert!(pool.remove(&"a"));
        assert!(!pool.remove(&"a"));
        assert!(!pool.remove(&"missing"));
        assert!(!pool.contains(&"a"));
        assert_eq!(pool.len(), 1);
        assert_eq!(pool.keys_mru_to_lru(), vec![&"b"]);
    }

    #[test]
    fn shrinking_capacity_evicts_oldest_entries_immediately() {
        let mut pool = LruPool::new(5);
        pool.touch("a");
        pool.touch("b");
        pool.touch("c");
        pool.touch("d");
        // Order: d, c, b, a

        let evicted = pool.set_capacity(2);
        assert_eq!(pool.capacity(), 2);
        assert_eq!(evicted, vec!["a", "b"]);
        assert_eq!(pool.keys_mru_to_lru(), vec![&"d", &"c"]);
    }
}
