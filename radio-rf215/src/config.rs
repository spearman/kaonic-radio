use crate::{
    bus::Bus,
    fsk_frontend,
    modulation::{self, Modulation},
    ofdm_frontend,
    radio::{
        AgcAverageTime, AgcTargetLevel, FrequencySampleRate, PaCur, PaRampTime,
        RadioTransreceiverConfig, ReceiverBandwidth, RelativeCutOff, TransmitterCutOff,
    },
    transceiver::{Band09, Band24, Transreceiver},
};

pub trait TransreceiverConfigurator {
    fn create_modulation_config(&self, modulation: &Modulation) -> RadioTransreceiverConfig;
}

fn apply_ofdm_common(
    trx_config: &mut RadioTransreceiverConfig,
    ofdm: &modulation::OfdmModulation,
    subghz: bool,
) {
    trx_config.edd = core::time::Duration::from_micros(960);
    ofdm_frontend::apply_ofdm_agc(&mut trx_config.agc_control);
    ofdm_frontend::apply_ofdm_tx(&mut trx_config.tx_config, ofdm.opt);
    if subghz {
        ofdm_frontend::apply_ofdm_subghz_rx(&mut trx_config.rx_config, ofdm.opt);
    } else {
        // K1L 2.4 GHz path: OFDMC.LFO = 0 per datasheet Table 6-93.
        ofdm_frontend::apply_ofdm_band24_rx(&mut trx_config.rx_config, ofdm.opt, false);
    }
    trx_config.tx_config.power = ofdm.tx_power;
}

// Recommended configuration for sub-GHz band
impl<I: Bus + Clone> TransreceiverConfigurator for Transreceiver<Band09, I> {
    fn create_modulation_config(&self, modulation: &Modulation) -> RadioTransreceiverConfig {
        let mut trx_config = RadioTransreceiverConfig::default();
        let tx_config = &mut trx_config.tx_config;
        let rx_config = &mut trx_config.rx_config;
        let agc_control = &mut trx_config.agc_control;
        let agc_gain = &mut trx_config.agc_gain;

        match modulation {
            Modulation::Ofdm(ofdm) => apply_ofdm_common(&mut trx_config, ofdm, true),
            Modulation::Qpsk(qpsk) => {
                // Table 6-106. O-QPSK Receiver Frontend Configuration (AGC Settings)
                agc_control.enabled = true;
                agc_gain.target_level = AgcTargetLevel::TargetN30dB;

                match qpsk.fchip {
                    modulation::QpskChipFrequency::Fchip100 => {
                        agc_control.average_time = AgcAverageTime::Samples32;

                        tx_config.sr = FrequencySampleRate::SampleRate400kHz;
                        tx_config.rcut = RelativeCutOff::Fcut0_750;
                        tx_config.lpfcut = TransmitterCutOff::Flc400kHz;
                        tx_config.paramp = PaRampTime::Paramp32;

                        rx_config.rcut = RelativeCutOff::Fcut0_375;
                        rx_config.bw = ReceiverBandwidth::Bw160kHzIf250kHz;
                        rx_config.sr = FrequencySampleRate::SampleRate400kHz;
                        rx_config.if_shift = false;

                        trx_config.edd = core::time::Duration::from_micros(10 * 128);
                    }
                    modulation::QpskChipFrequency::Fchip200 => {
                        agc_control.average_time = AgcAverageTime::Samples32;

                        tx_config.paramp = PaRampTime::Paramp16;
                        tx_config.sr = FrequencySampleRate::SampleRate800kHz;
                        tx_config.rcut = RelativeCutOff::Fcut0_750;
                        tx_config.lpfcut = TransmitterCutOff::Flc400kHz;

                        rx_config.rcut = RelativeCutOff::Fcut0_375;
                        rx_config.bw = ReceiverBandwidth::Bw250kHzIf250kHz;
                        rx_config.sr = FrequencySampleRate::SampleRate800kHz;
                        rx_config.if_shift = false;

                        trx_config.edd = core::time::Duration::from_micros(5 * 128);
                    }
                    modulation::QpskChipFrequency::Fchip1000 => {
                        agc_control.average_time = AgcAverageTime::Samples8;

                        tx_config.paramp = PaRampTime::Paramp4;
                        tx_config.sr = FrequencySampleRate::SampleRate4000kHz;
                        tx_config.rcut = RelativeCutOff::Fcut0_750;
                        tx_config.lpfcut = TransmitterCutOff::Flc1000kHz;

                        rx_config.rcut = RelativeCutOff::Fcut0_250;
                        rx_config.bw = ReceiverBandwidth::Bw1000kHzIf1000kHz;
                        rx_config.sr = FrequencySampleRate::SampleRate4000kHz;
                        rx_config.if_shift = false;

                        trx_config.edd = core::time::Duration::from_micros(4 * 128);
                    }
                    modulation::QpskChipFrequency::Fchip2000 => {
                        agc_control.average_time = AgcAverageTime::Samples8;

                        tx_config.paramp = PaRampTime::Paramp4;
                        tx_config.sr = FrequencySampleRate::SampleRate4000kHz;
                        tx_config.rcut = RelativeCutOff::Fcut1_000;
                        tx_config.lpfcut = TransmitterCutOff::Flc1000kHz;

                        rx_config.rcut = RelativeCutOff::Fcut0_500;
                        rx_config.bw = ReceiverBandwidth::Bw2000kHzIf2000kHz;
                        rx_config.sr = FrequencySampleRate::SampleRate4000kHz;
                        rx_config.if_shift = false;

                        trx_config.edd = core::time::Duration::from_micros(4 * 128);
                    }
                }

                tx_config.power = qpsk.tx_power;
            }
            Modulation::Fsk(fsk) => {
                fsk_frontend::apply_fsk_trx(&mut trx_config, fsk, true);
            }
            _ => {}
        }

        trx_config.tx_config.pacur = PaCur::NoReduction;

        return trx_config;
    }
}

