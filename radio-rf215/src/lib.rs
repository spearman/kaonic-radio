#![cfg_attr(not(test), no_std)]

use core::fmt;

pub use radio_common;
use radio_common::{RadioConfig, RadioConfigBuilder};

use bus::{Bus, BusError};
use error::RadioError;
use transceiver::{Band09, Band24, Transreceiver};

use crate::{
    baseband::BasebandFrame,
    config::TransreceiverConfigurator,
    modulation::Modulation,
    radio::{Band, FrontendPinConfig, RadioCommand, RadioState, RadioTransmitterConfig},
    regs::{BasebandInterruptMask, RadioInterruptMask},
};

pub mod baseband;
pub mod bus;
pub mod error;
pub mod frame;
/// The modulation types, from radio-common (kept at this path for existing users).
pub mod modulation {
    pub use radio_common::modulation::*;
}
pub mod radio;
pub mod regs;
pub mod transceiver;

mod config;
mod fsk_frontend;
mod ofdm_frontend;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[repr(u8)]
pub enum PartNumber {
    At86Rf215 = 0x34,
    At86Rf215Iq = 0x35,
    At86Rf215M = 0x36,
}

impl fmt::Display for PartNumber {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            PartNumber::At86Rf215 => write!(f, "AT86RF215"),
            PartNumber::At86Rf215Iq => write!(f, "AT86RF215IQ"),
            PartNumber::At86Rf215M => write!(f, "AT86RF215M"),
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[repr(u8)]
pub enum ChipMode {
    BasebandRadio = 0x00, // RF enabled, baseband (BBC0, BBC1) enabled, I/Q IF disabled
    Radio = 0x01,         // RF enabled, baseband (BBC0, BBC1) disabled, I/Q IF enabled
    BasebasendRadio09 = 0x04, // RF enabled, baseband (BBC0) disabled and (BBC1) enabled, I/Q IF for sub-GHz Transceiver enabled
    BasebasendRadio24 = 0x05, // RF enabled, baseband (BBC1) disabled and (BBC0) enabled, I/Q IF for 2.4GHz Transceiver enabled
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[repr(u8)]
pub enum PadOutputDrive {
    Drive2mA = 0x00,
    Drive4mA = 0x01,
    Drive6mA = 0x02,
    Drive8mA = 0x03,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct RfConfig {
    pub output_drive: PadOutputDrive,
    pub irq_active_low: bool,
    pub irq_invert: bool,
}

impl Default for RfConfig {
    fn default() -> Self {
        Self {
            output_drive: PadOutputDrive::Drive4mA,
            irq_active_low: false,
            irq_invert: false,
        }
    }
}

#[derive(Debug)]
pub struct Rf215<I: Bus + Clone> {
    name: &'static str,
    part_number: PartNumber,
    version: u8,
    bus: I,
    trx_09: Transreceiver<Band09, I>,
    trx_24: Transreceiver<Band24, I>,
    freq_config: RadioConfig,
    /// Front-end pad modes (RFn_PADFE) that the setup, CW and front-end helpers apply.
    frontend_09: FrontendPinConfig,
    frontend_24: FrontendPinConfig,
}

impl<I: Bus + Clone> Rf215<I> {
    pub fn probe(mut bus: I, name: &'static str) -> Result<Self, BusError> {
        let part_number = bus.read_reg_u8(regs::RG_RF_PN)?;
        let part_number = match part_number {
            0x34 => PartNumber::At86Rf215,
            0x35 => PartNumber::At86Rf215Iq,
            0x36 => PartNumber::At86Rf215M,
            _ => return Err(BusError::CommunicationFailure),
        };

        let version = bus.read_reg_u8(regs::RG_RF_VN)?;

        let mut trx_09 = Transreceiver::<Band09, I>::new(bus.clone());
        let mut trx_24 = Transreceiver::<Band24, I>::new(bus.clone());

        trx_09.reset().map_err(|_| BusError::ControlFailure)?;
        trx_24.reset().map_err(|_| BusError::ControlFailure)?;

        let freq_config = RadioConfigBuilder::new().build();
        if let Err(_) = trx_09.set_frequency(&freq_config) {
            return Err(BusError::CommunicationFailure);
        }

        Ok(Self {
            name,
            part_number,
            version,
            bus: bus.clone(),
            trx_09,
            trx_24,
            freq_config,
            // Kaonic-1L and Kaonic 1S wiring: sub-GHz SKY66122 = Mode 2, 2.4 GHz SKY85329 = Mode 3.
            frontend_09: FrontendPinConfig::Mode2,
            frontend_24: FrontendPinConfig::Mode3,
        })
    }

