//! DBC loading, caching, and checking the requested message. No Polars types here.
//!
//! Errors are plain strings that say what to fix and name the file, message, signal and CAN ID.

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::SystemTime;

use can_dbc::{Dbc, MessageId, MultiplexIndicator, SignalExtendedValueType, ValueType};

use crate::decode::{ByteOrder, extract_raw};

/// One signal of the requested message, ready for `extract_raw` and `physical`.
#[derive(Debug, PartialEq)]
pub struct Signal {
    pub name: String,
    pub start_bit: u16,
    pub length: u8,
    pub order: ByteOrder,
    pub signed: bool,
    pub factor: f64,
    pub offset: f64,
}

/// The requested message, checked for decoding. `id` is the bare 11- or 29-bit CAN ID.
#[derive(Debug, PartialEq)]
pub struct Message {
    pub name: String,
    pub id: u32,
    pub extended: bool,
    pub signals: Vec<Signal>,
}

/// A parsed DBC file: can-dbc's AST plus each `BO_` line's (name, raw ID), since can-dbc
/// truncates unflagged IDs to 16 bits (D-014).
struct Parsed {
    dbc: Dbc,
    raw_ids: Vec<(String, u32)>,
}

struct CacheEntry {
    mtime: SystemTime,
    size: u64,
    parsed: Arc<Parsed>,
}

static CACHE: LazyLock<Mutex<HashMap<PathBuf, CacheEntry>>> = LazyLock::new(Mutex::default);

/// Loads the DBC at `path` (parsed once per process, D-022) and checks message `name` for decoding.
pub fn message(path: &Path, name: &str, has_is_extended: bool) -> Result<Message, String> {
    let parsed = load(path)?;
    find_message(&parsed, path, name, has_is_extended)
}

/// Returns the cached parse of `path`, parsing again if its mtime or size changed.
fn load(path: &Path) -> Result<Arc<Parsed>, String> {
    let read_error = |e: std::io::Error| format!("could not read DBC file {}: {e}", path.display());
    // Stat before reading: if the file changes in between, the next call sees a new mtime or size.
    let meta = std::fs::metadata(path).map_err(read_error)?;
    let mtime = meta.modified().map_err(read_error)?;
    let size = meta.len();
    // Held through the parse on purpose, so one file is never parsed twice at once. Entries are
    // replaced whole, so a poisoned lock still guards a consistent map.
    let mut cache = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(entry) = cache.get(path)
        && entry.mtime == mtime
        && entry.size == size
    {
        return Ok(Arc::clone(&entry.parsed));
    }
    let bytes = std::fs::read(path).map_err(read_error)?;
    let parsed = Parsed::from_bytes(&bytes)
        .map_err(|e| format!("could not parse {}: {e}", path.display()))?;
    let parsed = Arc::new(parsed);
    let entry = CacheEntry {
        mtime,
        size,
        parsed: Arc::clone(&parsed),
    };
    cache.insert(path.to_path_buf(), entry);
    Ok(parsed)
}

impl Parsed {
    /// Parses DBC file bytes: UTF-8 (a leading BOM is skipped), else cp1252 like cantools.
    fn from_bytes(bytes: &[u8]) -> Result<Parsed, String> {
        let text = match std::str::from_utf8(bytes) {
            Ok(text) => Cow::Borrowed(text.strip_prefix('\u{feff}').unwrap_or(text)),
            Err(_) => {
                can_dbc::decode_cp1252(bytes).ok_or("the file is neither UTF-8 nor cp1252")?
            }
        };
        let dbc = Dbc::try_from(text.as_ref()).map_err(|e| format!("can-dbc failed: {e}"))?;
        // Keep only `BO_` lines can-dbc also read as messages: a line inside a multi-line comment
        // can look like one. can-dbc's own conversion maps the raw ID to its (truncated) MessageId.
        let raw_ids = raw_bo_ids(&text)
            .into_iter()
            .filter(|(name, raw)| {
                let id = MessageId::try_from(*raw).ok();
                dbc.messages
                    .iter()
                    .any(|m| &m.name == name && Some(m.id) == id)
            })
            .collect();
        Ok(Parsed { dbc, raw_ids })
    }
}

