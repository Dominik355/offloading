use file_backed_alloc::FileBacked;
use parking_lot::Mutex;
use rand::Rng;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::{alloc::Layout, sync::Arc};

pub struct Offloaded {
    storage: Arc<FileBackedStorage>,
    ptr: NonNull<u8>,
    layout: Layout,
    /// Deallocates the memory when dropped if dealloc_on_drop is true.
    ///
    /// Since this is file-backed memory, this operation involves I/O writes to the
    /// memory-mapped file, which can be significantly slower than regular heap deallocation.
    /// Using this in let's say hash map with thousands of entries being dropped at once can lead to
    /// noticeable performance degradation due to the large number of I/O operations.
    /// In such a case, consider dropping the whole file instead and disable dropping 1 by 1.
    dealloc_on_drop: bool,
}

unsafe impl Send for Offloaded {}
unsafe impl Sync for Offloaded {}

impl Drop for Offloaded {
    fn drop(&mut self) {
        if self.dealloc_on_drop {
            unsafe {
                self.storage.handle.dealloc(self.ptr, self.layout);
            }
        }
    }
}

pub type OffloadedArc = Arc<Offloaded>;

impl Offloaded {
    /// Returns the offloaded data.
    /// The data is guaranteed to be valid until all copies of the Offloaded object are dropped.
    pub fn data(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.ptr.as_ptr(), self.layout.size()) }
    }
}

struct OffloaderInner {
    storages: Vec<Arc<FileBackedStorage>>,
    base_dir: PathBuf,
    base_capacity: usize,
    dealloc_entry_on_drop: bool,
}

struct FileBackedStorage {
    handle: FileBacked,
    file_path: PathBuf,
    capacity: usize,
}

impl Drop for FileBackedStorage {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.file_path);
    }
}

impl FileBackedStorage {
    pub fn file_path(&self) -> &Path {
        &self.file_path
    }
}

/// An offloader that can be used to offload data to disk when it's too large to fit in memory.
#[derive(Clone)]
pub struct Offloader {
    inner: Arc<Mutex<OffloaderInner>>,
}

#[derive(Debug, Clone)]
pub struct StorageStat {
    pub file_path: PathBuf,
    pub bytes_on_disk: u64,
    pub capacity: usize,
}

impl Offloader {
    /// Create a new offloader with the given base path and capacity.
    pub fn new(
        base_path: impl Into<PathBuf>,
        base_capacity: usize,
        dealloc_entry_on_drop: bool,
    ) -> Self {
        Self::with_prefill(base_path, base_capacity, dealloc_entry_on_drop, 0)
    }

    pub fn with_prefill(
        base_path: impl Into<PathBuf>,
        base_capacity: usize,
        dealloc_entry_on_drop: bool,
        preallocate_files: usize,
    ) -> Self {
        let base_dir = base_path.into();
        std::fs::create_dir_all(&base_dir).expect("create offload base directory");
        let offloader = Self {
            inner: Arc::new(Mutex::new(OffloaderInner {
                storages: Vec::new(),
                base_dir,
                base_capacity,
                dealloc_entry_on_drop,
            })),
        };
        if preallocate_files > 0 {
            let mut guard = offloader.inner.lock();
            let capacity = guard.base_capacity;
            for _ in 0..preallocate_files {
                Self::create_storage_locked(&mut guard, capacity);
            }
        }
        offloader
    }

    pub fn with_capacity_prefilled(
        base_capacity: usize,
        dealloc_entry_on_drop: bool,
        preallocate_files: usize,
    ) -> Self {
        Self::with_prefill(
            std::env::temp_dir().join(format!(
                "alloc_offload_{}_{}",
                std::process::id(),
                random_string(16),
            )),
            base_capacity,
            dealloc_entry_on_drop,
            preallocate_files,
        )
    }

    pub fn with_capacity(base_capacity: usize, dealloc_entry_on_drop: bool) -> Self {
        Self::with_capacity_prefilled(base_capacity, dealloc_entry_on_drop, 0)
    }

