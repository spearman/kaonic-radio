//! AT86RF215 MR-OFDM recommended frontend values per bandwidth option
//! (Tables 6-90 / 6-93 and common OFDMSW.PDT / AGCC settings).

use crate::modulation::OfdmBandwidthOption;
use crate::radio::{
    AgcAverageTime, AgcReceiverControl, FrequencySampleRate, RadioReceiverConfig,
    RadioTransmitterConfig, ReceiverBandwidth, RelativeCutOff, TransmitterCutOff,
};

/// `AGCC.AVGS = 0`, `AGCC.AGCI = 0` for all OFDM options.
pub fn apply_ofdm_agc(agc: &mut AgcReceiverControl) {
    agc.average_time = AgcAverageTime::Samples8;
    agc.agc_input = false;
}

/// `TXDFE.SR`: option 1–2 → 3 (1.333 MHz), option 3–4 → 6 (666 kHz).
pub fn apply_ofdm_tx(tx: &mut RadioTransmitterConfig, opt: OfdmBandwidthOption) {
    match opt {
        OfdmBandwidthOption::Option1 => {
            tx.sr = FrequencySampleRate::SampleRate1333kHz;
            tx.rcut = RelativeCutOff::Fcut1_000;
            tx.lpfcut = TransmitterCutOff::Flc800kHz;
        }
        OfdmBandwidthOption::Option2 => {
            tx.sr = FrequencySampleRate::SampleRate1333kHz;
            tx.rcut = RelativeCutOff::Fcut0_750;
            tx.lpfcut = TransmitterCutOff::Flc500kHz;
        }
        OfdmBandwidthOption::Option3 => {
            tx.sr = FrequencySampleRate::SampleRate666kHz;
            tx.rcut = RelativeCutOff::Fcut0_750;
            tx.lpfcut = TransmitterCutOff::Flc250kHz;
        }
        OfdmBandwidthOption::Option4 => {
            tx.sr = FrequencySampleRate::SampleRate666kHz;
            tx.rcut = RelativeCutOff::Fcut0_500;
            tx.lpfcut = TransmitterCutOff::Flc160kHz;
        }
    }
}

/// Sub-GHz (RF09) receiver frontend — Table 6-93 sub-core 0 + sub-1 GHz FEM.
pub fn apply_ofdm_subghz_rx(rx: &mut RadioReceiverConfig, opt: OfdmBandwidthOption) {
    rx.sr = match opt {
        OfdmBandwidthOption::Option1 | OfdmBandwidthOption::Option2 => {
            FrequencySampleRate::SampleRate1333kHz
        }
        OfdmBandwidthOption::Option3 | OfdmBandwidthOption::Option4 => {
            FrequencySampleRate::SampleRate666kHz
        }
    };
    match opt {
        OfdmBandwidthOption::Option1 => {
            rx.rcut = RelativeCutOff::Fcut1_000; // 4
            rx.bw = ReceiverBandwidth::Bw1250kHzIf2000kHz; // 9
            rx.if_shift = true; // IFS 1
        }
        OfdmBandwidthOption::Option2 => {
            rx.rcut = RelativeCutOff::Fcut0_500; // 2
            rx.bw = ReceiverBandwidth::Bw800kHzIf1000kHz; // 7
            rx.if_shift = true;
        }
        OfdmBandwidthOption::Option3 => {
            rx.rcut = RelativeCutOff::Fcut0_500; // 2
            rx.bw = ReceiverBandwidth::Bw400kHzIf500kHz; // 4
            rx.if_shift = false; // IFS 0
        }
        OfdmBandwidthOption::Option4 => {
            rx.rcut = RelativeCutOff::Fcut0_375; // 1
            rx.bw = ReceiverBandwidth::Bw250kHzIf250kHz; // 2
            rx.if_shift = true;
        }
    }
}

/// 2.4 GHz (RF24) receiver frontend — Table 6-93 sub-core 1 + 2.4 GHz FEM.
pub fn apply_ofdm_band24_rx(rx: &mut RadioReceiverConfig, opt: OfdmBandwidthOption, lfo: bool) {
    rx.sr = match opt {
        OfdmBandwidthOption::Option1 | OfdmBandwidthOption::Option2 => {
            FrequencySampleRate::SampleRate1333kHz
        }
        OfdmBandwidthOption::Option3 | OfdmBandwidthOption::Option4 => {
            FrequencySampleRate::SampleRate666kHz
        }
    };
    if lfo {
        // OFDMC.LFO = 1
        match opt {
            OfdmBandwidthOption::Option1 => {
                rx.rcut = RelativeCutOff::Fcut1_000;
                rx.bw = ReceiverBandwidth::Bw1250kHzIf2000kHz;
                rx.if_shift = true;
            }
            OfdmBandwidthOption::Option2 => {
                rx.rcut = RelativeCutOff::Fcut0_500;
                rx.bw = ReceiverBandwidth::Bw800kHzIf1000kHz;
                rx.if_shift = true;
            }
            OfdmBandwidthOption::Option3 => {
                rx.rcut = RelativeCutOff::Fcut0_500;
                rx.bw = ReceiverBandwidth::Bw400kHzIf500kHz;
                rx.if_shift = false;
            }
            OfdmBandwidthOption::Option4 => {
                rx.rcut = RelativeCutOff::Fcut0_375;
                rx.bw = ReceiverBandwidth::Bw250kHzIf250kHz;
                rx.if_shift = true;
            }
        }
    } else {
        // OFDMC.LFO = 0 (K1L default on 2.4 GHz)
        match opt {
            OfdmBandwidthOption::Option1 => {
                rx.rcut = RelativeCutOff::Fcut1_000; // 4
                rx.bw = ReceiverBandwidth::Bw1600kHzIf2000kHz; // 10
                rx.if_shift = true;
            }
            OfdmBandwidthOption::Option2 => {
                rx.rcut = RelativeCutOff::Fcut0_500;
                rx.bw = ReceiverBandwidth::Bw800kHzIf1000kHz;
                rx.if_shift = true;
            }
            OfdmBandwidthOption::Option3 => {
                rx.rcut = RelativeCutOff::Fcut0_750; // 3
                rx.bw = ReceiverBandwidth::Bw500kHzIf500kHz; // 5
                rx.if_shift = true;
            }
            OfdmBandwidthOption::Option4 => {
                rx.rcut = RelativeCutOff::Fcut0_375;
                rx.bw = ReceiverBandwidth::Bw320kHzIf500kHz; // 3
                rx.if_shift = false;
            }
        }
    }
}
