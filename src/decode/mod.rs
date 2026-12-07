//! Pure signal decoding: bit extraction and scaling. No Polars types here.
//!
//! Bit numbering follows the DBC format: bit `n` is bit `n % 8` of byte `n / 8`,
//! where bit 0 is the least significant bit of the byte.

/// Byte order of a signal, as written in a DBC `SG_` line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ByteOrder {
    /// `@1`, little-endian. The start bit is the signal's least significant bit.
    Intel,
    /// `@0`, big-endian. The start bit is the signal's most significant bit.
    Motorola,
}

/// Raw integer value of a signal before scaling. Exact for every length up to 64 bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Raw {
    Unsigned(u64),
    Signed(i64),
}

/// Reads the raw value of one signal from `payload`.
///
/// `start_bit` and `length` (in bits) are as written in the DBC. Returns `None` if the payload is
/// too short to hold every bit of the signal, or if `length` is outside 1..=64.
///
/// The bytes the signal spans (at most 9) are read as one integer, then shifted and masked:
/// little-endian for Intel, big-endian for Motorola, where bit 0 of a byte is followed by bit 7
/// of the next byte.
pub fn extract_raw(
    payload: &[u8],
    start_bit: u16,
    length: u8,
    order: ByteOrder,
    signed: bool,
) -> Option<Raw> {
    if !(1..=64).contains(&length) {
        return None;
    }
    let start = usize::from(start_bit);
    let length_bits = usize::from(length);
    let first_byte = start / 8;
    let bits = match order {
        ByteOrder::Intel => {
            // Bits start..start+length, counted LSB first through the bytes.
            let last_byte = (start + length_bits - 1) / 8;
            let mut window: u128 = 0;
            for (i, byte) in payload.get(first_byte..=last_byte)?.iter().enumerate() {
                window |= u128::from(*byte) << (8 * i);
            }
            window >> (start % 8)
        }
        ByteOrder::Motorola => {
            // Counted MSB first through the bytes, the start bit sits at position 7 - start % 8 of
            // its byte; the signal takes the next `length` positions.
            let msb = first_byte * 8 + 7 - start % 8;
            let last_byte = (msb + length_bits - 1) / 8;
            let mut window: u128 = 0;
            for byte in payload.get(first_byte..=last_byte)? {
                window = (window << 8) | u128::from(*byte);
            }
            let window_bits = 8 * (last_byte - first_byte + 1);
            window >> (window_bits - (7 - start % 8) - length_bits)
        }
    };
    // Truncating to u64 keeps the low 64 bits; the mask keeps the signal's `length` bits.
    let bits = (bits as u64) & (u64::MAX >> (64 - length_bits));
    if !signed {
        return Some(Raw::Unsigned(bits));
    }
    // Two's complement: move the sign bit to bit 63, reinterpret as i64, shift back arithmetically.
    let unused = 64 - u32::from(length);
    Some(Raw::Signed(((bits << unused) as i64) >> unused))
}

/// Physical value `raw * factor + offset` as Float64 (two roundings, like cantools).
/// The raw value is first rounded to the nearest Float64, so it is exact only up to 2^53.
pub fn physical(raw: Raw, factor: f64, offset: f64) -> f64 {
    let value = match raw {
        Raw::Unsigned(v) => v as f64,
        Raw::Signed(v) => v as f64,
    };
    value * factor + offset
}

/// Whether a frame is the message with bare ID `id` and `extended` flag.
///
/// `can_id` follows SocketCAN (`linux/can.h`): bit 31 marks an extended frame and is stripped before
/// matching; a frame with bit 30 (RTR) or bit 29 (error frame) never matches. With `is_extended`,
/// the frame's extended flag must equal `extended` too, and a `can_id` with bit 31 set while
/// `is_extended` is false is an error.
pub fn frame_matches(
    can_id: u32,
    is_extended: Option<bool>,
    id: u32,
    extended: bool,
) -> Result<bool, String> {
    if can_id & 0x6000_0000 != 0 {
        return Ok(false);
    }
    let flagged = can_id & 0x8000_0000 != 0;
    if flagged && is_extended == Some(false) {
        return Err(format!(
            "id {can_id:#X} has the extended flag (bit 31) set but is_extended is false"
        ));
    }
    let kind_matches = is_extended.is_none_or(|is_extended| is_extended == extended);
    Ok(can_id & 0x1FFF_FFFF == id && kind_matches)
}