/// Every `BO_ <id> <name>:` line as (name, raw 32-bit ID), in file order.
fn raw_bo_ids(text: &str) -> Vec<(String, u32)> {
    let mut ids = Vec::new();
    for line in text.lines() {
        let mut tokens = line.split_whitespace();
        if tokens.next() != Some("BO_") {
            continue;
        }
        let id = tokens.next().and_then(|token| token.parse().ok());
        // The name may be followed directly by its ':' ("ABS:") or by whitespace ("ABS :").
        let name = tokens
            .next()
            .map(|token| token.split(':').next().unwrap_or(token));
        if let (Some(id), Some(name)) = (id, name) {
            ids.push((name.to_string(), id));
        }
    }
    ids
}

/// Splits a raw DBC `BO_` ID into (bare ID, extended). `None` if bit 30 or 29 is set: not a CAN
/// frame (e.g. `VECTOR__INDEPENDENT_SIG_MSG`). Bit 31 flags an extended ID; an unflagged ID above
/// 0x7FF cannot be standard, so it is extended too (D-015).
fn frame_id(raw: u32) -> Option<(u32, bool)> {
    if raw & 0x6000_0000 != 0 {
        return None;
    }
    let bare = raw & 0x1FFF_FFFF;
    Some((bare, raw & 0x8000_0000 != 0 || bare > 0x7FF))
}

