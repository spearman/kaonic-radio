use crate::baseband::{Baseband, BasebandAutoMode, BasebandFrame};
use crate::bus::Bus;
use crate::error::RadioError;
use crate::modulation::{self};
use radio_common::{Hertz, RadioChannel, RadioConfig};

use crate::radio::{Band, Radio, RadioState, RadioTransreceiverConfig};
use crate::regs::{
    self, BasebandInterrupt, BasebandInterruptMask, RadioInterruptMask, RegisterAddress,
};

/// A frame received by [`Transreceiver::bb_receive_timed`].
#[derive(Debug, Clone, Copy)]
pub struct RxTimed {
    /// Last-packet RSSI in dBm.
    pub rssi: i8,
    /// The caller's clock when the frame end (RXFE) was seen.
    pub rxfe: u64,
    /// RXFE was seen while waiting, so `rxfe` is accurate. False if it was already pending.
    pub live: bool,
}

#[derive(Debug)]
pub struct Band09;
#[derive(Debug)]
pub struct Band24;

/// sub-GHz Band
impl Band for Band09 {
    const RADIO_ADDRESS: RegisterAddress = regs::RG_RF09_BASE_ADDRESS;
    const BASEBAND_ADDRESS: RegisterAddress = regs::RG_BBC0_BASE_ADDRESS;
    const BASEBAND_FRAME_BUFFER_ADDRESS: RegisterAddress = regs::RG_BBC0_FRAME_BUFFER_ADDRESS;
    const RADIO_IRQ_ADDRESS: RegisterAddress = regs::RG_RF09_IRQS;
    const BASEBAND_IRQ_ADDRESS: RegisterAddress = regs::RG_BBC0_IRQS;
    const MIN_FREQUENCY: Hertz = Hertz::new(389_500_000);
    const MAX_FREQUENCY: Hertz = Hertz::new(1_020_000_000);
    const FREQUENCY_OFFSET: Hertz = Hertz::new(0);
    const MAX_CHANNEL: RadioChannel = 255;
}

impl Band for Band24 {
    const RADIO_ADDRESS: RegisterAddress = regs::RG_RF24_BASE_ADDRESS;
    const BASEBAND_ADDRESS: RegisterAddress = regs::RG_BBC1_BASE_ADDRESS;
    const BASEBAND_FRAME_BUFFER_ADDRESS: RegisterAddress = regs::RG_BBC1_FRAME_BUFFER_ADDRESS;
    const RADIO_IRQ_ADDRESS: RegisterAddress = regs::RG_RF24_IRQS;
    const BASEBAND_IRQ_ADDRESS: RegisterAddress = regs::RG_BBC1_IRQS;
    const MIN_FREQUENCY: Hertz = Hertz::new(2_400_000_000);
    const MAX_FREQUENCY: Hertz = Hertz::new(2_483_500_000);
    const FREQUENCY_OFFSET: Hertz = Hertz::new(1_500_000_000);
    const MAX_CHANNEL: RadioChannel = 511;
}

#[derive(Debug)]
pub struct Transreceiver<B: Band, I: Bus + Clone> {
    radio: Radio<B, I>,
    baseband: Baseband<B, I>,
}

const CHANGE_STATE_DURATION: core::time::Duration = core::time::Duration::from_millis(500);

impl<B: Band, I: Bus + Clone> Transreceiver<B, I> {
    pub(crate) fn new(bus: I) -> Self {
        let trx = Self {
            radio: Radio::<B, I>::new(bus.clone()),
            baseband: Baseband::<B, I>::new(bus.clone()),
        };

        trx
    }

    pub fn set_frequency(&mut self, config: &RadioConfig) -> Result<(), RadioError> {
        self.radio
            .change_state(CHANGE_STATE_DURATION, RadioState::TrxOff)?;

        self.radio.set_frequency(config)?;

        self.radio.receive()?;

        Ok(())
    }

    /// Fast FHSS retune: stay in TXPREP, write channel, wait TRXRDY, return to RX.
    pub fn retune_frequency(
        &mut self,
        config: &RadioConfig,
        channel_only: bool,
    ) -> Result<(), RadioError> {
        self.radio.retune_frequency(config, channel_only, true)
    }

    pub const fn check_band(&self, freq: Hertz) -> bool {
        Radio::<B, I>::check_band(freq)
    }

    pub fn setup_irq(
        &mut self,
        radio_irq: RadioInterruptMask,
        baseband_irq: BasebandInterruptMask,
    ) -> Result<(), RadioError> {
        self.radio.setup_irq(radio_irq)?;
        self.baseband.setup_irq(baseband_irq)?;

        let _ = self.radio.clear_irqs()?;
        let _ = self.baseband.clear_irqs()?;

        Ok(())
    }

    pub fn disable_irqs(&mut self) -> Result<(), RadioError> {
        self.radio.setup_irq(RadioInterruptMask::new().build())?;
        self.baseband
            .setup_irq(BasebandInterruptMask::new().build())?;

        let _ = self.radio.clear_irqs()?;
        let _ = self.baseband.clear_irqs()?;

        Ok(())
    }

    pub fn bb_transmit(&mut self, frame: &BasebandFrame) -> Result<(), RadioError> {
        self.radio
            .change_state(CHANGE_STATE_DURATION, RadioState::TrxPrep)?;

        self.baseband.load_tx(frame)?;

        self.radio.send_command(crate::radio::RadioCommand::Tx)?;

        if let Some(irqs) = self.radio.wait_any_irq(
            RadioInterruptMask::new()
                .add_irq(regs::RadioInterrupt::TransceiverReady)
                .add_irq(regs::RadioInterrupt::TransceiverError)
                .build(),
            core::time::Duration::from_millis(500),
        ) {
            if irqs.has_irq(regs::RadioInterrupt::TransceiverReady) {}
        }

        Ok(())
    }