#[cfg(test)]
mod tests {
    use super::ByteOrder::{Intel, Motorola};
    use super::Raw::{Signed, Unsigned};
    use super::*;

    // ---- Intel (@1): start bit is the LSB, bits go up through each byte, then into the next byte.

    #[test]
    fn intel_signal_in_two_whole_bytes_reads_low_byte_first() {
        // 0|16@1+: bits 0..15. Byte 0 (0x34) is the low byte, byte 1 (0x12) the high byte.
        // 0x12 * 256 + 0x34 = 4608 + 52 = 4660 = 0x1234
        let raw = extract_raw(&[0x34, 0x12], 0, 16, Intel, false);
        assert_eq!(raw, Some(Unsigned(0x1234)));
    }

    #[test]
    fn intel_signal_crossing_byte_boundary_takes_high_bits_from_next_byte() {
        // 4|8@1+: bits 4..11. Bits 4..7 of byte 0: 0x34 >> 4 = 0x3 (low nibble).
        // Bits 8..11 = bits 0..3 of byte 1: 0x12 & 0x0F = 0x2 (high nibble).
        // 0x2 << 4 | 0x3 = 0x23 = 35
        let raw = extract_raw(&[0x34, 0x12], 4, 8, Intel, false);
        assert_eq!(raw, Some(Unsigned(35)));
    }

    #[test]
    fn intel_signal_spanning_three_bytes_takes_top_nibble_from_third_byte() {
        // 36|16@1+: bits 36..51.
        // Bits 36..39 = bits 4..7 of byte 4: 0x40 >> 4 = 0x4      -> value bits 0..3
        // Bits 40..47 = byte 5: 0x23                              -> value bits 4..11
        // Bits 48..51 = bits 0..3 of byte 6: 0x0B & 0x0F = 0xB    -> value bits 12..15
        // 0xB << 12 | 0x23 << 4 | 0x4 = 0xB000 + 0x230 + 0x4 = 0xB234 = 45620
        let payload = [0x00, 0x00, 0x00, 0x00, 0x40, 0x23, 0x0B, 0x00];
        let raw = extract_raw(&payload, 36, 16, Intel, false);
        assert_eq!(raw, Some(Unsigned(45620)));
    }

    #[test]
    fn intel_length_1_at_start_bit_7_reads_top_bit_of_byte_0() {
        // 7|1@1+: bit 7 of byte 0. 0x80 = 0b1000_0000 -> bit 7 = 1
        let raw = extract_raw(&[0x80], 7, 1, Intel, false);
        assert_eq!(raw, Some(Unsigned(1)));
    }

    #[test]
    fn intel_length_1_at_start_bit_63_reads_top_bit_of_byte_7() {
        // 63|1@1+: bit 63 = bit 63 % 8 = 7 of byte 63 / 8 = 7. Byte 7 = 0x80 -> bit 7 = 1
        let payload = [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x80];
        let raw = extract_raw(&payload, 63, 1, Intel, false);
        assert_eq!(raw, Some(Unsigned(1)));
    }

    #[test]
    fn intel_length_64_reads_byte_0_as_lowest_byte() {
        // 0|64@1+: byte i holds value bits 8i..8i+7, so the value is the bytes in reverse order.
        // bytes 01 23 45 67 89 AB CD EF -> 0xEFCDAB8967452301
        let payload = [0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF];
        let raw = extract_raw(&payload, 0, 64, Intel, false);
        assert_eq!(raw, Some(Unsigned(0xEFCD_AB89_6745_2301)));
    }

    #[test]
    fn intel_unsigned_length_64_all_ones_is_u64_max() {
        // 0|64@1+: all 64 bits set -> 2^64 - 1 = u64::MAX
        let raw = extract_raw(&[0xFF; 8], 0, 64, Intel, false);
        assert_eq!(raw, Some(Unsigned(u64::MAX)));
    }

