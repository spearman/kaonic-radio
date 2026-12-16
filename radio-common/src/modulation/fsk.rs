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

    /// Every symbol rate, in register order.
    pub const ALL: [Self; Self::COUNT] = [
        Self::K50,
        Self::K100,
        Self::K150,
        Self::K200,
        Self::K300,
        Self::K400,
    ];

    /// The symbol rate with register value (FSKC1.SRATE) `i`, 0 to 5.
    pub const fn from_index(i: usize) -> Option<Self> {
        if i < Self::COUNT {
            Some(Self::ALL[i])
        } else {
            None
        }
    }

    /// The register value, 0 to 5.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The symbol rate of `ksym` ksymbol/s: 50, 100, 150, 200, 300 or 400.
    pub const fn from_ksym(ksym: u32) -> Option<Self> {
        match ksym {
            50 => Some(Self::K50),
            100 => Some(Self::K100),
            150 => Some(Self::K150),
            200 => Some(Self::K200),
            300 => Some(Self::K300),
            400 => Some(Self::K400),
            _ => None,
        }
    }

    /// The symbol rate in ksymbol/s.
    pub const fn ksym(self) -> u32 {
        match self {
            Self::K50 => 50,
            Self::K100 => 100,
            Self::K150 => 150,
            Self::K200 => 200,
            Self::K300 => 300,
            Self::K400 => 400,
        }
    }
}

/// MR-FSK modulation index of the 2-FSK signal.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum FskModIndex {
    Half = 0x00, // 0.5
    Full = 0x01, // 1.0
}

impl FskModIndex {
    /// Modulation indices 0.5 and 1.0.
    pub const COUNT: usize = 2;

    /// Every modulation index, in enum order.
    pub const ALL: [Self; Self::COUNT] = [Self::Half, Self::Full];

    /// The modulation index with enum value `i`: 0 = 0.5, 1 = 1.0.
    pub const fn from_index(i: usize) -> Option<Self> {
        if i < Self::COUNT {
            Some(Self::ALL[i])
        } else {
            None
        }
    }

    /// The enum value: 0 = 0.5, 1 = 1.0.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The modulation index with FSKC0.MIDX register value `midx`: 1 = 0.5, 3 = 1.0.
    pub const fn from_midx(midx: u8) -> Option<Self> {
        match midx {
            1 => Some(Self::Half),
            3 => Some(Self::Full),
            _ => None,
        }
    }

    /// The FSKC0.MIDX register value: 1 = 0.5, 3 = 1.0.
    pub const fn midx(self) -> u8 {
        match self {
            Self::Half => 1,
            Self::Full => 3,
        }
    }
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
