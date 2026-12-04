use thiserror::Error;

/// Errors produced while encoding, decoding, or validating Attack Shark R1 HID packets.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ProtocolError {
    #[error("invalid DPI {0}: expected 50..=10000 (step 50) or 10100..=18000 (step 100)")]
    InvalidDpi(u16),

    #[error("invalid DPI stage count: expected {expected}, got {got}")]
    InvalidStageCount { expected: usize, got: usize },

    #[error("invalid active DPI stage {0}: expected 1..=8")]
    InvalidActiveStage(u8),

    #[error("no DPI stages are enabled")]
    NoDpiStagesEnabled,

    #[error("invalid polling rate value: {0} Hz (expected 125, 250, 500, or 1000)")]
    InvalidPollingRate(u16),

    #[error("invalid sleep timer {0} half-minutes: expected 1..=60 (0.5..=30.0 min)")]
    InvalidSleepTimer(u8),

    #[error("invalid deep sleep timer {0} minutes: expected 1..=60")]
    InvalidDeepSleepTimer(u8),

    #[error("invalid key response debounce {0} ms: expected even value in 4..=50 ms")]
    InvalidDebounceMs(u8),

    #[error("invalid lighting mode {0}: expected 0..=11")]
    InvalidLightMode(u8),

    #[error("invalid lighting brightness {0}: expected 1..=8")]
    InvalidBrightness(u8),

    #[error("invalid lighting breathing speed {0}: expected 4..=8")]
    InvalidBreathSpeed(u8),

    #[error("invalid button slot {0}: expected 0..=17")]
    InvalidButtonSlot(u8),

    #[error("invalid macro slot {0}: expected 1..=18")]
    InvalidMacroSlot(u8),

    #[error("macro loop count must be 1..=255, got {0}")]
    InvalidMacroLoopCount(u8),

    #[error("macro exceeds onboard capacity: {pairs} encoded pairs > maximum {max_pairs}")]
    MacroTooLarge { pairs: usize, max_pairs: usize },

    #[error("macro has too many raw actions: {count} > maximum {max}")]
    TooManyMacroActions { count: usize, max: usize },

    #[error("macro delay {0} ms exceeds maximum encodable duration (50000 ms)")]
    InvalidMacroDelay(u16),

    #[error("invalid HID keyboard usage code 0x{0:02x}")]
    InvalidHidKeycode(u8),

    #[error("unknown shortcut or key name: {0}")]
    UnknownKeyName(String),

    #[error("packet too short for report 0x{report_id:02x}: expected at least {expected} bytes, got {got}")]
    PacketTooShort {
        report_id: u8,
        expected: usize,
        got: usize,
    },

    #[error("unexpected report header: expected report 0x{expected_id:02x}, got 0x{got_id:02x}")]
    UnexpectedReportId { expected_id: u8, got_id: u8 },

    #[error("invalid report tag/length byte at offset 1 for report 0x{report_id:02x}: expected 0x{expected:02x}, got 0x{got:02x}")]
    UnexpectedReportSubheader {
        report_id: u8,
        expected: u8,
        got: u8,
    },

    #[error(
        "checksum mismatch on report 0x{report_id:02x}: expected 0x{expected:04x}, got 0x{got:04x}"
    )]
    ChecksumMismatch {
        report_id: u8,
        expected: u16,
        got: u16,
    },

    #[error("unknown DPI register value (reg=0x{reg:02x}, mid={mid}, over12k={over12k})")]
    UnknownDpiRegister { reg: u8, mid: u8, over12k: bool },

    #[error("invalid macro chunk index {0}: expected 0..=2")]
    InvalidMacroChunkIndex(u8),

    #[error("incomplete or mismatched macro chunk sequence")]
    InvalidMacroChunks,
}
