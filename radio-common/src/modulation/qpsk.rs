#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum QpskChipFrequency {
    Fchip100 = 0x00,
    Fchip200 = 0x01,
    Fchip1000 = 0x02,
    Fchip2000 = 0x03,
}

impl QpskChipFrequency {
    /// Chip rates 100 to 2000 kchip/s.
    pub const COUNT: usize = 4;

    /// Every chip rate, in register order.
    pub const ALL: [Self; Self::COUNT] = [
        Self::Fchip100,
        Self::Fchip200,
        Self::Fchip1000,
        Self::Fchip2000,
    ];

    /// The chip rate with register value (OQPSKC0.FCHIP) `i`, 0 to 3.
    pub const fn from_index(i: usize) -> Option<Self> {
        if i < Self::COUNT {
            Some(Self::ALL[i])
        } else {
            None
        }
    }

    /// The register value, 0 to 3.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The chip rate of `kchip` kchip/s: 100, 200, 1000 or 2000.
    pub const fn from_kchip(kchip: u32) -> Option<Self> {
        match kchip {
            100 => Some(Self::Fchip100),
            200 => Some(Self::Fchip200),
            1000 => Some(Self::Fchip1000),
            2000 => Some(Self::Fchip2000),
            _ => None,
        }
    }

    /// The chip rate in kchip/s.
    pub const fn kchip(self) -> u32 {
        match self {
            Self::Fchip100 => 100,
            Self::Fchip200 => 200,
            Self::Fchip1000 => 1000,
            Self::Fchip2000 => 2000,
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub enum QpskRateMode {
    RateMode0 = 0x00,
    RateMode1 = 0x01,
    RateMode2 = 0x02,
    RateMode3 = 0x03,
    RateMode4 = 0x04,
}

impl QpskRateMode {
    /// Rate modes 0 to 4.
    pub const COUNT: usize = 5;

    /// Every rate mode, in register order.
    pub const ALL: [Self; Self::COUNT] = [
        Self::RateMode0,
        Self::RateMode1,
        Self::RateMode2,
        Self::RateMode3,
        Self::RateMode4,
    ];

    /// The rate mode with register value (OQPSKPHRTX.MOD) `i`, 0 to 4.
    pub const fn from_index(i: usize) -> Option<Self> {
        if i < Self::COUNT {
            Some(Self::ALL[i])
        } else {
            None
        }
    }

    /// The register value, 0 to 4.
    pub const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct QpskModulation {
    pub fchip: QpskChipFrequency,
    pub mode: QpskRateMode,
    pub tx_power: u8,
}

impl Default for QpskModulation {
    fn default() -> Self {
        Self {
            fchip: QpskChipFrequency::Fchip100,
            mode: QpskRateMode::RateMode0,
            tx_power: 10,
        }
    }
}