    pub fn bus(&self) -> I {
        self.bus.clone()
    }

    pub fn set_iq_loopback(&mut self, enabled: bool) -> Result<(), RadioError> {
        let ext_loopback: u8 = if enabled { 0b1000_0000 } else { 0 };

        self.bus
            .modify_reg_u8(regs::RG_RF_IQIFC0, 0b1000_0000, ext_loopback)?;

        Ok(())
    }

    pub fn set_mode(&mut self, chip_mode: ChipMode) -> Result<(), RadioError> {
        let chip_mode = (chip_mode as u8) << 4;

        self.bus
            .modify_reg_u8(regs::RG_RF_IQIFC1, 0b0111_0000, chip_mode)?;

        Ok(())
    }

    pub fn set_config(&mut self, config: &RfConfig) -> Result<(), RadioError> {
        let mut config_value = config.output_drive as u8;

        if config.irq_active_low {
            config_value = config_value | 0b0000_0100;
        }

        if !config.irq_invert {
            config_value = config_value | 0b0000_1000;
        }

        self.bus
            .modify_reg_u8(regs::RG_RF_CFG, 0b0000_1111, config_value)?;

        Ok(())
    }

    pub fn setup_irq(
        &mut self,
        radio_irq: RadioInterruptMask,
        baseband_irq: BasebandInterruptMask,
    ) -> Result<(), RadioError> {
        self.trx_09.setup_irq(radio_irq, baseband_irq)?;
        self.trx_24.setup_irq(radio_irq, baseband_irq)?;
        Ok(())
    }

    pub fn set_frequency(&mut self, config: &RadioConfig) -> Result<(), RadioError> {
        let result = if self.freq_config != *config {
            if self.trx_09.check_band(config.freq) {
                self.trx_09.set_frequency(config)
            } else {
                self.trx_24.set_frequency(config)
            }
        } else {
            Ok(())
        };

        if let Ok(_) = result {
            self.freq_config = *config;
        }

        result
    }

    /// Fast in-state retune on the sub-GHz core (full PLL write for FHSS).
    pub fn retune_subghz(&mut self, freq: &RadioConfig) -> Result<(), RadioError> {
        self.trx_09.retune_frequency(freq, false)?;
        if self.trx_09.check_band(freq.freq) {
            self.freq_config = *freq;
        }
        Ok(())
    }

    /// Fast in-state channel retune on the 2.4 GHz core (no PHY reconfigure).
    pub fn retune_band24(&mut self, freq: &RadioConfig) -> Result<(), RadioError> {
        self.trx_24.retune_frequency(freq, true)?;
        if self.trx_24.check_band(freq.freq) {
            self.freq_config = *freq;
        }
        Ok(())
    }

    /// Fast retune on the band matching `config.freq`.
    pub fn retune_frequency(&mut self, config: &RadioConfig) -> Result<(), RadioError> {
        if self.trx_09.check_band(config.freq) {
            self.retune_subghz(config)
        } else {
            self.retune_band24(config)
        }
    }

    pub fn configure(&mut self, modulation: &Modulation) -> Result<&mut Self, RadioError> {
        self.trx_09.configure(
            modulation,
            &self.trx_09.create_modulation_config(modulation),
        )?;

        self.trx_24.configure(
            modulation,
            &self.trx_24.create_modulation_config(modulation),
        )?;

        Ok(self)
    }

