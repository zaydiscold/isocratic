//! The engine for browsers. Text goes in and out as JSON in plain memory.
use std::alloc::{GlobalAlloc, Layout, System};
use isocratic_core::engine::Engine;
use serde_json::{json, Value};
use std::cell::RefCell;

thread_local!(static ENGINE: RefCell<Engine> = RefCell::new(Engine::default()));

#[no_mangle]
pub extern "C" fn iso_alloc(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()) as *mut u8
}

/// # Safety
/// `ptr` and `len` must come from `iso_alloc` or `iso_call`, and be freed once.
#[no_mangle]
pub unsafe extern "C" fn iso_free(ptr: *mut u8, len: usize) {
    drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)));
}

/// Takes `{"op", "params"}` and optional file bytes. Returns the length in the
/// high half and the address in the low half.
///
/// # Safety
/// Both ranges must be readable for their full length.
#[no_mangle]
pub unsafe extern "C" fn iso_call(req: *const u8, req_len: usize, data: *const u8, data_len: usize) -> u64 {
    let request = std::slice::from_raw_parts(req, req_len);
    let bytes = if data_len == 0 { &[][..] } else { std::slice::from_raw_parts(data, data_len) };
    let reply = match serde_json::from_slice::<Value>(request) {
        Ok(mut r) => {
            let params = r["params"].take();
            match ENGINE.with(|e| e.borrow_mut().call(r["op"].as_str().unwrap_or(""), params, bytes)) {
                Ok(v) => json!({ "ok": v }),
                Err(e) => json!({ "error": e }),
            }
        }
        Err(e) => json!({ "error": e.to_string() }),
    };
    let out = reply.to_string().into_bytes().into_boxed_slice();
    let len = out.len() as u64;
    (len << 32) | (Box::into_raw(out) as *mut u8 as usize as u64 & 0xFFFF_FFFF)
}

/// The usual memory manager, but called and not copied into every place that needs memory. That
/// makes the engine, which travels inside the page, smaller.
struct Heap;
unsafe impl GlobalAlloc for Heap {
    #[inline(never)]
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { System.alloc(l) }
    #[inline(never)]
    unsafe fn dealloc(&self, at: *mut u8, l: Layout) { System.dealloc(at, l) }
    #[inline(never)]
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 { System.alloc_zeroed(l) }
    #[inline(never)]
    unsafe fn realloc(&self, at: *mut u8, l: Layout, size: usize) -> *mut u8 { System.realloc(at, l, size) }
}
#[global_allocator]
static HEAP: Heap = Heap;
