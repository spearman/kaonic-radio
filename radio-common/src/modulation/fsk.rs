/// MR-FSK symbol rate (FSKC1.SRATE).
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum FskSymbolRate {
    K50 = 0x00,  // 50 ksymbol/s
    K100 = 0x01, // 100 ksymbol/s
    K150 = 0x02, // 150 ksymbol/s
    K200 = 0x03, // 200 ksymbol/s
    K300 = 0x04, // 300 ksymbol/s
    K400 = 0x05, // 400 ksymbol/s
}

impl FskSymbolRate {
    /// Symbol rates 0 to 5.
    pub const COUNT: usize = 6;
}

/// MR-FSK modulation index of the 2-FSK signal.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum FskModIndex {
    Half = 0x00, // 0.5
    Full = 0x01, // 1.0
}

#[derive(Debug, Clone, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FskModulation {
    pub srate: FskSymbolRate,
    pub mod_idx: FskModIndex,
    pub tx_power: u8,
}

impl Default for FskModulation {
    fn default() -> Self {
        Self {
            srate: FskSymbolRate::K50,
            mod_idx: FskModIndex::Full,
            tx_power: 10,
        }
    }
}
