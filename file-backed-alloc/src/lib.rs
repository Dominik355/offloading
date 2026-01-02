use core::ptr::NonNull;
use linked_list_allocator::Heap;
use memmap2::MmapMut;
use parking_lot::Mutex;
use std::alloc::Layout;
use std::fs::OpenOptions;
use std::io;
use std::path::Path;

pub struct FileBacked {
    _mmap: MmapMut,
    heap: Mutex<Heap>,
}

impl FileBacked {
    pub fn open(capacity: usize, path: &Path) -> Result<Self, io::Error> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(path)?;
        file.set_len(capacity as u64)?;
        let mut mmap = unsafe { MmapMut::map_mut(&file)? };
        let ptr = mmap.as_mut_ptr();
        let heap = Mutex::new(unsafe { Heap::new(ptr, capacity) });
        Ok(Self { _mmap: mmap, heap })
    }

    pub unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        self.heap
            .lock()
            .allocate_first_fit(layout)
            .map(|x| x.as_ptr())
            .unwrap_or(::core::ptr::null_mut())
    }

    pub unsafe fn dealloc(&self, ptr: NonNull<u8>, layout: Layout) {
        unsafe {
            self.heap.lock().deallocate(ptr, layout);
        }
    }
}
