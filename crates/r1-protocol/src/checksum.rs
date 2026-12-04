use crate::error::ProtocolError;

/// Compute the 16-bit unsigned byte sum used across Attack Shark R1 feature reports.
#[must_use]
pub fn sum_u16(bytes: &[u8]) -> u16 {
    bytes
        .iter()
        .fold(0u16, |acc, &b| acc.wrapping_add(u16::from(b)))
}

/// Write the 16-bit big-endian sum of `buf[start..csum_off]` into `buf[csum_off..csum_off + 2]`.
pub fn write_be16_checksum(buf: &mut [u8], start: usize, csum_off: usize) {
    let sum = sum_u16(&buf[start..csum_off]);
    let be = sum.to_be_bytes();
    buf[csum_off] = be[0];
    buf[csum_off + 1] = be[1];
}

/// Verify the 16-bit big-endian sum of `buf[start..csum_off]` matches `buf[csum_off..csum_off + 2]`.
pub fn verify_be16_checksum(
    report_id: u8,
    buf: &[u8],
    start: usize,
    csum_off: usize,
) -> Result<(), ProtocolError> {
    if buf.len() < csum_off + 2 {
        return Err(ProtocolError::PacketTooShort {
            report_id,
            expected: csum_off + 2,
            got: buf.len(),
        });
    }
    let expected = sum_u16(&buf[start..csum_off]);
    let got = u16::from_be_bytes([buf[csum_off], buf[csum_off + 1]]);
    if expected != got {
        return Err(ProtocolError::ChecksumMismatch {
            report_id,
            expected,
            got,
        });
    }
    Ok(())
}