// Recommended configuration for 2.4GHz band
impl<I: Bus + Clone> TransreceiverConfigurator for Transreceiver<Band24, I> {
    fn create_modulation_config(&self, modulation: &Modulation) -> RadioTransreceiverConfig {
        let mut trx_config = RadioTransreceiverConfig::default();
        let tx_config = &mut trx_config.tx_config;
        let rx_config = &mut trx_config.rx_config;
        let agc_control = &mut trx_config.agc_control;
        let agc_gain = &mut trx_config.agc_gain;

        match modulation {
            Modulation::Ofdm(ofdm) => apply_ofdm_common(&mut trx_config, ofdm, false),
            Modulation::Qpsk(qpsk) => {
                agc_control.enabled = true;
                agc_gain.target_level = AgcTargetLevel::TargetN30dB;

                match qpsk.fchip {
                    modulation::QpskChipFrequency::Fchip100 => {
                        agc_control.average_time = AgcAverageTime::Samples32;

                        tx_config.sr = FrequencySampleRate::SampleRate400kHz;
                        tx_config.rcut = RelativeCutOff::Fcut0_750;
                        tx_config.lpfcut = TransmitterCutOff::Flc400kHz;
                        tx_config.paramp = PaRampTime::Paramp32;

                        rx_config.rcut = RelativeCutOff::Fcut0_375;
                        rx_config.bw = ReceiverBandwidth::Bw160kHzIf250kHz;
                        rx_config.sr = FrequencySampleRate::SampleRate400kHz;
                        rx_config.if_shift = false;

                        trx_config.edd = core::time::Duration::from_micros(10 * 128);
                    }
                    modulation::QpskChipFrequency::Fchip200 => {
                        agc_control.average_time = AgcAverageTime::Samples32;

                        tx_config.paramp = PaRampTime::Paramp16;
                        tx_config.sr = FrequencySampleRate::SampleRate800kHz;
                        tx_config.rcut = RelativeCutOff::Fcut0_750;
                        tx_config.lpfcut = TransmitterCutOff::Flc400kHz;

                        rx_config.rcut = RelativeCutOff::Fcut0_375;
                        rx_config.bw = ReceiverBandwidth::Bw250kHzIf250kHz;
                        rx_config.sr = FrequencySampleRate::SampleRate800kHz;
                        rx_config.if_shift = false;

                        trx_config.edd = core::time::Duration::from_micros(5 * 128);
                    }
                    modulation::QpskChipFrequency::Fchip1000 => {
                        agc_control.average_time = AgcAverageTime::Samples8;

                        tx_config.paramp = PaRampTime::Paramp4;
                        tx_config.sr = FrequencySampleRate::SampleRate4000kHz;
                        tx_config.rcut = RelativeCutOff::Fcut0_750;
                        tx_config.lpfcut = TransmitterCutOff::Flc1000kHz;

                        rx_config.rcut = RelativeCutOff::Fcut0_250;
                        rx_config.bw = ReceiverBandwidth::Bw1000kHzIf1000kHz;
                        rx_config.sr = FrequencySampleRate::SampleRate4000kHz;
                        rx_config.if_shift = false;

                        trx_config.edd = core::time::Duration::from_micros(4 * 128);
                    }
                    modulation::QpskChipFrequency::Fchip2000 => {
                        agc_control.average_time = AgcAverageTime::Samples8;

                        tx_config.paramp = PaRampTime::Paramp4;
                        tx_config.sr = FrequencySampleRate::SampleRate4000kHz;
                        tx_config.rcut = RelativeCutOff::Fcut1_000;
                        tx_config.lpfcut = TransmitterCutOff::Flc1000kHz;

                        rx_config.rcut = RelativeCutOff::Fcut0_500;
                        rx_config.bw = ReceiverBandwidth::Bw2000kHzIf2000kHz;
                        rx_config.sr = FrequencySampleRate::SampleRate4000kHz;
                        rx_config.if_shift = false;

                        trx_config.edd = core::time::Duration::from_micros(4 * 128);
                    }
                }

                tx_config.power = qpsk.tx_power;
            }
            Modulation::Fsk(fsk) => {
                fsk_frontend::apply_fsk_trx(&mut trx_config, fsk, false);
            }
            _ => {}
        }

        trx_config.tx_config.pacur = PaCur::NoReduction;

        return trx_config;
    }
}