    pub fn update_irqs(&mut self) -> Result<&mut Self, RadioError> {
        self.trx_09.update_irqs()?;
        self.trx_24.update_irqs()?;
        Ok(self)
    }

    pub fn start_receive(&mut self) -> Result<&mut Self, RadioError> {
        self.trx_09.start_receive()?;
        self.trx_24.start_receive()?;

        Ok(self)
    }

    pub fn bb_transmit(&mut self, frame: &BasebandFrame) -> Result<(), RadioError> {
        if self.trx_09.check_band(self.freq_config.freq) {
            self.trx_09.bb_transmit_cca(frame)
        } else {
            self.trx_24.bb_transmit_cca(frame)
        }
    }

    /// Configure the PHY/modulation on only the band that matches the currently
    /// selected frequency (leaves the other band's transceiver untouched).
    pub fn configure_active(&mut self, modulation: &Modulation) -> Result<(), RadioError> {
        if self.trx_09.check_band(self.freq_config.freq) {
            let cfg = self.trx_09.create_modulation_config(modulation);
            self.trx_09.configure(modulation, &cfg)
        } else {
            let cfg = self.trx_24.create_modulation_config(modulation);
            self.trx_24.configure(modulation, &cfg)
        }
    }

    /// Transmit a baseband frame on the active band WITHOUT clear-channel
    /// assessment (a plain TX, useful for bring-up / bench tests).
    pub fn bb_transmit_no_cca(&mut self, frame: &BasebandFrame) -> Result<(), RadioError> {
        if self.trx_09.check_band(self.freq_config.freq) {
            self.trx_09.bb_transmit(frame)
        } else {
            self.trx_24.bb_transmit(frame)
        }
    }

    /// Load the frame and transmit on the active band, blocking until TXFE
    /// (transmit-frame-end) or `timeout`. Returns `Ok(true)` when the frame
    /// completed on-air.
    pub fn bb_transmit_no_cca_wait(
        &mut self,
        frame: &BasebandFrame,
        timeout: core::time::Duration,
    ) -> Result<bool, RadioError> {
        self.arm_tx_active(frame)?;
        self.fire_tx_wait_active(timeout)
    }

    /// True if the active frequency selects the sub-GHz (Band09) core.
    pub fn is_subghz(&self) -> bool {
        self.trx_09.check_band(self.freq_config.freq)
    }

    /// Sets the front-end pad modes (RFn_PADFE) that `setup_subghz`, `setup_band24`,
    /// `setup_frontend_active` and `cw_start_active` apply. The defaults (sub-GHz Mode 2,
    /// 2.4 GHz Mode 3) match the Kaonic-1L and Kaonic 1S front ends.
    pub fn set_frontend_pads(&mut self, sub_ghz: FrontendPinConfig, band24: FrontendPinConfig) {
        self.frontend_09 = sub_ghz;
        self.frontend_24 = band24;
    }

    /// Sets both cores' FSK preamble length (`None` = driver default: 8× the IEEE length, for
    /// a duty-cycled receiver) and receiver power saving (FSKRPC). An always-on receiver can
    /// use a short preamble with power saving off. Applied on the next FSK configure.
    pub fn set_fsk_preamble(&mut self, octets: Option<u8>, rx_power_saving: bool) {
        self.trx_09
            .baseband()
            .set_fsk_preamble(octets, rx_power_saving);
        self.trx_24
            .baseband()
            .set_fsk_preamble(octets, rx_power_saving);
    }

    /// Configure the front-end control pads (RFn_PADFE) of the active band's core with the
    /// modes set by `set_frontend_pads`.
    pub fn setup_frontend_active(&mut self) -> Result<(), RadioError> {
        if self.is_subghz() {
            self.trx_09.radio().set_control_pad(self.frontend_09)?;
        } else {
            self.trx_24.radio().set_control_pad(self.frontend_24)?;
        }
        Ok(())
    }

