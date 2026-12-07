//! Stable hashing. The same bytes give the same hash on every platform and
//! in every build, unlike `std::collections::hash_map::DefaultHasher`.

use xxhash_rust::xxh3::{Xxh3, xxh3_64};

/// Hash a byte slice.
pub fn stable_hash(bytes: &[u8]) -> u64 {
    xxh3_64(bytes)
}

/// Streaming stable hasher for building a hash from several parts.
#[derive(Default, Clone)]
pub struct StableHasher(Xxh3);

impl StableHasher {
    pub fn new() -> Self {
        Self(Xxh3::new())
    }

    pub fn write(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }

    pub fn write_u64(&mut self, v: u64) {
        self.0.update(&v.to_le_bytes());
    }

    pub fn finish(&self) -> u64 {
        self.0.digest()
    }
}

/// Hash a serializable value through its binary encoding.
pub fn hash_value<T: serde::Serialize>(value: &T) -> u64 {
    let bytes = postcard::to_stdvec(value).expect("protocol values always serialize");
    stable_hash(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_stable_across_builds() {
        // Fixed reference value: if this changes, every saved checksum and
        // replay breaks. Never update it without a migration.
        assert_eq!(stable_hash(b"parcel planet"), 2_579_457_959_739_101_809_u64);
    }
}
