//! Space for the initial System V stack, including the red zone.
//! The caller maps whole pages before copying into the unpublished VM.
pub(crate) fn seed_pages(
    argv: &[&[u8]],
    envp: &[&[u8]],
    aux_pairs: usize,
    execfn: Option<&[u8]>,
    capacity: usize,
) -> Option<usize> {
    let strings = argv
        .iter()
        .chain(envp)
        .copied()
        .chain(execfn)
        .try_fold(16usize, |n, s| n.checked_add(s.len())?.checked_add(1))?;
    // argc, two terminators, AT_RANDOM and AT_NULL, plus optional AT_EXECFN.
    let pairs = aux_pairs.checked_add(2 + usize::from(aux_pairs != 0))?;
    let words = argv
        .len()
        .checked_add(envp.len())?
        .checked_add(3)?
        .checked_add(pairs.checked_mul(2)?)?;
    let bytes = (strings.checked_add(7)? & !7)
        .checked_add(words.checked_mul(8)?)?
        .checked_add(15)?
        & !15;
    let pages = bytes.checked_add(128)?.div_ceil(4096).max(4);
    (pages <= capacity / 4096).then_some(pages)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_linux_auxiliary_pairs_and_path_across_seed_boundary() {
        let args: &[&[u8]] = &[&[1; 15960]];
        assert_eq!(seed_pages(args, &[], 0, None, 32768), Some(4));
        assert_eq!(seed_pages(args, &[], 11, None, 32768), Some(4));
        assert_eq!(seed_pages(args, &[], 11, Some(&[2; 32]), 32768), Some(5));
        assert_eq!(seed_pages(args, &[], 11, Some(&[2; 32]), 16384), None);
    }

    #[test]
    fn checks_environment_table_and_arithmetic() {
        assert_eq!(seed_pages(&[], &[&[] as &[u8]; 2048], 0, None, 32768), Some(5));
        assert_eq!(seed_pages(&[], &[], usize::MAX, None, 32768), None);
    }
}
