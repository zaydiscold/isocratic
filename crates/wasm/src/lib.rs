//! One JSON call in, one JSON answer out, over plain linear memory.
use std::alloc::{alloc, dealloc, Layout};

/// # Safety
/// The caller must free the block with `iso_free` and the same length.
#[no_mangle]
pub unsafe extern "C" fn iso_alloc(len: usize) -> *mut u8 {
    alloc(Layout::from_size_align_unchecked(len.max(1), 8))
}

/// # Safety
/// `ptr` and `len` must come from `iso_alloc` or from a returned answer.
#[no_mangle]
pub unsafe extern "C" fn iso_free(ptr: *mut u8, len: usize) {
    dealloc(ptr, Layout::from_size_align_unchecked(len.max(1), 8))
}

#[no_mangle]
pub extern "C" fn iso_version() -> usize {
    isocratic_core::VERSION.len()
}
