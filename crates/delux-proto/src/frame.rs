/// Output report ID used by the 8K receiver (`1d57:fa65`).
pub const OUTPUT_REPORT_ID: u8 = 0x04;

/// 16-bit sum of the bytes, which the protocol stores big-endian.
pub fn checksum16(bytes: &[u8]) -> u16 {
    bytes
        .iter()
        .fold(0u16, |acc, &b| acc.wrapping_add(u16::from(b)))
}

/// Envelope of the 8K receiver: `04, N+5, 00, <inner packet>, sum_hi, sum_lo`,
/// zero-padded up to `total_len` bytes.
///
/// The plain 2.4G receiver (`fa60`) uses no envelope: the inner packet goes
/// out directly as a feature report, with the command byte as its ID.
///
/// # Panics
/// If the packet does not fit in a single frame (only command `0x09`, macro,
/// does not, and it is not supported yet).
pub fn wrap_output_report(inner: &[u8], total_len: usize) -> Vec<u8> {
    let n = inner.len();
    assert!(
        n + 5 <= total_len && n + 5 <= 0xFF,
        "packet too large for a single frame"
    );
    let mut out = Vec::with_capacity(total_len);
    out.push(OUTPUT_REPORT_ID);
    out.push((n + 5) as u8);
    out.push(0x00);
    out.extend_from_slice(inner);
    let sum = checksum16(&out);
    out.extend_from_slice(&sum.to_be_bytes());
    out.resize(total_len, 0);
    out
}
