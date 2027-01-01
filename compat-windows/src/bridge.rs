//! Trusted in-process CRT primitives. Never expose to unconfined guest code.
use crate::preflight::Symbol;
use core::ptr;

#[derive(Debug, PartialEq, Eq)]
pub enum Missing {
    Module,
    Export,
}

/// ASCII case-insensitive DLL basename, case-sensitive export, no host search.
pub fn resolve(module: &str, symbol: Symbol<'_>) -> Result<*const (), Missing> {
    if !module.eq_ignore_ascii_case("msvcrt.dll") {
        return Err(Missing::Module);
    }
    match symbol {
        Symbol::Name("memcpy") => Ok(copy as *const ()),
        Symbol::Name("memmove") => Ok(move_bytes as *const ()),
        Symbol::Name("memset") => Ok(fill as *const ()),
        Symbol::Name("memcmp") => Ok(compare as *const ()),
        Symbol::Name("strlen") => Ok(length as *const ()),
        Symbol::Name("strcmp") => Ok(compare_bytes as *const ()),
        Symbol::Name("wcscmp") => Ok(compare_wide as *const ()),
        _ => Err(Missing::Export),
    }
}

unsafe extern "win64" fn copy(dst: *mut u8, src: *const u8, n: usize) -> *mut u8 {
    if n != 0 {
        ptr::copy_nonoverlapping(src, dst, n)
    }
    dst
}
unsafe extern "win64" fn move_bytes(dst: *mut u8, src: *const u8, n: usize) -> *mut u8 {
    if n != 0 {
        ptr::copy(src, dst, n)
    }
    dst
}
unsafe extern "win64" fn fill(dst: *mut u8, value: i32, n: usize) -> *mut u8 {
    if n != 0 {
        ptr::write_bytes(dst, value as u8, n)
    }
    dst
}
unsafe extern "win64" fn compare(a: *const u8, b: *const u8, n: usize) -> i32 {
    for i in 0..n {
        let diff = i32::from(*a.add(i)) - i32::from(*b.add(i));
        if diff != 0 {
            return diff;
        }
    }
    0
}
unsafe extern "win64" fn length(mut s: *const u8) -> usize {
    let mut n = 0;
    while *s != 0 {
        n += 1;
        s = s.add(1)
    }
    n
}
unsafe fn string_compare<T: Copy + Into<i32>>(mut a: *const T, mut b: *const T) -> i32 {
    loop {
        let x = (*a).into();
        let diff = x - (*b).into();
        if x == 0 || diff != 0 {
            return diff;
        }
        a = a.add(1);
        b = b.add(1);
    }
}
unsafe extern "win64" fn compare_bytes(a: *const u8, b: *const u8) -> i32 {
    string_compare(a, b)
}
unsafe extern "win64" fn compare_wide(a: *const u16, b: *const u16) -> i32 {
    string_compare(a, b)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_resolution() {
        assert_eq!(
            resolve("MSVCRT.DLL", Symbol::Name("strlen")),
            Ok(length as *const ())
        );
        assert_eq!(
            resolve("msvcrt.dll", Symbol::Name("StrLen")),
            Err(Missing::Export)
        );
        assert_eq!(
            resolve("msvcrt.dll", Symbol::Ordinal(1)),
            Err(Missing::Export)
        );
        assert_eq!(
            resolve("../msvcrt.dll", Symbol::Name("strlen")),
            Err(Missing::Module)
        );
    }
    #[test]
    fn memory_contracts() {
        let mut buf = [0; 5];
        let p = buf.as_mut_ptr();
        unsafe {
            assert_eq!(copy(p, b"abcd".as_ptr(), 4), p);
            assert_eq!(move_bytes(p.add(1), p, 4), p.add(1));
            assert_eq!(&buf, b"aabcd");
            assert_eq!(fill(p, 0x1ff, 2), p);
            assert_eq!(buf, [255, 255, 98, 99, 100]);
            assert!(compare(p, b"abc".as_ptr(), 1) > 0);
            assert_eq!(compare(p, p, 5), 0);
        }
    }
    #[test]
    fn zero_terminated() {
        unsafe {
            assert_eq!(length(b"a\0b".as_ptr()), 1);
            assert_eq!(compare_bytes(b"a\0b".as_ptr(), b"a\0".as_ptr()), 0);
            assert!(compare_bytes(b"\xff\0".as_ptr(), b"\x7f\0".as_ptr()) > 0);
            assert!(compare_wide([0x8000, 0].as_ptr(), [0x7fff, 0].as_ptr()) > 0);
            assert_eq!(compare_wide([0, 2].as_ptr(), [0, 1].as_ptr()), 0);
        }
    }
}