    #[test]
    fn intel_signed_8_bit_with_only_top_bit_set_is_minus_128() {
        // 0|8@1-: raw 0x80 = 128 >= 2^7, so negative: 128 - 2^8 = 128 - 256 = -128
        let raw = extract_raw(&[0x80], 0, 8, Intel, true);
        assert_eq!(raw, Some(Signed(-128)));
    }

    #[test]
    fn intel_signed_8_bit_with_all_but_top_bit_set_is_127() {
        // 0|8@1-: raw 0x7F = 127 < 2^7, so positive: 127
        let raw = extract_raw(&[0x7F], 0, 8, Intel, true);
        assert_eq!(raw, Some(Signed(127)));
    }

    #[test]
    fn intel_signed_12_bit_crossing_byte_boundary_with_only_top_bit_set_is_minus_2048() {
        // 4|12@1-: bits 4..7 of byte 0: 0x00 >> 4 = 0x0 (value bits 0..3);
        // byte 1 = 0x80 (value bits 4..11) -> 0x80 << 4 | 0x0 = 0x800 = 2048.
        // 2048 >= 2^11, so negative: 2048 - 2^12 = 2048 - 4096 = -2048
        let raw = extract_raw(&[0x00, 0x80], 4, 12, Intel, true);
        assert_eq!(raw, Some(Signed(-2048)));
    }

    #[test]
    fn intel_signed_12_bit_crossing_byte_boundary_with_all_but_top_bit_set_is_2047() {
        // 4|12@1-: bits 4..7 of byte 0: 0xF0 >> 4 = 0xF; byte 1 = 0x7F
        // -> 0x7F << 4 | 0xF = 0x7F0 + 0xF = 0x7FF = 2047 < 2^11, so positive: 2047
        let raw = extract_raw(&[0xF0, 0x7F], 4, 12, Intel, true);
        assert_eq!(raw, Some(Signed(2047)));
    }

    #[test]
    fn intel_signed_64_bit_with_only_top_bit_set_is_i64_min() {
        // 0|64@1-: byte 7 = 0x80 is the top byte -> raw 0x8000_0000_0000_0000 = 2^63.
        // 2^63 >= 2^63, so negative: 2^63 - 2^64 = -2^63 = i64::MIN
        let payload = [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x80];
        let raw = extract_raw(&payload, 0, 64, Intel, true);
        assert_eq!(raw, Some(Signed(i64::MIN)));
    }

    #[test]
    fn intel_signed_64_bit_with_all_but_top_bit_set_is_i64_max() {
        // 0|64@1-: byte 7 = 0x7F, rest 0xFF -> raw 0x7FFF_FFFF_FFFF_FFFF = 2^63 - 1 = i64::MAX
        let payload = [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x7F];
        let raw = extract_raw(&payload, 0, 64, Intel, true);
        assert_eq!(raw, Some(Signed(i64::MAX)));
    }

    #[test]
    fn intel_signed_length_1_with_bit_set_is_minus_1() {
        // 0|1@1-: bit 0 of byte 0. 0x01 -> raw 1.
        // 1 >= 2^0, so negative: 1 - 2^1 = 1 - 2 = -1
        let raw = extract_raw(&[0x01], 0, 1, Intel, true);
        assert_eq!(raw, Some(Signed(-1)));
    }

    // ---- Motorola (@0): start bit is the MSB, bits go down through each byte, then continue at
    // ---- bit 7 of the next byte (bit n with n % 8 == 0 is followed by bit n + 15).

    #[test]
    fn motorola_signal_in_two_whole_bytes_reads_high_byte_first() {
        // 7|16@0+: bits 7..0 of byte 0 (0x12) are the high byte, then bits 15..8 = byte 1 (0x34).
        // 0x12 * 256 + 0x34 = 4608 + 52 = 4660 = 0x1234
        let raw = extract_raw(&[0x12, 0x34], 7, 16, Motorola, false);
        assert_eq!(raw, Some(Unsigned(0x1234)));
    }