    /// Read the radio state of the active band's core.
    pub fn read_state_active(&mut self) -> Result<RadioState, RadioError> {
        if self.is_subghz() {
            self.trx_09.radio().read_state()
        } else {
            self.trx_24.radio().read_state()
        }
    }

    fn cw_prepare<B: Band>(trx: &mut Transreceiver<B, I>, power: u8) -> Result<(), RadioError> {
        const T: core::time::Duration = core::time::Duration::from_millis(500);

        trx.radio().change_state(T, RadioState::TrxOff)?;
        trx.baseband().disable()?;

        let mut txc = RadioTransmitterConfig::default();
        txc.power = power;
        trx.radio().configure_transmitter(&txc)?;

        trx.radio().start_cw()?;
        trx.radio().change_state(T, RadioState::TrxPrep)?;
        trx.radio().send_command(RadioCommand::Tx)?;

        Ok(())
    }

    /// Start a continuous-wave carrier on the active band at the given power
    /// (PAC.TXPWR, 0..31). Sets the front-end mode and enters the TX state.
    pub fn cw_start_active(&mut self, power: u8) -> Result<(), RadioError> {
        self.setup_frontend_active()?;
        if self.is_subghz() {
            Self::cw_prepare(&mut self.trx_09, power)
        } else {
            Self::cw_prepare(&mut self.trx_24, power)
        }
    }

    /// Stop the CW carrier on the active band and return to TRXOFF.
    pub fn cw_stop_active(&mut self) -> Result<(), RadioError> {
        const T: core::time::Duration = core::time::Duration::from_millis(500);
        if self.is_subghz() {
            self.trx_09.radio().change_state(T, RadioState::TrxOff)?;
            self.trx_09.radio().stop_cw()?;
        } else {
            self.trx_24.radio().change_state(T, RadioState::TrxOff)?;
            self.trx_24.radio().stop_cw()?;
        }
        Ok(())
    }

    /// Configure the sub-GHz (Band09) core independently: tune, set OFDM/PHY,
    /// and set its front-end pads (`set_frontend_pads`). Used for dual-band operation
    /// where both cores must be set up without the single-active-freq gating.
    pub fn setup_subghz(
        &mut self,
        freq: &RadioConfig,
        modulation: &Modulation,
    ) -> Result<(), RadioError> {
        self.trx_09.set_frequency(freq)?;
        let cfg = self.trx_09.create_modulation_config(modulation);
        self.trx_09.configure(modulation, &cfg)?;
        self.trx_09.radio().set_control_pad(self.frontend_09)?;
        Ok(())
    }

    /// Configure the 2.4 GHz (Band24) core independently: tune, set OFDM/PHY,
    /// and set its front-end pads (`set_frontend_pads`).
    pub fn setup_band24(
        &mut self,
        freq: &RadioConfig,
        modulation: &Modulation,
    ) -> Result<(), RadioError> {
        self.trx_24.set_frequency(freq)?;
        let cfg = self.trx_24.create_modulation_config(modulation);
        self.trx_24.configure(modulation, &cfg)?;
        self.trx_24.radio().set_control_pad(self.frontend_24)?;
        Ok(())
    }

    /// Transmit a frame on BOTH transceiver cores with overlapping on-air time.
    ///
    /// Both cores are loaded and armed, then the `Tx` commands are issued
    /// back-to-back (microseconds apart over SPI), so the two transmissions
    /// genuinely overlap on air. Finally both cores are waited on for completion.
    ///
    /// Call [`setup_subghz`] and [`setup_band24`] once beforehand.
    pub fn transmit_both(
        &mut self,
        sub_ghz: &BasebandFrame,
        band24: &BasebandFrame,
    ) -> Result<(), RadioError> {
        const T: core::time::Duration = core::time::Duration::from_millis(500);

        // Arm both cores: prep state + loaded TX buffer + clear stale BB IRQs.
        self.trx_09.radio().change_state(T, RadioState::TrxPrep)?;
        self.trx_24.radio().change_state(T, RadioState::TrxPrep)?;
        self.trx_09.baseband().load_tx(sub_ghz)?;
        self.trx_24.baseband().load_tx(band24)?;
        self.trx_09.baseband().clear_irqs()?;
        self.trx_24.baseband().clear_irqs()?;

        // Fire both transmits back-to-back -> overlapping carriers.
        self.trx_09.radio().send_command(RadioCommand::Tx)?;
        self.trx_24.radio().send_command(RadioCommand::Tx)?;

        let txfe = crate::regs::BasebandInterrupt::TransmitterFrameEnd;
        let _ = self.trx_09.baseband().wait_irq(txfe, T);
        let _ = self.trx_24.baseband().wait_irq(txfe, T);

        Ok(())
    }

