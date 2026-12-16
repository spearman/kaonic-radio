mod fsk;
mod ofdm;
mod qpsk;

use core::fmt;

pub use fsk::*;
pub use ofdm::*;
pub use qpsk::*;

/// The MR-FSK symbol rates the transceiver offers (`FskSymbolRate::COUNT`).
pub const FSK_SYMBOL_RATE_COUNT: usize = FskSymbolRate::COUNT;

#[derive(Debug, Clone, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Modulation {
    Off,
    Ofdm(OfdmModulation),
    Qpsk(QpskModulation),
    Fsk(FskModulation),
}

/// The highest PAC.TXPWR (0–31) a radio may transmit with, per modulation and rate. Each
/// board sets its own for its amplifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TxPowerLimits {
    /// MR-OFDM, by MCS.
    pub ofdm: [u8; OfdmMcs::COUNT],
    /// MR-O-QPSK, by rate mode.
    pub qpsk: [u8; QpskRateMode::COUNT],
    /// MR-FSK, by symbol rate.
    pub fsk: [u8; FSK_SYMBOL_RATE_COUNT],
}

impl TxPowerLimits {
    /// The register's whole range: no limit beyond the chip's.
    pub const REGISTER_MAX: Self = Self {
        ofdm: [31; OfdmMcs::COUNT],
        qpsk: [31; QpskRateMode::COUNT],
        fsk: [31; FSK_SYMBOL_RATE_COUNT],
    };

    /// The ceiling for `modulation`.
    pub fn limit(&self, modulation: &Modulation) -> u8 {
        match modulation {
            Modulation::Off => 0,
            Modulation::Ofdm(ofdm) => self.ofdm[ofdm.mcs as usize],
            Modulation::Qpsk(qpsk) => self.qpsk[qpsk.mode as usize],
            Modulation::Fsk(fsk) => self.fsk[fsk.srate as usize],
        }
    }
}

impl Modulation {
    pub fn tx_power(&self) -> u8 {
        match self {
            Modulation::Off => 0,
            Modulation::Ofdm(ofdm) => ofdm.tx_power,
            Modulation::Qpsk(qpsk) => qpsk.tx_power,
            Modulation::Fsk(fsk) => fsk.tx_power,
        }
    }