/// Finds message `name` and checks every v0.1 restriction (SPEC "DBC loading and errors").
fn find_message(
    parsed: &Parsed,
    path: &Path,
    name: &str,
    has_is_extended: bool,
) -> Result<Message, String> {
    let raw_ids: Vec<u32> = parsed
        .raw_ids
        .iter()
        .filter(|(n, _)| n == name)
        .map(|(_, raw)| *raw)
        .collect();
    let raw = match raw_ids[..] {
        [] => return Err(format!("message '{name}' not found in {}", path.display())),
        [raw] => raw,
        _ => {
            let ids: Vec<String> = raw_ids.iter().map(|raw| format!("{raw:#X}")).collect();
            return Err(format!(
                "message '{name}' appears {} times in {} (IDs {}); message names must be unique",
                raw_ids.len(),
                path.display(),
                ids.join(", ")
            ));
        }
    };
    let (id, extended) = frame_id(raw).ok_or_else(|| {
        format!("message '{name}' has DBC ID {raw:#X} with bit 30 or 29 set; it is not a CAN frame")
    })?;
    let at = format!("message '{name}' ({id:#X})");
    let dbc_message = parsed
        .dbc
        .messages
        .iter()
        .find(|m| m.name == name)
        .ok_or_else(|| {
            format!(
                "{at}: can-dbc did not read its BO_ line in {}",
                path.display()
            )
        })?;
    let size = usize::try_from(dbc_message.size)
        .ok()
        .filter(|size| *size <= 8)
        .ok_or_else(|| {
            format!(
                "{at} is {} bytes long; CAN FD messages (> 8 bytes) are not supported",
                dbc_message.size
            )
        })?;
    if dbc_message.signals.is_empty() {
        return Err(format!("{at} has no signals"));
    }
    let kind = |extended: bool| if extended { "extended" } else { "standard" };
    if !has_is_extended
        && let Some((other, _)) = parsed
            .raw_ids
            .iter()
            .find(|(other, raw)| other != name && frame_id(*raw) == Some((id, !extended)))
    {
        return Err(format!(
            "message '{name}' ({id:#X}, {}) and message '{other}' ({id:#X}, {}) share ID {id:#X}; \
             pass is_extended to tell them apart",
            kind(extended),
            kind(!extended)
        ));
    }

    let mut signals = Vec::with_capacity(dbc_message.signals.len());
    for signal in &dbc_message.signals {
        let at = format!("signal '{}' in {at}", signal.name);
        if signals.iter().any(|s: &Signal| s.name == signal.name) {
            return Err(format!("{at} appears twice; signal names must be unique"));
        }
        if signal.multiplexer_indicator != MultiplexIndicator::Plain {
            return Err(format!(
                "{at} is multiplexed; multiplexed signals are not supported"
            ));
        }
        // can-dbc truncates IDs, so two messages can share a SIG_VALTYPE_ key: any float entry
        // rejects the signal (can-dbc's own lookup returns only the first entry).
        let is_float = parsed
            .dbc
            .signal_extended_value_type_list
            .iter()
            .any(|entry| {
                entry.message_id == dbc_message.id
                    && entry.signal_name == signal.name
                    && matches!(
                        entry.signal_extended_value_type,
                        SignalExtendedValueType::IEEEfloat32Bit
                            | SignalExtendedValueType::IEEEdouble64bit
                    )
            });
        if is_float {
            return Err(format!(
                "{at} is an IEEE float signal (SIG_VALTYPE_); float signals are not supported"
            ));
        }
        let length = u8::try_from(signal.size)
            .ok()
            .filter(|length| (1..=64).contains(length))
            .ok_or_else(|| {
                format!(
                    "{at} has length {}; supported lengths are 1–64",
                    signal.size
                )
            })?;
        let order = match signal.byte_order {
            can_dbc::ByteOrder::LittleEndian => ByteOrder::Intel,
            can_dbc::ByteOrder::BigEndian => ByteOrder::Motorola,
        };
        // A signal fits when extract_raw finds every one of its bits in a payload of the message's
        // length, so the check walks the bits exactly like decoding does.
        let start_bit = u16::try_from(signal.start_bit)
            .ok()
            .filter(|start| extract_raw(&[0; 8][..size], *start, length, order, false).is_some())
            .ok_or_else(|| {
                let article = if size == 8 { "an" } else { "a" };
                format!(
                    "{at} does not fit {article} {size}-byte payload: start bit {}, length {length}",
                    signal.start_bit
                )
            })?;
        signals.push(Signal {
            name: signal.name.clone(),
            start_bit,
            length,
            order,
            signed: matches!(signal.value_type, ValueType::Signed),
            factor: signal.factor,
            offset: signal.offset,
        });
    }
    Ok(Message {
        name: name.to_string(),
        id,
        extended,
        signals,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str = "VERSION \"\"\n\nNS_ :\n\nBS_:\n\nBU_: X\n\n";
    const ABS: &str = "BO_ 416 ABS: 8 X\n SG_ Speed : 0|16@1+ (1,0) [0|0] \"\" X\n";

    fn parse(body: &str) -> Parsed {
        Parsed::from_bytes(format!("{HEADER}{body}").as_bytes()).expect("test DBC parses")
    }

    fn check(body: &str, name: &str) -> Result<Message, String> {
        find_message(&parse(body), Path::new("t.dbc"), name, false)
    }

    fn check_err(body: &str, name: &str) -> String {
        check(body, name).expect_err("message should be rejected")
    }

    // ---- raw_bo_ids

    #[test]
    fn raw_bo_ids_reads_id_and_name_of_each_bo_line() {
        let text =
            "BO_ 416 ABS: 8 X\n SG_ S : 0|8@1+ (1,0) [0|0] \"\" X\n\nBO_ 2147483727 Ext : 8 X\n";
        let expected = vec![("ABS".to_string(), 416), ("Ext".to_string(), 2_147_483_727)];
        assert_eq!(raw_bo_ids(text), expected);
    }

    #[test]
    fn raw_bo_ids_ignores_bo_tx_bu_lines() {
        assert_eq!(raw_bo_ids("BO_TX_BU_ 416 : X,Y;\n"), vec![]);
    }

    #[test]
    fn raw_bo_ids_keeps_ids_that_can_dbc_truncates() {
        // opendbc vw_mqbevo.dbc: 401604687 = 0x17F0004F does not fit u16.
        let text = "BO_ 401604687 CAMERA_NEW_9: 8 XXX\n";
        assert_eq!(
            raw_bo_ids(text),
            vec![("CAMERA_NEW_9".to_string(), 401_604_687)]
        );
    }

    // ---- frame_id

    #[test]
    fn unflagged_id_up_to_0x7ff_is_standard() {
        assert_eq!(frame_id(0x7FF), Some((0x7FF, false)));
    }

    #[test]
    fn unflagged_id_above_0x7ff_is_extended() {
        // 401604687 = 0x17F0004F > 0x7FF
        assert_eq!(frame_id(401_604_687), Some((0x17F0_004F, true)));
    }

    #[test]
    fn flagged_id_is_extended_with_flag_stripped() {
        // 0x8000004F = 0x80000000 (extended flag) | 0x4F
        assert_eq!(frame_id(0x8000_004F), Some((0x4F, true)));
    }

    #[test]
    fn id_with_bit_30_or_29_is_not_a_frame() {
        // 0xC0000000 = VECTOR__INDEPENDENT_SIG_MSG (bits 31 + 30); 0x40000000 RTR; 0x20000000 ERR.
        assert_eq!(frame_id(0xC000_0000), None);
        assert_eq!(frame_id(0x4000_0001), None);
        assert_eq!(frame_id(0x2000_0001), None);
    }

    // ---- Parsed::from_bytes

    #[test]
    fn utf8_bom_is_skipped() {
        let bytes = [
            b"\xEF\xBB\xBF".as_slice(),
            HEADER.as_bytes(),
            ABS.as_bytes(),
        ]
        .concat();
        let parsed = Parsed::from_bytes(&bytes).expect("BOM file parses");
        assert_eq!(parsed.raw_ids, vec![("ABS".to_string(), 416)]);
    }

    #[test]
    fn cp1252_file_loads_with_its_characters() {
        // 0xB0 is '°' in cp1252 and is not valid UTF-8 on its own.
        let body = b"BO_ 416 ABS: 8 X\n SG_ T : 0|8@1+ (1,0) [0|0] \"\xB0C\" X\n";
        let bytes = [HEADER.as_bytes(), body.as_slice()].concat();
        let parsed = Parsed::from_bytes(&bytes).expect("cp1252 file parses");
        assert_eq!(parsed.dbc.messages[0].signals[0].unit, "°C");
    }

    #[test]
    fn bo_line_inside_a_comment_is_not_a_message() {
        // The comment's second line looks like a BO_ line for ABS with ID 5.
        let body = format!("{ABS}\nCM_ BO_ 416 \"first line\nBO_ 5 ABS: 8 X\nlast line\";\n");
        assert_eq!(parse(&body).raw_ids, vec![("ABS".to_string(), 416)]);
    }

    #[test]
    fn can_dbc_parse_error_says_can_dbc_failed() {
        let bytes = format!("{HEADER}BO_ not_a_number ABS: 8 X\n");
        let err = Parsed::from_bytes(bytes.as_bytes())
            .err()
            .expect("invalid DBC is rejected");
        assert!(err.starts_with("can-dbc failed: "), "{err}");
    }

    // ---- find_message

    #[test]
    fn valid_message_converts_every_signal() {
        let body = "BO_ 416 ABS: 8 X\n SG_ Speed : 0|16@1+ (0.01,-5) [0|0] \"\" X\n \
                    SG_ Temp : 23|8@0- (1,0) [0|0] \"\" X\n";
        let expected = Message {
            name: "ABS".to_string(),
            id: 0x1A0, // 416 = 0x1A0
            extended: false,
            signals: vec![
                Signal {
                    name: "Speed".to_string(),
                    start_bit: 0,
                    length: 16,
                    order: ByteOrder::Intel,
                    signed: false,
                    factor: 0.01,
                    offset: -5.0,
                },
                Signal {
                    name: "Temp".to_string(),
                    start_bit: 23,
                    length: 8,
                    order: ByteOrder::Motorola,
                    signed: true,
                    factor: 1.0,
                    offset: 0.0,
                },
            ],
        };
        assert_eq!(check(body, "ABS"), Ok(expected));
    }

    #[test]
    fn unknown_message_is_an_error() {
        assert_eq!(check_err(ABS, "Nope"), "message 'Nope' not found in t.dbc");
    }

    const DUPLICATE: &str = "BO_ 16 Twice: 8 X\n SG_ A : 0|8@1+ (1,0) [0|0] \"\" X\n\n\
                             BO_ 32 Twice: 8 X\n SG_ B : 0|8@1+ (1,0) [0|0] \"\" X\n\n\
                             BO_ 48 Once: 8 X\n SG_ C : 0|8@1+ (1,0) [0|0] \"\" X\n";

    #[test]
    fn duplicate_message_name_is_an_error_naming_both_ids() {
        // 16 = 0x10, 32 = 0x20
        assert_eq!(
            check_err(DUPLICATE, "Twice"),
            "message 'Twice' appears 2 times in t.dbc (IDs 0x10, 0x20); message names must be unique"
        );
    }

    #[test]
    fn other_message_loads_next_to_a_duplicate_name() {
        assert!(check(DUPLICATE, "Once").is_ok());
    }

    #[test]
    fn id_with_bit_30_or_29_is_an_error() {
        let body = "BO_ 3221225472 VECTOR__INDEPENDENT_SIG_MSG: 0 Vector__XXX\n \
                    SG_ Lost : 0|8@1+ (1,0) [0|0] \"\" X\n";
        assert_eq!(
            check_err(body, "VECTOR__INDEPENDENT_SIG_MSG"),
            "message 'VECTOR__INDEPENDENT_SIG_MSG' has DBC ID 0xC0000000 with bit 30 or 29 set; \
             it is not a CAN frame"
        );
    }

    #[test]
    fn message_longer_than_8_bytes_is_an_error() {
        let body = "BO_ 416 ABS: 64 X\n SG_ Speed : 0|16@1+ (1,0) [0|0] \"\" X\n";
        assert_eq!(
            check_err(body, "ABS"),
            "message 'ABS' (0x1A0) is 64 bytes long; CAN FD messages (> 8 bytes) are not supported"
        );
    }

    #[test]
    fn message_without_signals_is_an_error() {
        assert_eq!(
            check_err("BO_ 416 ABS: 8 X\n", "ABS"),
            "message 'ABS' (0x1A0) has no signals"
        );
    }

    #[test]
    fn multiplexor_signal_is_an_error() {
        let body = "BO_ 416 ABS: 8 X\n SG_ Mux M : 0|4@1+ (1,0) [0|0] \"\" X\n \
                    SG_ Speed m0 : 8|8@1+ (1,0) [0|0] \"\" X\n";
        assert_eq!(
            check_err(body, "ABS"),
            "signal 'Mux' in message 'ABS' (0x1A0) is multiplexed; multiplexed signals are not supported"
        );
    }

    #[test]
    fn multiplexed_signal_is_an_error() {
        let body = "BO_ 416 ABS: 8 X\n SG_ Speed m0 : 8|8@1+ (1,0) [0|0] \"\" X\n \
                    SG_ Mux M : 0|4@1+ (1,0) [0|0] \"\" X\n";
        assert_eq!(
            check_err(body, "ABS"),
            "signal 'Speed' in message 'ABS' (0x1A0) is multiplexed; multiplexed signals are not supported"
        );
    }

    #[test]
    fn float32_signal_is_an_error() {
        let body = "BO_ 416 ABS: 8 X\n SG_ Speed : 0|32@1- (1,0) [0|0] \"\" X\n\n\
                    SIG_VALTYPE_ 416 Speed : 1;\n";
        assert_eq!(
            check_err(body, "ABS"),
            "signal 'Speed' in message 'ABS' (0x1A0) is an IEEE float signal (SIG_VALTYPE_); \
             float signals are not supported"
        );
    }

    #[test]
    fn float64_signal_is_an_error() {
        let body = "BO_ 416 ABS: 8 X\n SG_ Speed : 0|64@1- (1,0) [0|0] \"\" X\n\n\
                    SIG_VALTYPE_ 416 Speed : 2;\n";
        assert_eq!(
            check_err(body, "ABS"),
            "signal 'Speed' in message 'ABS' (0x1A0) is an IEEE float signal (SIG_VALTYPE_); \
             float signals are not supported"
        );
    }

    #[test]
    fn float_entry_behind_an_entry_with_the_same_truncated_id_is_an_error() {
        // can-dbc reads both 79 and 401604687 (0x17F0004F) as Standard(0x4F), so both SIG_VALTYPE_
        // lines have the same key; the float entry for B comes second.
        let body = "BO_ 79 A: 8 X\n SG_ S : 0|32@1- (1,0) [0|0] \"\" X\n\n\
                    BO_ 401604687 B: 8 X\n SG_ S : 0|32@1- (1,0) [0|0] \"\" X\n\n\
                    SIG_VALTYPE_ 79 S : 0;\nSIG_VALTYPE_ 401604687 S : 1;\n";
        assert_eq!(
            check_err(body, "B"),
            "signal 'S' in message 'B' (0x17F0004F) is an IEEE float signal (SIG_VALTYPE_); \
             float signals are not supported"
        );
    }

    #[test]
    fn length_0_is_a_length_error() {
        let body = "BO_ 416 ABS: 8 X\n SG_ Speed : 0|0@1+ (1,0) [0|0] \"\" X\n";
        assert_eq!(
            check_err(body, "ABS"),
            "signal 'Speed' in message 'ABS' (0x1A0) has length 0; supported lengths are 1–64"
        );
    }

    #[test]
    fn length_65_is_a_length_error_not_a_fit_error() {
        let body = "BO_ 416 ABS: 8 X\n SG_ Speed : 0|65@1+ (1,0) [0|0] \"\" X\n";
        assert_eq!(
            check_err(body, "ABS"),
            "signal 'Speed' in message 'ABS' (0x1A0) has length 65; supported lengths are 1–64"
        );
    }

    #[test]
    fn intel_signal_ending_at_bit_63_fits() {
        // 56|8@1+: bits 56..63, the last byte of an 8-byte message.
        let body = "BO_ 416 ABS: 8 X\n SG_ Last : 56|8@1+ (1,0) [0|0] \"\" X\n";
        assert!(check(body, "ABS").is_ok());
    }

    #[test]
    fn motorola_signal_running_past_last_byte_does_not_fit() {
        // 56|8@0+: MSB = bit 0 of byte 7; the next bit is 56 + 15 = 71, in byte 8.
        let body = "BO_ 416 ABS: 8 X\n SG_ Last : 56|8@0+ (1,0) [0|0] \"\" X\n";
        assert_eq!(
            check_err(body, "ABS"),
            "signal 'Last' in message 'ABS' (0x1A0) does not fit an 8-byte payload: start bit 56, length 8"
        );
    }

    #[test]
    fn signal_past_end_of_short_message_does_not_fit() {
        // 8|16@1+: bits 8..23 need 3 bytes; the message has 2.
        let body = "BO_ 416 ABS: 2 X\n SG_ Speed : 8|16@1+ (1,0) [0|0] \"\" X\n";
        assert_eq!(
            check_err(body, "ABS"),
            "signal 'Speed' in message 'ABS' (0x1A0) does not fit a 2-byte payload: start bit 8, length 16"
        );
    }

    #[test]
    fn duplicate_signal_name_is_an_error() {
        let body = "BO_ 416 ABS: 8 X\n SG_ Speed : 0|8@1+ (1,0) [0|0] \"\" X\n \
                    SG_ Speed : 8|8@1+ (1,0) [0|0] \"\" X\n";
        assert_eq!(
            check_err(body, "ABS"),
            "signal 'Speed' in message 'ABS' (0x1A0) appears twice; signal names must be unique"
        );
    }

    // 79 = 0x4F standard; 2147483727 = 0x8000004F = extended 0x4F.
    const COLLIDING: &str = "BO_ 79 Std: 8 X\n SG_ A : 0|8@1+ (1,0) [0|0] \"\" X\n\n\
                             BO_ 2147483727 Ext: 8 X\n SG_ B : 0|8@1+ (1,0) [0|0] \"\" X\n";

    #[test]
    fn standard_extended_collision_without_is_extended_is_an_error() {
        assert_eq!(
            check_err(COLLIDING, "Ext"),
            "message 'Ext' (0x4F, extended) and message 'Std' (0x4F, standard) share ID 0x4F; \
             pass is_extended to tell them apart"
        );
    }

    #[test]
    fn standard_extended_collision_with_is_extended_is_allowed() {
        let message = find_message(&parse(COLLIDING), Path::new("t.dbc"), "Ext", true);
        assert_eq!(message.map(|m| (m.id, m.extended)), Ok((0x4F, true)));
    }

    // ---- load (cache)

    fn temp_dbc(test: &str, body: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("polars_can_{}_{test}.dbc", std::process::id()));
        std::fs::write(&path, format!("{HEADER}{body}")).expect("write temp DBC");
        path
    }

    fn mtime(path: &Path) -> SystemTime {
        std::fs::metadata(path)
            .and_then(|m| m.modified())
            .expect("read mtime")
    }

    fn set_mtime(path: &Path, time: SystemTime) {
        let file = std::fs::File::options()
            .write(true)
            .open(path)
            .expect("open temp DBC");
        file.set_modified(time).expect("set mtime");
    }

    fn loaded_names(path: &Path) -> Vec<String> {
        let parsed = load(path).expect("temp DBC loads");
        parsed
            .raw_ids
            .iter()
            .map(|(name, _)| name.clone())
            .collect()
    }

    const ESP: &str = "BO_ 416 ESP: 8 X\n SG_ Speed : 0|16@1+ (1,0) [0|0] \"\" X\n";

    #[test]
    fn cache_reuses_parse_while_mtime_and_size_are_unchanged() {
        let path = temp_dbc("reuse", ABS);
        let before = mtime(&path);
        assert_eq!(loaded_names(&path), ["ABS"]);

        std::fs::write(&path, format!("{HEADER}{ESP}")).expect("rewrite temp DBC"); // same size
        set_mtime(&path, before);

        assert_eq!(loaded_names(&path), ["ABS"]);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn cache_parses_again_when_mtime_changes() {
        let path = temp_dbc("mtime", ABS);
        let before = mtime(&path);
        assert_eq!(loaded_names(&path), ["ABS"]);

        std::fs::write(&path, format!("{HEADER}{ESP}")).expect("rewrite temp DBC"); // same size
        set_mtime(&path, before + std::time::Duration::from_secs(1));

        assert_eq!(loaded_names(&path), ["ESP"]);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn cache_parses_again_when_size_changes() {
        let path = temp_dbc("size", ABS);
        let before = mtime(&path);
        assert_eq!(loaded_names(&path), ["ABS"]);

        let longer = ESP.replace("ESP", "ESP_LONGER");
        std::fs::write(&path, format!("{HEADER}{longer}")).expect("rewrite temp DBC");
        set_mtime(&path, before);

        assert_eq!(loaded_names(&path), ["ESP_LONGER"]);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn missing_file_error_names_the_path() {
        let path = std::env::temp_dir().join("polars_can_does_not_exist.dbc");
        let err = load(&path).err().expect("missing file is rejected");
        assert!(
            err.starts_with(&format!("could not read DBC file {}: ", path.display())),
            "{err}"
        );
    }
}