    #[test]
    fn motorola_signal_crossing_byte_boundary_reads_msb_first() {
        // 3|8@0+: bits 3..0 of byte 0: 0x0A & 0x0F = 0xA (high nibble);
        // then bits 15..12 = bits 7..4 of byte 1: 0xB0 >> 4 = 0xB (low nibble).
        // 0xA << 4 | 0xB = 0xAB = 171
        let raw = extract_raw(&[0x0A, 0xB0], 3, 8, Motorola, false);
        assert_eq!(raw, Some(Unsigned(171)));
    }

    #[test]
    fn motorola_signal_spanning_three_bytes_takes_bottom_nibble_from_third_byte() {
        // 3|16@0+: bits 3..0 of byte 0: 0x0A & 0x0F = 0xA      -> value bits 15..12
        // bits 15..8 = byte 1: 0xBC                            -> value bits 11..4
        // bits 23..20 = bits 7..4 of byte 2: 0xD0 >> 4 = 0xD   -> value bits 3..0
        // 0xA << 12 | 0xBC << 4 | 0xD = 0xA000 + 0xBC0 + 0xD = 0xABCD = 43981
        let payload = [0x0A, 0xBC, 0xD0, 0x00, 0x00, 0x00, 0x00, 0x00];
        let raw = extract_raw(&payload, 3, 16, Motorola, false);
        assert_eq!(raw, Some(Unsigned(43981)));
    }

    #[test]
    fn motorola_signal_from_start_bit_0_continues_at_bit_7_of_next_byte() {
        // 0|2@0+: MSB = bit 0 of byte 0 (0x01 -> 1); next bit is 0 + 15 = bit 15
        // = bit 7 of byte 1 (0x80 -> 1). 0b11 = 3
        let raw = extract_raw(&[0x01, 0x80], 0, 2, Motorola, false);
        assert_eq!(raw, Some(Unsigned(3)));
    }

    #[test]
    fn motorola_length_1_at_start_bit_0_reads_bottom_bit_of_byte_0() {
        // 0|1@0+: bit 0 of byte 0. 0x01 -> 1
        let raw = extract_raw(&[0x01], 0, 1, Motorola, false);
        assert_eq!(raw, Some(Unsigned(1)));
    }

    #[test]
    fn motorola_length_1_at_start_bit_7_reads_top_bit_of_byte_0() {
        // 7|1@0+: bit 7 of byte 0. 0x80 = 0b1000_0000 -> 1
        let raw = extract_raw(&[0x80], 7, 1, Motorola, false);
        assert_eq!(raw, Some(Unsigned(1)));
    }

    #[test]
    fn motorola_length_1_at_start_bit_63_reads_top_bit_of_byte_7() {
        // 63|1@0+: bit 63 % 8 = 7 of byte 63 / 8 = 7. Byte 7 = 0x80 -> 1
        let payload = [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x80];
        let raw = extract_raw(&payload, 63, 1, Motorola, false);
        assert_eq!(raw, Some(Unsigned(1)));
    }

    #[test]
    fn motorola_length_64_reads_byte_0_as_highest_byte() {
        // 7|64@0+: walks bytes 0..7, each MSB first, so the value is the bytes in order.
        // bytes 01 23 45 67 89 AB CD EF -> 0x0123456789ABCDEF
        let payload = [0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF];
        let raw = extract_raw(&payload, 7, 64, Motorola, false);
        assert_eq!(raw, Some(Unsigned(0x0123_4567_89AB_CDEF)));
    }

    #[test]
    fn motorola_signed_16_bit_with_only_top_bit_set_is_minus_32768() {
        // 7|16@0-: raw 0x8000 = 32768 >= 2^15, so negative: 32768 - 2^16 = 32768 - 65536 = -32768
        let raw = extract_raw(&[0x80, 0x00], 7, 16, Motorola, true);
        assert_eq!(raw, Some(Signed(-32768)));
    }

    #[test]
    fn motorola_signed_16_bit_with_all_but_top_bit_set_is_32767() {
        // 7|16@0-: raw 0x7FFF = 32767 < 2^15, so positive: 32767
        let raw = extract_raw(&[0x7F, 0xFF], 7, 16, Motorola, true);
        assert_eq!(raw, Some(Signed(32767)));
    }

