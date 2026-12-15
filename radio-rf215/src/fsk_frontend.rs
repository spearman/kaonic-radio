//! MR-FSK transceiver + baseband tables (AT86RF215 datasheet / RIOT at86rf215_fsk.c).

use crate::modulation::{FskModIndex, FskModulation, FskSymbolRate};
use crate::radio::{
    AgcAverageTime, AgcTargetLevel, FrequencySampleRate, PaRampTime, RadioReceiverConfig,
    RadioTransreceiverConfig, ReceiverBandwidth, RelativeCutOff, TransmitterCutOff,
};

const FSKPE0: [u8; 6] = [0x02, 0x0E, 0x3E, 0x74, 0x05, 0x13];
const FSKPE1: [u8; 6] = [0x03, 0x0F, 0x3F, 0x7F, 0x3C, 0x29];
const FSKPE2: [u8; 6] = [0xFC, 0xF0, 0xC0, 0x80, 0xC3, 0xC7];
const FSK_PL: [u8; 6] = [2, 3, 8, 8, 8, 10];
const SRATE_10KHZ: [u8; 6] = [5, 10, 15, 20, 30, 40];

fn idx(srate: FskSymbolRate) -> usize {
    srate as usize
}

fn half(mod_idx: FskModIndex) -> bool {
    mod_idx == FskModIndex::Half
}

fn txdfe_sr(srate: FskSymbolRate) -> FrequencySampleRate {
    match srate {
        // Table 6-51 v.1 uses 400 kHz at 50 ksym/s; v.3 uses 500 kHz — 400 kHz works on both in practice.
        FskSymbolRate::K50 => FrequencySampleRate::SampleRate400kHz,
        FskSymbolRate::K100 => FrequencySampleRate::SampleRate1000kHz,
        FskSymbolRate::K150 | FskSymbolRate::K200 => FrequencySampleRate::SampleRate2000kHz,
        FskSymbolRate::K300 | FskSymbolRate::K400 => FrequencySampleRate::SampleRate4000kHz,
    }
}

fn rxdfe_sr(srate: FskSymbolRate) -> FrequencySampleRate {
    match srate {
        FskSymbolRate::K50 => FrequencySampleRate::SampleRate400kHz,
        FskSymbolRate::K100 => FrequencySampleRate::SampleRate800kHz,
        FskSymbolRate::K150 | FskSymbolRate::K200 => FrequencySampleRate::SampleRate1000kHz,
        FskSymbolRate::K300 | FskSymbolRate::K400 => FrequencySampleRate::SampleRate2000kHz,
    }
}

fn tx_paramp(srate: FskSymbolRate) -> PaRampTime {
    match srate {
        FskSymbolRate::K50 => PaRampTime::Paramp32,
        FskSymbolRate::K100 | FskSymbolRate::K150 | FskSymbolRate::K200 => PaRampTime::Paramp16,
        FskSymbolRate::K300 | FskSymbolRate::K400 => PaRampTime::Paramp8,
    }
}

fn tx_lpfcut(srate: FskSymbolRate, mod_half: bool) -> TransmitterCutOff {
    let i = idx(srate);
    if mod_half {
        const T: [TransmitterCutOff; 6] = [
            TransmitterCutOff::Flc80kHz,
            TransmitterCutOff::Flc100kHz,
            TransmitterCutOff::Flc160kHz,
            TransmitterCutOff::Flc200kHz,
            TransmitterCutOff::Flc315kHz,
            TransmitterCutOff::Flc400kHz,
        ];
        T[i]
    } else {
        const T: [TransmitterCutOff; 6] = [
            TransmitterCutOff::Flc80kHz,
            TransmitterCutOff::Flc160kHz,
            TransmitterCutOff::Flc250kHz,
            TransmitterCutOff::Flc315kHz,
            TransmitterCutOff::Flc500kHz,
            TransmitterCutOff::Flc625kHz,
        ];
        T[i]
    }
}

fn rx_bw_subghz(srate: FskSymbolRate, mod_half: bool) -> ReceiverBandwidth {
    let i = idx(srate);
    if mod_half {
        const T: [ReceiverBandwidth; 6] = [
            ReceiverBandwidth::Bw160kHzIf250kHz,
            ReceiverBandwidth::Bw200kHzIf250kHz,
            ReceiverBandwidth::Bw320kHzIf500kHz,
            ReceiverBandwidth::Bw320kHzIf500kHz,
            ReceiverBandwidth::Bw500kHzIf500kHz,
            ReceiverBandwidth::Bw630kHzIf1000kHz,
        ];
        T[i]
    } else {
        const T: [ReceiverBandwidth; 6] = [
            ReceiverBandwidth::Bw160kHzIf250kHz,
            ReceiverBandwidth::Bw320kHzIf500kHz,
            ReceiverBandwidth::Bw400kHzIf500kHz,
            ReceiverBandwidth::Bw500kHzIf500kHz,
            ReceiverBandwidth::Bw630kHzIf1000kHz,
            ReceiverBandwidth::Bw1000kHzIf1000kHz,
        ];
        // 200 ksym full uses IFS shift on sub-GHz.
        if srate == FskSymbolRate::K200 {
            ReceiverBandwidth::Bw500kHzIf500kHz
        } else if srate == FskSymbolRate::K400 {
            ReceiverBandwidth::Bw1000kHzIf1000kHz
        } else {
            T[i]
        }
    }
}

