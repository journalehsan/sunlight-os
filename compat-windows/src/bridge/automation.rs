//! Built-in OLE Automation subset for trusted Win64 callers. All non-null
//! BSTRs must belong to this allocator. VARIANT arguments must be initialized.
use super::{Missing, Symbol};
use alloc::alloc::{alloc_zeroed, dealloc, Layout};
use core::{mem::MaybeUninit, ptr};

pub(super) fn resolve(symbol: Symbol<'_>) -> Result<*const (), Missing> {
    use Symbol::*;
    Ok(match symbol {
        Ordinal(2) | Name("SysAllocString") => from_z as *const (),
        Ordinal(4) | Name("SysAllocStringLen") => from_units as *const (),
        Ordinal(6) | Name("SysFreeString") => free as *const (),
        Ordinal(7) | Name("SysStringLen") => length as *const (),
        Ordinal(8) | Name("VariantInit") => init as *const (),
        Ordinal(9) | Name("VariantClear") => clear as *const (),
        Ordinal(10) | Name("VariantCopy") => copy as *const (),
        _ => return Err(Missing::Export),
    })
}

fn layout(bytes: u32) -> Layout {
    // Win64: four-byte byte count, UTF-16 payload and trailing NUL.
    Layout::from_size_align(bytes as usize + 6, 4).unwrap()
}

unsafe extern "win64" fn from_units(src: *const u16, count: u32) -> *mut u16 {
    let Some(bytes) = count.checked_mul(2) else {
        return ptr::null_mut();
    };
    let raw = alloc_zeroed(layout(bytes));
    if raw.is_null() {
        return ptr::null_mut();
    }
    raw.cast::<u32>().write(bytes);
    let s = raw.add(4).cast::<u16>();
    if !src.is_null() {
        ptr::copy_nonoverlapping(src, s, count as usize)
    }
    s
}
unsafe extern "win64" fn from_z(src: *const u16) -> *mut u16 {
    if src.is_null() {
        return ptr::null_mut();
    }
    let mut count = 0;
    while *src.add(count) != 0 {
        count += 1;
        if count > u32::MAX as usize / 2 {
            return ptr::null_mut();
        }
    }
    from_units(src, count as u32)
}
unsafe extern "win64" fn length(s: *const u16) -> u32 {
    if s.is_null() {
        0
    } else {
        s.cast::<u32>().sub(1).read() / 2
    }
}
unsafe extern "win64" fn free(s: *mut u16) {
    if !s.is_null() {
        let raw = s.cast::<u32>().sub(1);
        dealloc(raw.cast(), layout(raw.read()));
    }
}

// Includes the two-pointer record union. Never read inactive bytes as values.
#[repr(C, align(8))]
struct Variant {
    vt: u16,
    reserved: [MaybeUninit<u16>; 3],
    data: [MaybeUninit<u64>; 2],
}
const BSTR: u16 = 8;
const INVALID: i32 = 0x80070057u32 as i32;
const BAD_TYPE: i32 = 0x80020008u32 as i32;
const OUT_OF_MEMORY: i32 = 0x8007000eu32 as i32;

fn supported(vt: u16) -> bool {
    // EMPTY, NULL, numeric, date, currency, BSTR, error, bool, decimal.
    matches!(vt,0..=8|10|11|14|16..=23)
}
unsafe extern "win64" fn init(v: *mut Variant) {
    ptr::addr_of_mut!((*v).vt).write(0);
}
unsafe extern "win64" fn clear(v: *mut Variant) -> i32 {
    if v.is_null() {
        return INVALID;
    }
    if !supported((*v).vt) {
        return BAD_TYPE;
    }
    if (*v).vt == BSTR {
        free((*v).data.as_ptr().cast::<*mut u16>().read())
    }
    init(v);
    0
}
unsafe extern "win64" fn copy(dest: *mut Variant, src: *const Variant) -> i32 {
    if dest.is_null() || src.is_null() {
        return INVALID;
    }
    if !supported((*src).vt) {
        return BAD_TYPE;
    }
    if ptr::eq(dest, src) {
        return 0;
    }
    let status = clear(dest);
    if status != 0 {
        return status;
    }
    if (*src).vt == BSTR {
        let original = (*src).data.as_ptr().cast::<*mut u16>().read();
        if !original.is_null() {
            let duplicate = from_units(original, length(original));
            if duplicate.is_null() {
                return OUT_OF_MEMORY;
            }
            ptr::copy_nonoverlapping(src, dest, 1);
            (*dest)
                .data
                .as_mut_ptr()
                .cast::<*mut u16>()
                .write(duplicate);
            return 0;
        }
    }
    ptr::copy_nonoverlapping(src, dest, 1);
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordinal_and_name_agree() {
        for (n, name) in [
            (2, "SysAllocString"),
            (4, "SysAllocStringLen"),
            (6, "SysFreeString"),
            (7, "SysStringLen"),
            (8, "VariantInit"),
            (9, "VariantClear"),
            (10, "VariantCopy"),
        ] {
            let address = super::super::resolve("OLEAUT32.dll", Symbol::Ordinal(n)).unwrap();
            assert_eq!(Ok(address), resolve(Symbol::Name(name)));
        }
        assert_eq!(resolve(Symbol::Ordinal(3)), Err(Missing::Export));
    }
    #[test]
    fn counted_strings() {
        unsafe {
            assert!(from_z(ptr::null()).is_null());
            assert!(from_units(ptr::null(), u32::MAX).is_null());
            free(ptr::null_mut());
            assert_eq!(length(ptr::null()), 0);
            let input = [0, 0xd83d, 0xde00];
            let empty = from_z(input.as_ptr());
            assert!(!empty.is_null());
            assert_eq!(length(empty), 0);
            free(empty);
            let s = from_units(input.as_ptr(), 3);
            assert_eq!(length(s), 3);
            assert_eq!(*s.cast::<u32>().sub(1), 6);
            assert_eq!(core::slice::from_raw_parts(s, 4), &[0, 0xd83d, 0xde00, 0]);
            free(s);
        }
    }
    #[test]
    fn variant_lifetime() {
        assert_eq!(core::mem::size_of::<Variant>(), 24);
        assert_eq!(core::mem::offset_of!(Variant, data), 8);
        unsafe {
            let mut a: Variant = core::mem::zeroed();
            let mut b: Variant = core::mem::zeroed();
            for _ in 0..128 {
                let s = from_units([1, 0, 2].as_ptr(), 3);
                a.vt = BSTR;
                a.data.as_mut_ptr().cast::<*mut u16>().write(s);
                let p = ptr::addr_of_mut!(a);
                assert_eq!(copy(p, p), 0);
                assert_eq!(copy(&mut b, p), 0);
                let t = b.data.as_ptr().cast::<*mut u16>().read();
                assert_ne!(s, t);
                assert_eq!(clear(p), 0);
                assert_eq!(length(t), 3);
                assert_eq!(*t.add(2), 2);
            }
            assert_eq!(clear(&mut b), 0);
            assert_eq!(clear(&mut b), 0);
            a.vt = 0x2008;
            assert_eq!(clear(&mut a), BAD_TYPE);
            assert_eq!(copy(&mut b, &a), BAD_TYPE);
            assert_eq!(b.vt, 0);
            assert_eq!(clear(ptr::null_mut()), INVALID);
        }
    }
}