    fn allocate(&self, size: usize) -> (Arc<FileBackedStorage>, Layout, NonNull<u8>, bool) {
        let layout = Layout::from_size_align(size, 8).unwrap();

        let mut inner = self.inner.lock();

        for storage in inner.storages.iter() {
            unsafe {
                let ptr = storage.handle.alloc(layout);
                if !ptr.is_null() {
                    return (
                        storage.clone(),
                        layout,
                        NonNull::new_unchecked(ptr),
                        inner.dealloc_entry_on_drop,
                    );
                }
            }
        }

        let storage = Self::create_storage_locked(&mut inner, size);

        unsafe {
            let ptr = storage.handle.alloc(layout);
            (
                storage,
                layout,
                NonNull::new(ptr).expect("BUG: Not able to allocate in a freshly created file"),
                inner.dealloc_entry_on_drop,
            )
        }
    }

    fn create_storage_locked(
        inner: &mut OffloaderInner,
        min_size: usize,
    ) -> Arc<FileBackedStorage> {
        let file_path = inner
            .base_dir
            .join(format!("heap_{}.dat", inner.storages.len()));
        let mut target_capacity = inner.base_capacity.max(1024);
        while target_capacity < min_size {
            target_capacity <<= 1;
        }
        let handle = FileBacked::open(target_capacity, file_path.as_path()).unwrap();
        let storage = Arc::new(FileBackedStorage {
            handle,
            file_path,
            capacity: target_capacity,
        });
        inner.storages.push(storage.clone());
        storage
    }

    pub fn storage_stats(&self) -> Vec<StorageStat> {
        self.inner
            .lock()
            .storages
            .iter()
            .map(|storage| StorageStat {
                file_path: storage.file_path().to_path_buf(),
                bytes_on_disk: std::fs::metadata(storage.file_path())
                    .map(|meta| meta.len())
                    .unwrap_or_default(),
                capacity: storage.capacity,
            })
            .collect()
    }

    /// Offload the given data to disk.
    /// Data are copied to the offloaded memory, leaving the original data untouched.
    pub fn offload(&self, data: &[u8]) -> Offloaded {
        let (storage, layout, ptr, dealloc_on_drop) = self.allocate(data.len());

        unsafe {
            std::slice::from_raw_parts_mut(ptr.as_ptr(), data.len()).copy_from_slice(data);
        }

        Offloaded {
            storage,
            ptr,
            layout,
            dealloc_on_drop,
        }
    }

    pub fn offload_clonable(&self, data: &[u8]) -> OffloadedArc {
        Arc::new(self.offload(data))
    }
}

impl Default for Offloader {
    fn default() -> Self {
        Self::with_capacity(1024 * 1024, true)
    }
}

fn random_string(len: usize) -> String {
    rand::rng()
        .sample_iter(&rand::distr::Alphanumeric)
        .take(len)
        .map(char::from)
        .collect()
}

#[cfg(test)]
mod tests {

    #[test]
    fn test_basic_offload() {
        let offloader = super::Offloader::default();
        let offloaded = offloader.offload(b"Hello, world!");
        let offloaded_2 = offloader.offload(b"From Offloaded memory!");
        assert_eq!(offloaded.data(), b"Hello, world!");
        assert_eq!(offloaded_2.data(), b"From Offloaded memory!");
    }

    #[test]
    fn test_large_offload() {
        let offloader = super::Offloader::default();
        let v = vec![0u8; 2 * 1024 * 1024];
        let offloaded = offloader.offload(&v);
        assert_eq!(offloaded.data().len(), 2 * 1024 * 1024);
    }

    #[test]
    fn test_small_then_large_offload() {
        let offloader = super::Offloader::default();
        let offloaded = offloader.offload(b"Hello, world!");
        let v = vec![0u8; 2 * 1024 * 1024];
        let offloaded_2 = offloader.offload(&v);
        assert_eq!(offloaded.data(), b"Hello, world!");
        assert_eq!(offloaded_2.data().len(), 2 * 1024 * 1024);
    }

    #[test]
    fn test_prefilled_storage() {
        let base = std::env::temp_dir().join(format!(
            "offload_prefill_test_{}",
            super::random_string(8)
        ));
        let offloader = super::Offloader::with_prefill(base.clone(), 64 * 1024, true, 2);
        assert_eq!(offloader.storage_stats().len(), 2);
        drop(offloader);
        let _ = std::fs::remove_dir_all(base);
    }
}