    #[test]
    fn motorola_signed_64_bit_with_only_top_bit_set_is_i64_min() {
        // 7|64@0-: byte 0 = 0x80 is the top byte -> raw 0x8000_0000_0000_0000 = 2^63.
        // 2^63 >= 2^63, so negative: 2^63 - 2^64 = -2^63 = i64::MIN
        let payload = [0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        let raw = extract_raw(&payload, 7, 64, Motorola, true);
        assert_eq!(raw, Some(Signed(i64::MIN)));
    }

    #[test]
    fn motorola_signed_64_bit_with_all_but_top_bit_set_is_i64_max() {
        // 7|64@0-: byte 0 = 0x7F, rest 0xFF -> raw 0x7FFF_FFFF_FFFF_FFFF = 2^63 - 1 = i64::MAX
        let payload = [0x7F, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];
        let raw = extract_raw(&payload, 7, 64, Motorola, true);
        assert_eq!(raw, Some(Signed(i64::MAX)));
    }

    #[test]
    fn motorola_signed_length_1_with_bit_set_is_minus_1() {
        // 7|1@0-: bit 7 of byte 0. 0x80 = 0b1000_0000 -> raw 1.
        // 1 >= 2^0, so negative: 1 - 2^1 = 1 - 2 = -1
        let raw = extract_raw(&[0x80], 7, 1, Motorola, true);
        assert_eq!(raw, Some(Signed(-1)));
    }

    // ---- None: payload too short, or a length outside 1..=64.

    #[test]
    fn intel_signal_entirely_past_payload_end_is_none() {
        // 8|8@1+: needs byte 8 / 8 = 1; the payload has only byte 0.
        assert_eq!(extract_raw(&[0xFF], 8, 8, Intel, false), None);
    }

    #[test]
    fn intel_signal_partly_past_payload_end_is_none() {
        // 0|16@1+: needs bytes 0 and 1; the payload has only byte 0.
        assert_eq!(extract_raw(&[0xFF], 0, 16, Intel, false), None);
    }

    #[test]
    fn motorola_signal_partly_past_payload_end_is_none() {
        // 7|16@0+: bits 7..0 of byte 0, then bits 15..8 of byte 1; the payload has only byte 0.
        assert_eq!(extract_raw(&[0xFF], 7, 16, Motorola, false), None);
    }

    #[test]
    fn empty_payload_is_none() {
        // 0|1@1+: needs byte 0; the payload is empty.
        assert_eq!(extract_raw(&[], 0, 1, Intel, false), None);
    }

    #[test]
    fn motorola_signal_running_past_byte_7_is_none() {
        // 56|8@0+: MSB = bit 0 of byte 7; the next bit is 56 + 15 = 71, in byte 71 / 8 = 8,
        // which an 8-byte payload does not have.
        assert_eq!(extract_raw(&[0xFF; 8], 56, 8, Motorola, false), None);
    }

    #[test]
    fn length_0_is_none() {
        assert_eq!(extract_raw(&[0xFF; 8], 0, 0, Intel, false), None);
    }

    #[test]
    fn length_65_is_none() {
        assert_eq!(extract_raw(&[0xFF; 9], 0, 65, Intel, false), None);
    }

    // ---- physical = raw * factor + offset

    #[test]
    fn physical_applies_factor_then_offset() {
        // 100 * 0.5 + (-40) = 50 - 40 = 10.0 (all exact in binary)
        assert_eq!(physical(Unsigned(100), 0.5, -40.0), 10.0);
    }

    #[test]
    fn physical_keeps_sign_of_signed_raw() {
        // -128 * 0.25 + 0 = -32.0 (exact in binary)
        assert_eq!(physical(Signed(-128), 0.25, 0.0), -32.0);
    }

    #[test]
    fn physical_of_u64_max_rounds_to_nearest_float() {
        // u64::MAX = 2^64 - 1 needs 64 significant bits; Float64 has 53, so it rounds to 2^64.
        // 2^64 * 1 + 0 = 2^64 = 18446744073709551616.0
        assert_eq!(physical(Unsigned(u64::MAX), 1.0, 0.0), 2f64.powi(64));
    }

    // ---- frame_matches(can_id, is_extended, id, extended)

    #[test]
    fn bare_id_matches_message_with_that_id() {
        // 0x1A0 standard frame, message 0x1A0 standard
        assert_eq!(frame_matches(0x1A0, None, 0x1A0, false), Ok(true));
    }

    #[test]
    fn other_id_does_not_match() {
        assert_eq!(frame_matches(0x1A1, None, 0x1A0, false), Ok(false));
    }

    #[test]
    fn extended_flag_is_stripped_before_matching() {
        // 0x98FEF100 = 0x80000000 | 0x18FEF100
        assert_eq!(
            frame_matches(0x98FE_F100, None, 0x18FE_F100, true),
            Ok(true)
        );
    }

    #[test]
    fn rtr_and_error_frames_never_match() {
        // 0x40000000 RTR, 0x20000000 error frame, 0xC0000000 extended RTR; each | 0x1A0
        for can_id in [0x4000_01A0, 0x2000_01A0, 0xC000_01A0] {
            assert_eq!(
                frame_matches(can_id, None, 0x1A0, false),
                Ok(false),
                "{can_id:#X}"
            );
            assert_eq!(
                frame_matches(can_id, Some(false), 0x1A0, false),
                Ok(false),
                "{can_id:#X}"
            );
        }
    }

    #[test]
    fn with_is_extended_the_frame_kind_must_match_too() {
        // Standard message 0x4F: a standard frame 0x4F matches, an extended frame 0x4F does not.
        assert_eq!(frame_matches(0x4F, Some(false), 0x4F, false), Ok(true));
        assert_eq!(frame_matches(0x4F, Some(true), 0x4F, false), Ok(false));
        assert_eq!(frame_matches(0x8000_004F, Some(true), 0x4F, true), Ok(true));
    }

    #[test]
    fn extended_flag_with_is_extended_false_is_an_error() {
        assert_eq!(
            frame_matches(0x8000_004F, Some(false), 0x4F, false),
            Err(
                "id 0x8000004F has the extended flag (bit 31) set but is_extended is false"
                    .to_string()
            )
        );
    }

    // ---- extract_raw equals a plain bit-by-bit walk

    /// The Phase 3 implementation: reads one bit at a time (reference for the test below).
    fn extract_raw_bit_by_bit(
        payload: &[u8],
        start_bit: u16,
        length: u8,
        order: ByteOrder,
        signed: bool,
    ) -> Option<Raw> {
        if !(1..=64).contains(&length) {
            return None;
        }
        let mut bits: u64 = 0;
        let mut pos = usize::from(start_bit);
        for i in 0..length {
            let byte = payload.get(pos / 8)?;
            let bit = u64::from((byte >> (pos % 8)) & 1);
            match order {
                Intel => {
                    bits |= bit << i;
                    pos += 1;
                }
                Motorola => {
                    bits = (bits << 1) | bit;
                    if pos % 8 == 0 {
                        pos += 15;
                    } else {
                        pos -= 1;
                    }
                }
            }
        }
        if !signed {
            return Some(Unsigned(bits));
        }
        let unused = 64 - u32::from(length);
        Some(Signed(((bits << unused) as i64) >> unused))
    }

    #[test]
    fn extract_raw_equals_bit_by_bit_walk_for_every_layout() {
        // xorshift64: fixed pseudo-random payloads of every length 0..=10.
        let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut payloads = vec![
            vec![0xFF; 10],
            vec![0x00; 10],
            vec![0x80; 10],
            vec![0x01; 10],
        ];
        for len in 0..=10 {
            for _ in 0..4 {
                let payload = (0..len)
                    .map(|_| {
                        state ^= state << 13;
                        state ^= state >> 7;
                        state ^= state << 17;
                        state as u8
                    })
                    .collect();
                payloads.push(payload);
            }
        }
        for payload in &payloads {
            for start in 0..=80u16 {
                for length in 0..=65u8 {
                    for order in [Intel, Motorola] {
                        for signed in [false, true] {
                            assert_eq!(
                                extract_raw(payload, start, length, order, signed),
                                extract_raw_bit_by_bit(payload, start, length, order, signed),
                                "{payload:02X?} start {start} length {length} {order:?} signed {signed}"
                            );
                        }
                    }
                }
            }
        }
    }
}
