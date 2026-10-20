pub(crate) fn eq_ignore_case(url: &[u8], index: usize, c: char) -> bool {
    let a = unsafe { (*url.get_unchecked(index)) as char };
    a.eq_ignore_ascii_case(&c)
}