fn rx_rcut(srate: FskSymbolRate, mod_half: bool) -> RelativeCutOff {
    match (srate, mod_half) {
        (FskSymbolRate::K50, true) => RelativeCutOff::Fcut0_750,
        (FskSymbolRate::K50, false) => RelativeCutOff::Fcut0_375,
        (FskSymbolRate::K100, true) => RelativeCutOff::Fcut0_750,
        (FskSymbolRate::K100, false) => RelativeCutOff::Fcut0_375,
        (FskSymbolRate::K150, true) => RelativeCutOff::Fcut0_750,
        (FskSymbolRate::K150, false) => RelativeCutOff::Fcut0_375,
        (FskSymbolRate::K200, true) => RelativeCutOff::Fcut0_500,
        (FskSymbolRate::K200, false) => RelativeCutOff::Fcut0_500,
        (FskSymbolRate::K300, false) => RelativeCutOff::Fcut0_375,
        (FskSymbolRate::K400, true) => RelativeCutOff::Fcut0_750,
        (FskSymbolRate::K400, false) => RelativeCutOff::Fcut0_500,
        (FskSymbolRate::K300, true) => RelativeCutOff::Fcut0_750,
    }
}

fn tx_rcut(mod_half: bool) -> RelativeCutOff {
    if mod_half {
        RelativeCutOff::Fcut0_750
    } else {
        RelativeCutOff::Fcut0_500
    }
}

pub fn apply_fsk_trx(trx: &mut RadioTransreceiverConfig, fsk: &FskModulation, subghz: bool) {
    let i = idx(fsk.srate);
    let mod_half = half(fsk.mod_idx);
    let mut rx = RadioReceiverConfig {
        sr: rxdfe_sr(fsk.srate),
        rcut: rx_rcut(fsk.srate, mod_half),
        bw: rx_bw_subghz(fsk.srate, mod_half),
        if_inversion: false,
        if_shift: matches!(
            (fsk.srate, mod_half),
            (FskSymbolRate::K300, true) | (FskSymbolRate::K400, false)
        ),
    };
    if !subghz && fsk.srate == FskSymbolRate::K400 && mod_half {
        rx.bw = ReceiverBandwidth::Bw800kHzIf1000kHz;
    }
    trx.tx_config.sr = txdfe_sr(fsk.srate);
    trx.tx_config.rcut = tx_rcut(mod_half);
    trx.tx_config.lpfcut = tx_lpfcut(fsk.srate, mod_half);
    trx.tx_config.paramp = tx_paramp(fsk.srate);
    trx.tx_config.power = fsk.tx_power;
    trx.tx_config.direct_modulation = true;
    trx.rx_config = rx;
    trx.agc_control.enabled = true;
    trx.agc_control.average_time = match fsk.srate {
        FskSymbolRate::K300 | FskSymbolRate::K400 => AgcAverageTime::Samples8,
        _ => AgcAverageTime::Samples32,
    };
    trx.agc_gain.target_level = AgcTargetLevel::TargetN24dB;
    trx.edd = core::time::Duration::from_micros(128 * u64::from(SRATE_10KHZ[i]));
    let _ = (FSKPE0[i], FSKPE1[i], FSKPE2[i]);
}

pub fn fsk_preamble_octets(srate: FskSymbolRate) -> u8 {
    FSK_PL[idx(srate)]
}

pub fn fsk_rpc_on_us(srate: FskSymbolRate) -> u8 {
    let pl = u32::from(fsk_preamble_octets(srate));
    let srate10 = u32::from(SRATE_10KHZ[idx(srate)]);
    u8::try_from(4 * pl * 100 / srate10).unwrap_or(255)
}

pub fn fsk_pe_regs(srate: FskSymbolRate) -> (u8, u8, u8) {
    let i = idx(srate);
    (FSKPE0[i], FSKPE1[i], FSKPE2[i])
}

pub fn fskc0_byte(mod_idx: FskModIndex) -> u8 {
    let midx = match mod_idx {
        FskModIndex::Half => 0x1,
        FskModIndex::Full => 0x3,
    };
    // BT=2.0, MIDXS=1.0 scale, 2-FSK.
    (3 << 6) | (1 << 4) | (midx << 1)
}

pub fn fsk_nom_kbps(fsk: &FskModulation) -> f32 {
    let sym = match fsk.srate {
        FskSymbolRate::K50 => 50.0,
        FskSymbolRate::K100 => 100.0,
        FskSymbolRate::K150 => 150.0,
        FskSymbolRate::K200 => 200.0,
        FskSymbolRate::K300 => 300.0,
        FskSymbolRate::K400 => 400.0,
    };
    sym
}