    pub fn measure_ed(&mut self) -> Result<i8, RadioError> {
        self.radio
            .set_ed_mode(crate::radio::EnergyDetectionMode::Single)?;

        if let Some(_) = self.radio.wait_irq(
            RadioInterruptMask::new()
                .add_irq(regs::RadioInterrupt::EnergyDetectionCompletion)
                .build(),
            core::time::Duration::from_millis(100),
        ) {
            self.radio.read_edv()
        } else {
            Err(RadioError::Timeout)
        }
    }

    pub fn bb_transmit_cca(&mut self, frame: &BasebandFrame) -> Result<(), RadioError> {
        // NOTE: 6.15.5 Clear Channel Assessment with Automatic Transmit (CCATX)

        // NOTE: It is recommended disabling the baseband (set PC.BBEN to 0) to avoid that the
        // baseband decodes/receives any frame during the ED measurement.
        self.baseband.disable()?;

        self.baseband.load_tx(frame)?;

        self.radio
            .change_state(CHANGE_STATE_DURATION, RadioState::Rx)?;

        // NOTE: Do not use procedure CCATX together with procedure Transmit and Switch to Receive (TX2RX)
        self.baseband.set_auto_mode(BasebandAutoMode {
            cca_tx: true,
            auto_rx: false,
            ..Default::default()
        })?;

        // TODO: provide EDT value in params
        self.baseband.set_auto_edt(-50)?;

        self.radio.clear_irqs()?;

        self.radio
            .set_ed_mode(crate::radio::EnergyDetectionMode::Single)?;

        let mut transmitted = false;

        if let Some(irqs) = self.radio.wait_any_irq(
            RadioInterruptMask::new()
                .add_irq(regs::RadioInterrupt::TransceiverReady)
                .add_irq(regs::RadioInterrupt::TransceiverError)
                .build(),
            core::time::Duration::from_millis(500),
        ) {
            if irqs.has_irq(regs::RadioInterrupt::TransceiverError) {
                // NOTE: If the baseband has been disabled for the measurement period and the
                // channel has assessed as busy, the baseband needs to be enabled again by setting
                // PC.BBEN to 1.
                self.baseband.enable()?;
            }

            if irqs.has_irq(regs::RadioInterrupt::TransceiverReady) {
                transmitted = true;
            }
        }

        if transmitted {
            Ok(())
        } else {
            Err(RadioError::Timeout)
        }
    }

    /// Receive one frame. Returns last-packet RSSI in dBm (read before buffer unload).
    pub fn bb_receive(
        &mut self,
        frame: &mut BasebandFrame,
        timeout: core::time::Duration,
    ) -> Result<i8, RadioError> {
        if self
            .baseband
            .wait_irq(BasebandInterrupt::ReceiverFrameEnd, timeout)
        {
            let rssi = self.read_rx_rssi_dbm();
            self.baseband.load_rx(frame)?;
            Ok(rssi)
        } else {
            Err(RadioError::Timeout)
        }
    }

    /// [`bb_receive`](Self::bb_receive), also timing the frame end (RXFE) with the caller's
    /// clock: `now` is read the moment RXFE is seen, before the frame is read out. If RXFE was
    /// already pending when called, the frame ended earlier at an unknown time and the result
    /// isn't `live`.
    pub fn bb_receive_timed(
        &mut self,
        frame: &mut BasebandFrame,
        timeout: core::time::Duration,
        mut now: impl FnMut() -> u64,
    ) -> Result<RxTimed, RadioError> {
        let live = !self
            .baseband
            .irq_pending(BasebandInterrupt::ReceiverFrameEnd)?;
        if !self
            .baseband
            .wait_irq(BasebandInterrupt::ReceiverFrameEnd, timeout)
        {
            return Err(RadioError::Timeout);
        }
        let rxfe = now();
        let rssi = self.read_rx_rssi_dbm();
        self.baseband.load_rx(frame)?;
        Ok(RxTimed { rssi, rxfe, live })
    }

    /// RSSI from RFXX register; EDV/raw fallbacks when register is stale (127).
    fn read_rx_rssi_dbm(&mut self) -> i8 {
        if let Ok(v) = self.radio.read_rssi() {
            return v;
        }
        if let Ok(raw) = self.radio.read_rssi_raw() {
            if raw < 127 {
                return Radio::<B, I>::rssi_dbm_from_raw(raw);
            }
        }
        if let Ok(edv) = self.radio.read_edv() {
            if edv < 0 {
                return edv;
            }
        }
        i8::MIN
    }

    pub fn start_receive(&mut self) -> Result<(), RadioError> {
        self.radio.receive()
    }

    pub fn update_irqs(&mut self) -> Result<(), RadioError> {
        self.radio.update_irqs()?;
        self.baseband.update_irqs()?;

        Ok(())
    }

    pub fn configure(
        &mut self,
        modulation: &modulation::Modulation,
        trx_config: &RadioTransreceiverConfig,
    ) -> Result<(), RadioError> {
        self.radio
            .change_state(CHANGE_STATE_DURATION, RadioState::TrxOff)?;

        self.baseband.disable()?;

        self.radio.configure_transreceiver(&trx_config)?;

        self.baseband.configure(modulation)?;

        self.baseband.enable()?;

        self.radio.update_frequency()?;

        self.radio.receive()?;

        Ok(())
    }

    pub fn reset(&mut self) -> Result<(), RadioError> {
        self.radio.reset()?;

        self.disable_irqs()?;

        Ok(())
    }

    pub fn radio(&mut self) -> &mut Radio<B, I> {
        &mut self.radio
    }

    pub fn baseband(&mut self) -> &mut Baseband<B, I> {
        &mut self.baseband
    }
}
