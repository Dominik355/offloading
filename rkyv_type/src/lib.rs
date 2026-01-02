/// Traits for easy use of rkyv serialization/deserialization in generic methods.
///
/// # Example
/// ```ignore
/// fn serialize_something<T: RkyvSerialize>(value: &T) -> Vec<u8> {
///     rkyv_type::to_bytes(value).unwrap().to_vec()
/// }
///
/// fn deserialize_something<T: RkyvDeserialize>(bytes: &[u8]) -> T {
///     rkyv_type::from_bytes(bytes).unwrap()
/// }
/// ```
use rkyv::{
    Archive, Deserialize, Serialize, api::high::HighValidator, de::Pool, rancor, rancor::Strategy,
    ser::allocator::ArenaHandle,
};

pub trait RkyvSerialize:
    for<'a> Serialize<
    Strategy<
        rkyv::ser::Serializer<rkyv::util::AlignedVec, ArenaHandle<'a>, rkyv::ser::sharing::Share>,
        rancor::Error,
    >,
>
{
}

impl<T> RkyvSerialize for T where
    T: Archive
        + for<'a> Serialize<
            Strategy<
                rkyv::ser::Serializer<
                    rkyv::util::AlignedVec,
                    ArenaHandle<'a>,
                    rkyv::ser::sharing::Share,
                >,
                rancor::Error,
            >,
        >
{
}

/// Trait alias for types that can be deserialized with rkyv.
///
/// Use this as a bound when you need a type that can be deserialized.
pub trait RkyvDeserializeUnchecked:
    Archive<Archived: Deserialize<Self, Strategy<Pool, rancor::Error>>> + Sized
{
}

impl<T> RkyvDeserializeUnchecked for T
where
    T: Archive + Sized,
    T::Archived: Deserialize<T, Strategy<Pool, rancor::Error>>,
{
}

/// Trait alias for types that can be safely deserialized with rkyv (with validation).
pub trait RkyvDeserialize: RkyvDeserializeUnchecked + RkyvCheckBytes {}

impl<T> RkyvDeserialize for T where T: RkyvDeserializeUnchecked + RkyvCheckBytes {}

/// Trait for types that support both rkyv serialization and unchecked deserialization.
pub trait RkyvUnchecked: RkyvSerialize + RkyvDeserializeUnchecked {}

impl<T> RkyvUnchecked for T where T: RkyvSerialize + RkyvDeserializeUnchecked {}

/// Trait for types that can be checked during deserialization.
pub trait RkyvCheckBytes:
    Archive<Archived: for<'a> rkyv::bytecheck::CheckBytes<HighValidator<'a, rancor::Error>>>
{
}

impl<T> RkyvCheckBytes for T
where
    T: Archive,
    T::Archived: for<'a> rkyv::bytecheck::CheckBytes<HighValidator<'a, rancor::Error>>,
{
}

/// This combines `Rkyv` (serialization + deserialization) with `RkyvCheckBytes`
/// (validation during deserialization).
pub trait Rkyv: RkyvUnchecked + RkyvCheckBytes {}

impl<T> Rkyv for T where T: RkyvUnchecked + RkyvCheckBytes {}

#[inline]
pub fn to_bytes<T: RkyvSerialize>(value: &T) -> Result<rkyv::util::AlignedVec, rancor::Error> {
    rkyv::to_bytes::<rancor::Error>(value)
}

#[inline]
pub fn access<T>(bytes: &[u8]) -> Result<&T::Archived, rancor::Error>
where
    T: RkyvCheckBytes,
{
    rkyv::access::<T::Archived, rancor::Error>(bytes)
}

#[inline]
pub fn from_bytes<T: RkyvDeserialize>(bytes: &[u8]) -> Result<T, rancor::Error> {
    rkyv::from_bytes::<T, rancor::Error>(bytes)
}

