//! The few functions a browser calls. Text goes in and out through one buffer.

use std::cell::RefCell;
thread_local!(static BUFFER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) });

#[unsafe(no_mangle)]
pub extern "C" fn buffer(size: usize) -> *mut u8 {
    BUFFER.with_borrow_mut(|b| { b.resize(size, 0); b.as_mut_ptr() })
}
fn run(size: usize, f: impl Fn(&str) -> String) -> usize {
    BUFFER.with_borrow_mut(|b| {
        let t = String::from_utf8_lossy(&b[..size.min(b.len())]).into_owned();
        *b = f(&t).into_bytes();
        b.len()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn result() -> *const u8 {
    BUFFER.with_borrow(|b| b.as_ptr())
}
/// The sounds of the text in the buffer, whose first line is the language.
#[unsafe(no_mangle)]
pub extern "C" fn sounds(size: usize) -> usize {
    run(size, |t| { let (l, t) = t.split_once('\n').unwrap_or(("it", t)); crate::sounds(t, l) })
}
/// The sentences of the text in the buffer, one per line.
#[unsafe(no_mangle)]
pub extern "C" fn sentences(size: usize) -> usize {
    run(size, |t| crate::sentences(t).join("\n"))
}