    /// The same modulation with its transmit power capped to `limits`.
    pub fn capped(&self, limits: &TxPowerLimits) -> Modulation {
        let limit = limits.limit(self);
        match *self {
            Modulation::Ofdm(ofdm) => Modulation::Ofdm(OfdmModulation { tx_power: ofdm.tx_power.min(limit), ..ofdm }),
            Modulation::Qpsk(qpsk) => Modulation::Qpsk(QpskModulation { tx_power: qpsk.tx_power.min(limit), ..qpsk }),
            Modulation::Fsk(fsk) => Modulation::Fsk(FskModulation { tx_power: fsk.tx_power.min(limit), ..fsk }),
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transmit_power_is_capped_by_modulation_and_mcs() {
        let limits = TxPowerLimits { ofdm: [25, 25, 25, 25, 23, 21, 19], qpsk: [20, 20, 20, 18, 18], fsk: [20; FSK_SYMBOL_RATE_COUNT] };
        let ofdm = |mcs, tx_power| Modulation::Ofdm(OfdmModulation { mcs, opt: OfdmBandwidthOption::Option1, tx_power });
        assert_eq!(ofdm(OfdmMcs::QpskC1_2, 31).capped(&limits).tx_power(), 25);
        assert_eq!(ofdm(OfdmMcs::QpskC3_4, 31).capped(&limits).tx_power(), 23);
        assert_eq!(ofdm(OfdmMcs::QamC1_2, 31).capped(&limits).tx_power(), 21);
        assert_eq!(ofdm(OfdmMcs::QamC3_4, 31).capped(&limits).tx_power(), 19);
        assert_eq!(ofdm(OfdmMcs::QamC3_4, 10).capped(&limits).tx_power(), 10);
        let qpsk = Modulation::Qpsk(QpskModulation { tx_power: 31, ..Default::default() });
        assert_eq!(qpsk.capped(&limits).tx_power(), 20);
        let fast = Modulation::Qpsk(QpskModulation { tx_power: 31, mode: QpskRateMode::RateMode4, ..Default::default() });
        assert_eq!(fast.capped(&limits).tx_power(), 18);
        let limits = TxPowerLimits { fsk: [20, 20, 20, 20, 18, 16], ..limits };
        let fsk = |srate, tx_power| Modulation::Fsk(FskModulation { srate, tx_power, ..Default::default() });
        assert_eq!(fsk(FskSymbolRate::K50, 31).capped(&limits).tx_power(), 20);
        assert_eq!(fsk(FskSymbolRate::K400, 31).capped(&limits).tx_power(), 16);
        assert_eq!(fsk(FskSymbolRate::K400, 10).capped(&limits).tx_power(), 10);
    }

    #[test]
    fn indices_are_register_values() {
        for (i, v) in OfdmMcs::ALL.iter().enumerate() {
            assert_eq!((v.index(), *v as usize), (i, i));
            assert_eq!(OfdmMcs::from_index(i), Some(*v));
        }
        for (i, v) in OfdmBandwidthOption::ALL.iter().enumerate() {
            assert_eq!((v.index(), *v as usize), (i, i));
            assert_eq!(OfdmBandwidthOption::from_index(i), Some(*v));
        }
        for (i, v) in QpskChipFrequency::ALL.iter().enumerate() {
            assert_eq!((v.index(), *v as usize), (i, i));
            assert_eq!(QpskChipFrequency::from_index(i), Some(*v));
        }
        for (i, v) in QpskRateMode::ALL.iter().enumerate() {
            assert_eq!((v.index(), *v as usize), (i, i));
            assert_eq!(QpskRateMode::from_index(i), Some(*v));
        }
        for (i, v) in FskSymbolRate::ALL.iter().enumerate() {
            assert_eq!((v.index(), *v as usize), (i, i));
            assert_eq!(FskSymbolRate::from_index(i), Some(*v));
        }
        for (i, v) in FskModIndex::ALL.iter().enumerate() {
            assert_eq!((v.index(), *v as usize), (i, i));
            assert_eq!(FskModIndex::from_index(i), Some(*v));
        }
        assert_eq!(OfdmMcs::from_index(OfdmMcs::COUNT), None);
        assert_eq!(
            OfdmBandwidthOption::from_index(OfdmBandwidthOption::COUNT),
            None
        );
        assert_eq!(
            QpskChipFrequency::from_index(QpskChipFrequency::COUNT),
            None
        );
        assert_eq!(QpskRateMode::from_index(QpskRateMode::COUNT), None);
        assert_eq!(FskSymbolRate::from_index(FskSymbolRate::COUNT), None);
        assert_eq!(FskModIndex::from_index(FskModIndex::COUNT), None);
    }

    #[test]
    fn physical_values_round_trip() {
        let numbers: [u32; 4] = OfdmBandwidthOption::ALL.map(OfdmBandwidthOption::number);
        assert_eq!(numbers, [1, 2, 3, 4]);
        for v in OfdmBandwidthOption::ALL {
            assert_eq!(OfdmBandwidthOption::from_number(v.number()), Some(v));
        }
        assert_eq!(OfdmBandwidthOption::from_number(0), None);
        assert_eq!(OfdmBandwidthOption::from_number(5), None);

        assert_eq!(
            QpskChipFrequency::ALL.map(QpskChipFrequency::kchip),
            [100, 200, 1000, 2000]
        );
        for v in QpskChipFrequency::ALL {
            assert_eq!(QpskChipFrequency::from_kchip(v.kchip()), Some(v));
        }
        assert_eq!(QpskChipFrequency::from_kchip(0), None);
        assert_eq!(QpskChipFrequency::from_kchip(500), None);

        assert_eq!(
            FskSymbolRate::ALL.map(FskSymbolRate::ksym),
            [50, 100, 150, 200, 300, 400]
        );
        for v in FskSymbolRate::ALL {
            assert_eq!(FskSymbolRate::from_ksym(v.ksym()), Some(v));
        }
        assert_eq!(FskSymbolRate::from_ksym(0), None);
        assert_eq!(FskSymbolRate::from_ksym(250), None);

        assert_eq!(FskModIndex::ALL.map(FskModIndex::midx), [1, 3]);
        for v in FskModIndex::ALL {
            assert_eq!(FskModIndex::from_midx(v.midx()), Some(v));
        }
        assert_eq!(FskModIndex::from_midx(0), None);
        assert_eq!(FskModIndex::from_midx(2), None);
    }
}

impl fmt::Display for Modulation {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "[mod] ({} dBm) -> ", self.tx_power())?;

        match self {
            Modulation::Ofdm(ofdm) => {
                write!(f, "OFDM (mcs:{} opt:{})", ofdm.mcs as u8, ofdm.opt as u8)?;
            }
            Modulation::Qpsk(qpsk) => {
                write!(
                    f,
                    "QPSK (freq:{} mode:{}]",
                    qpsk.fchip as u8, qpsk.mode as u8,
                )?;
            }
            Modulation::Off => {
                write!(f, "OFF")?;
            }
            Modulation::Fsk(fsk) => {
                write!(f, "FSK (srate:{} midx:{})", fsk.srate as u8, fsk.mod_idx as u8)?;
            }
        }

        Ok(())
    }
}
