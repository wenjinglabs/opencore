// SPDX-License-Identifier: Apache-2.0
use super::{array, translate_to, Isa, MAX_INPUT};

/// C entry point for the optional JNI module. See include/openbridge_isa.h.
///
/// # Safety
/// Input must be readable and immutable for len bytes, and output exclusively
/// writable for capacity bytes, with no overlap. Neither pointer is retained.
#[no_mangle]
pub unsafe extern "C" fn ob_isa_translate(
    source: u32,
    input: *const u8,
    len: usize,
    output: *mut u8,
    capacity: usize,
) -> i32 {
    // SAFETY: the buffer requirements are identical for both ABIs.
    unsafe { dispatch(source, input, len, output, capacity, false) }
}

/// Optional counted array ABI. The buffers contain machine code, not data.
///
/// # Safety
/// Same requirements as ob_isa_translate.
#[no_mangle]
pub unsafe extern "C" fn ob_isa_translate_array(
    source: u32,
    input: *const u8,
    len: usize,
    output: *mut u8,
    capacity: usize,
) -> i32 {
    // SAFETY: the buffer requirements are identical for both ABIs.
    unsafe { dispatch(source, input, len, output, capacity, true) }
}

unsafe fn dispatch(
    source: u32,
    input: *const u8,
    len: usize,
    output: *mut u8,
    capacity: usize,
    arrays: bool,
) -> i32 {
    let source = match source {
        62 => Isa::X64,
        183 => Isa::Arm64,
        _ => return -1,
    };
    if input.is_null() || output.is_null() || len == 0 || len > MAX_INPUT {
        return -1;
    }
    // SAFETY: the caller guarantees valid input for the bounded length.
    let input = unsafe { std::slice::from_raw_parts(input, len) };
    let write = |pos, bytes: &[u8]| {
        // SAFETY: translate_to preflights the total size before any writes.
        // The C buffer can be uninitialized, so avoid forming a Rust slice.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), output.add(pos), bytes.len()) };
    };
    if arrays {
        array::translate_to(source, input, capacity, write)
    } else {
        translate_to(source, input, capacity, write)
    }
    .map_or(-1, |len| len as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abi_validates_before_writing() {
        let input = [0x48, 0x89, 0xf8, 0xc3];
        let mut output = [0xdd; 4];
        let p = input.as_ptr();
        let q = output.as_mut_ptr();
        // SAFETY: both live arrays are disjoint, invalid nulls must be rejected.
        unsafe {
            assert!(ob_isa_translate(0, p, 4, q, 4) < 0);
            assert!(ob_isa_translate(62, std::ptr::null(), 4, q, 4) < 0);
            assert!(ob_isa_translate(62, p, 4, std::ptr::null_mut(), 4) < 0);
            assert!(ob_isa_translate(62, p, 4, q, 3) < 0);
            assert_eq!(output, [0xdd; 4]);
            assert_eq!(ob_isa_translate(62, p, 4, q, 4), 4);
        }
        assert_eq!(output, [0xc0, 0x03, 0x5f, 0xd6]);
    }
}
