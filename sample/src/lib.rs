/// Deliberately buggy: trusts the length byte.
pub fn parse(buf: &[u8]) -> &[u8] {
    let n = buf[0] as usize;
    &buf[1..1 + n]
}