#[inline]
pub fn from_bytes_unchecked<T: RkyvDeserializeUnchecked>(bytes: &[u8]) -> Result<T, rancor::Error> {
    unsafe { rkyv::from_bytes_unchecked::<T, rancor::Error>(bytes) }
}

#[cfg(test)]
mod showcase {
    use rkyv::rancor;
    use std::collections::HashMap;
    use std::hash::Hash;
    use std::marker::PhantomData;

    #[derive(Default)]
    pub struct RkyvMapWrapper<K, V> {
        inner: HashMap<K, Vec<u8>>,
        _value_phantom: PhantomData<V>,
    }

    // INSERT
    impl<K, V> RkyvMapWrapper<K, V>
    where
        K: Eq + Hash,
    {
        pub fn insert(&mut self, key: K, value: &V)
        where
            V: crate::RkyvSerialize,
        {
            self.inner
                .insert(key, rkyv::to_bytes(value).unwrap().into_vec());
        }
    }

    // GET [ARCHIVED] [CHECKED]
    impl<K, V> RkyvMapWrapper<K, V>
    where
        K: Eq + Hash,
    {
        pub fn get_archived(&self, key: &K) -> Option<&V::Archived>
        where
            V: crate::RkyvCheckBytes,
        {
            self.inner
                .get(key)
                .and_then(|bytes| rkyv::access::<V::Archived, rancor::Error>(bytes).ok())
        }
    }

    // GET [ARCHIVED] [UNCHECKED]
    impl<K, V> RkyvMapWrapper<K, V>
    where
        K: Eq + Hash,
    {
        pub fn get_archived_unchecked(&self, key: &K) -> Option<&V::Archived>
        where
            V: crate::RkyvDeserializeUnchecked,
        {
            self.inner
                .get(key)
                .map(|bytes| unsafe { rkyv::access_unchecked::<V::Archived>(bytes) })
        }
    }

    // GET [UNCHECKED]
    impl<K, V> RkyvMapWrapper<K, V>
    where
        K: Eq + Hash,
    {
        pub fn get(&self, key: &K) -> Option<V>
        where
            V: crate::RkyvDeserialize,
        {
            self.inner
                .get(key)
                .and_then(|bytes| rkyv::from_bytes::<V, rancor::Error>(bytes).ok())
        }
    }

    #[test]
    fn test_map() {
        let mut map = RkyvMapWrapper::<u32, String>::default();
        map.insert(1, &"hello".to_string());
        let _ = map.get(&1).unwrap();
        let _ = map.get_archived(&1).unwrap();
        let _ = map.get_archived_unchecked(&1).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Archive, Serialize, Deserialize, Debug, PartialEq, Clone)]
    #[rkyv(compare(PartialEq), derive(Debug))]
    struct TestStruct {
        id: u32,
        name: String,
        data: Vec<u8>,
    }

    fn generic_serialize<T: RkyvSerialize>(value: &T) -> rkyv::util::AlignedVec {
        to_bytes(value).unwrap()
    }

    fn generic_deserialize<T: Rkyv>(bytes: &[u8]) -> T {
        from_bytes(bytes).unwrap()
    }

    fn generic_roundtrip<T: Rkyv + PartialEq + std::fmt::Debug>(value: &T) {
        let bytes = generic_serialize(value);
        let restored: T = generic_deserialize(&bytes);
        assert_eq!(value, &restored);
    }

    #[test]
    fn test_primitive_roundtrip() {
        generic_roundtrip(&42u32);
        generic_roundtrip(&"hello".to_string());
        generic_roundtrip(&vec![1u8, 2, 3, 4]);
    }

    #[test]
    fn test_struct_roundtrip() {
        let test = TestStruct {
            id: 123,
            name: "test".to_string(),
            data: vec![1, 2, 3],
        };
        generic_roundtrip(&test);
    }

    #[test]
    fn test_zero_copy_access() {
        let value = 42u32;
        let bytes = to_bytes(&value).unwrap();
        let archived = access::<u32>(&bytes).unwrap();
        assert_eq!(*archived, 42);
    }
}
