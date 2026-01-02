use offload::{Offloaded, Offloader};
use std::collections::HashMap;
use std::hash::Hash;

// Let's consider a use-case:
//
// We need to store data accessed by a key. (e.g. enriching data in data pipeline)
// Performance is not that critical, but memory consumption is. Data is huge, might take 10s of GBs.
// We want to avoid keeping everything in RAM (might even be impossible), so we offload data to
// disk-backed storage. The entries won't be modified, nor will often be deleted.
// More like an immutable kind of map.
// Instead of using some embedded K-V database, we can simply offload every value to disk and keep
// a pointer using mmap. Because data is immutable, we will be only reading them. So put there
// also a zero-copy deserialization layer. And here we go
//
// Getting some worker thread that would take care of deallocating and stuff would make it more
// KV embedded storage than a simple hashmap. But this whole thing is just an idea

/// Immutable HashMap storing serialized values offloaded to disk-backed storage
/// that might be accessed in zero-copy deserialization manner
pub struct OffloadedHashMap<K, V>
where
    K: Eq + Hash,
{
    map: HashMap<K, Offloaded>,
    offloader: Offloader,
    _phantom_value: std::marker::PhantomData<V>,
}

impl<K, V> OffloadedHashMap<K, V>
where
    K: Eq + Hash,
{
    // for testing to retrieve file info
    pub fn offloader(&self) -> &Offloader {
        &self.offloader
    }
}

impl<K, V> OffloadedHashMap<K, V>
where
    K: Eq + Hash,
    V: rkyv_type::Rkyv,
{
    pub fn new(base_capacity: usize) -> Self {
        Self {
            map: HashMap::new(),
            offloader: Offloader::with_capacity(base_capacity, false),
            _phantom_value: std::marker::PhantomData,
        }
    }

    // TODO - inspect rkyv deeper, i think there is useless allocation here.
    // rkyv might be able to serialize and write directly into the file pointer it gets without intermediate Vec allocation
    pub fn insert(&mut self, key: K, value: &V) -> Option<Offloaded> {
        let bytes = rkyv::to_bytes(value).unwrap();
        let offloaded = self.offloader.offload(&bytes);
        self.map.insert(key, offloaded)
    }

    pub fn get(&self, key: &K) -> Option<&V::Archived> {
        self.map
            .get(key)
            .map(|offloaded| unsafe { rkyv::access_unchecked::<V::Archived>(offloaded.data()) })
    }

    pub fn get_owned<E>(&self, key: &K) -> Option<V> {
        self.get(key)
            .map(|archived| rkyv::deserialize(archived).unwrap())
    }

    pub fn remove(&mut self, key: &K) -> Option<Offloaded> {
        self.map.remove(key)
    }

    pub fn contains_key(&self, key: &K) -> bool {
        self.map.contains_key(key)
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rkyv::{Archive, Deserialize, Serialize};

    #[derive(Archive, Serialize, Deserialize, Debug, PartialEq, Eq)]
    #[rkyv(derive(Debug))]
    struct TestEntry {
        id: u32,
        score: u64,
        payload: [u8; 16],
    }

    impl TestEntry {
        fn new(seed: u32) -> Self {
            Self {
                id: seed,
                score: seed as u64 * 10,
                payload: [seed as u8; 16],
            }
        }
    }

    #[test]
    fn inserts_and_reads_archived_values() {
        let mut map = OffloadedHashMap::<u32, TestEntry>::new(8 * 1024 * 1024);
        let entry = TestEntry::new(7);
        map.insert(7, &entry);

        let archived = map.get(&7).expect("entry should exist");
        assert_eq!(archived.id, entry.id);
        assert_eq!(archived.score, entry.score);
        assert_eq!(archived.payload, entry.payload);
        assert!(map.contains_key(&7));
        assert_eq!(map.len(), 1);

        println!("GETTING: {:#?}", archived);
    }
}
