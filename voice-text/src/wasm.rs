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
/// Marks as synthetic the sound in the buffer, 32 bits a sample. `from`: seconds since the start of what is being said.
#[unsafe(no_mangle)]
pub extern "C" fn mark(size: usize, rate: u32, from: f32) -> usize {
    BUFFER.with_borrow_mut(|b| {
        let x: Vec<f32> = b[..size.min(b.len())].chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        *b = crate::mark::mark(&x, rate, from).into_iter().flat_map(f32::to_le_bytes).collect();
        b.len()
    })
}
/// Not zero if the text in the buffer must not be read by this voice. See guard.rs.
#[unsafe(no_mangle)]
pub extern "C" fn refuse(size: usize, person: u32) -> u32 {
    BUFFER.with_borrow(|b| u32::from(crate::guard::refuse(&String::from_utf8_lossy(&b[..size.min(b.len())]), person != 0).is_some()))
}