    /// Arm the active band for a *timed* transmit: enter TrxPrep, load the frame
    /// over SPI, and clear stale baseband IRQs. Do this BEFORE starting a timer,
    /// so the (slow, ~4 ms for 2 KB @ 4 MHz) frame-buffer write is excluded from
    /// the measured on-air duration.
    pub fn arm_tx_active(&mut self, frame: &BasebandFrame) -> Result<(), RadioError> {
        const T: core::time::Duration = core::time::Duration::from_millis(500);
        if self.is_subghz() {
            self.trx_09.radio().change_state(T, RadioState::TrxPrep)?;
            self.trx_09.baseband().load_tx(frame)?;
            self.trx_09.baseband().clear_irqs()?;
        } else {
            self.trx_24.radio().change_state(T, RadioState::TrxPrep)?;
            self.trx_24.baseband().load_tx(frame)?;
            self.trx_24.baseband().clear_irqs()?;
        }
        Ok(())
    }

    /// Issue the `Tx` command on the active band and block until the baseband
    /// signals transmit-frame-end (TXFE) or `timeout`. Returns `true` if TXFE
    /// was observed. The frame must already be loaded via [`arm_tx_active`].
    /// Time this call to obtain the true on-air frame duration.
    pub fn fire_tx_wait_active(
        &mut self,
        timeout: core::time::Duration,
    ) -> Result<bool, RadioError> {
        let txfe = crate::regs::BasebandInterrupt::TransmitterFrameEnd;
        if self.is_subghz() {
            self.trx_09.radio().send_command(RadioCommand::Tx)?;
            Ok(self.trx_09.baseband().wait_irq(txfe, timeout))
        } else {
            self.trx_24.radio().send_command(RadioCommand::Tx)?;
            Ok(self.trx_24.baseband().wait_irq(txfe, timeout))
        }
    }

    pub fn bb_receive(
        &mut self,
        frame: &mut BasebandFrame,
        timeout: core::time::Duration,
    ) -> Result<i8, RadioError> {
        if self.trx_09.check_band(self.freq_config.freq) {
            self.trx_09.bb_receive(frame, timeout)
        } else {
            self.trx_24.bb_receive(frame, timeout)
        }
    }

    pub fn read_rssi(&mut self) -> Result<i8, RadioError> {
        if self.trx_09.check_band(self.freq_config.freq) {
            self.trx_09.radio().read_rssi()
        } else {
            self.trx_24.radio().read_rssi()
        }
    }

    pub fn read_edv(&mut self) -> Result<i8, RadioError> {
        if self.trx_09.check_band(self.freq_config.freq) {
            self.trx_09.radio().read_edv()
        } else {
            self.trx_24.radio().read_edv()
        }
    }

    pub fn trx_09(&mut self) -> &mut Transreceiver<Band09, I> {
        &mut self.trx_09
    }

    pub fn trx_24(&mut self) -> &mut Transreceiver<Band24, I> {
        &mut self.trx_24
    }

    pub fn reset(&mut self) -> Result<(), RadioError> {
        self.trx_09.reset()?;
        self.trx_24.reset()?;

        Ok(())
    }

    pub fn part_number(&self) -> PartNumber {
        self.part_number
    }

    pub fn version(&self) -> u8 {
        self.version
    }

    pub fn name(&self) -> &'static str {
        self.name
    }
}
