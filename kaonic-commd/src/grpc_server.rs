use std::time::Instant;

use kaonic_ctrl::protocol::{ReceiveModule, TransmitModule};
use kaonic_radio::{platform::PlatformRadioFrame, radio::Radio};
use radio_common::{
    Accelerator, Antenna, RadioBand, RadioConfig,
    frequency::{BandwidthFilter, Hertz},
    modulation::{
        FskModIndex, FskModulation, FskSymbolRate, Modulation, OfdmBandwidthOption, OfdmMcs,
        OfdmModulation, QpskChipFrequency, QpskModulation, QpskRateMode,
    },
};
use tokio::sync::broadcast;
use tokio_stream::wrappers::ReceiverStream;
use tonic::{Request, Response, Status};

use crate::radio_server::{SharedModuleStats, SharedRadio};

pub mod kaonic {
    tonic::include_proto!("kaonic");
}

pub use kaonic::device_server::DeviceServer;
pub use kaonic::radio_server::RadioServer as GrpcRadioServer;

use kaonic::{
    Acceleration as ProtoAcceleration, Antenna as ProtoAntenna, AntennaRequest, Empty,
    InfoResponse, ModuleRequest, RadioAcceleration, RadioAntenna, RadioBand as ProtoRadioBand,
    RadioConfig as ProtoRadioConfig, RadioBandRange, RadioFilter, RadioFilterSelect, RadioFilters,
    RadioFrame as ProtoFrame, RadioModulation,
    RadioModulationFsk, RadioModulationOfdm, RadioModulationQpsk, ReceiveRequest, ReceiveResponse,
    StatisticsResponse, TransmitEventRequest, TransmitEventResponse, TransmitRequest,
    TransmitResponse, device_server::Device, radio_modulation::Modulation as ProtoModulation,
    radio_server::Radio as RadioTrait,
};

//***********************************************************************************************//
// Helpers — RadioFrame
//***********************************************************************************************//

fn frame_to_bytes(frame: &ProtoFrame) -> Vec<u8> {
    frame.data.to_vec()
}

fn bytes_to_frame(data: &[u8]) -> ProtoFrame {
    ProtoFrame {
        data: data.to_vec().into(),
    }
}

//***********************************************************************************************//
// Helpers — enum conversions (proto ↔ radio-common)
//***********************************************************************************************//

fn acceleration_from_proto(v: i32) -> Accelerator {
    match ProtoAcceleration::try_from(v) {
        Ok(ProtoAcceleration::Hardware) => Accelerator::Hardware,
        _ => Accelerator::Native,
    }
}

fn acceleration_to_proto(accelerator: &Accelerator) -> i32 {
    match accelerator {
        Accelerator::Native => ProtoAcceleration::Native as i32,
        Accelerator::Hardware => ProtoAcceleration::Hardware as i32,
    }
}

fn band_from_proto(v: i32) -> RadioBand {
    match ProtoRadioBand::try_from(v) {
        Ok(ProtoRadioBand::Band24) => RadioBand::Band24,
        _ => RadioBand::Band09,
    }
}

fn band_to_proto(band: &RadioBand) -> i32 {
    match band {
        RadioBand::Band09 => ProtoRadioBand::Band09 as i32,
        RadioBand::Band24 => ProtoRadioBand::Band24 as i32,
    }
}

fn antenna_from_proto(v: i32) -> Antenna {
    match ProtoAntenna::try_from(v) {
        Ok(ProtoAntenna::External) => Antenna::External,
        _ => Antenna::Internal,
    }
}

fn antenna_to_proto(antenna: &Antenna) -> i32 {
    match antenna {
        Antenna::Internal => ProtoAntenna::Internal as i32,
        Antenna::External => ProtoAntenna::External as i32,
    }
}

fn modulation_to_proto(module: i32, modulation: &Modulation) -> RadioModulation {
    let variant = match modulation {
        Modulation::Ofdm(o) => Some(ProtoModulation::Ofdm(RadioModulationOfdm {
            mcs: o.mcs.index() as u32,
            opt: o.opt.index() as u32,
            // PDT is derived from the bandwidth option; report the value actually used.
            pdt: o.opt.recommended_pdt() as u32,
            tx_power: o.tx_power as u32,
        })),
        Modulation::Qpsk(q) => Some(ProtoModulation::Qpsk(RadioModulationQpsk {
            chip_freq: q.fchip.index() as u32,
            rate_mode: q.mode.index() as u32,
            tx_power: q.tx_power as u32,
        })),
        Modulation::Fsk(fsk) => Some(ProtoModulation::Fsk(RadioModulationFsk {
            srate: fsk.srate.index() as u32,
            midx: fsk.mod_idx.midx() as u32,
            ..Default::default()
        })),
        Modulation::Off => None,
    };
    RadioModulation {
        module,
        modulation: variant,
    }
}

fn modulation_from_proto(req: &RadioModulation) -> Modulation {
    match &req.modulation {
        Some(ProtoModulation::Ofdm(o)) => Modulation::Ofdm(OfdmModulation {
            mcs: OfdmMcs::from_index(o.mcs as usize).unwrap_or(OfdmMcs::QpskC1_2),
            opt: OfdmBandwidthOption::from_index(o.opt as usize)
                .unwrap_or(OfdmBandwidthOption::Option1),
            // PDT is no longer a user parameter; it is derived from the bandwidth option.
            tx_power: u8::try_from(o.tx_power).unwrap_or(u8::MAX),
        }),
        Some(ProtoModulation::Qpsk(q)) => Modulation::Qpsk(QpskModulation {
            fchip: QpskChipFrequency::from_index(q.chip_freq as usize)
                .unwrap_or(QpskChipFrequency::Fchip100),
            mode: QpskRateMode::from_index(q.rate_mode as usize).unwrap_or(QpskRateMode::RateMode0),
            tx_power: u8::try_from(q.tx_power).unwrap_or(u8::MAX),
        }),
        // The FSK message has no tx_power field: the default is used (then capped to the board limit).
        Some(ProtoModulation::Fsk(f)) => Modulation::Fsk(FskModulation {
            srate: FskSymbolRate::from_index(f.srate as usize).unwrap_or(FskSymbolRate::K50),
            mod_idx: u8::try_from(f.midx)
                .ok()
                .and_then(FskModIndex::from_midx)
                .unwrap_or(FskModIndex::Full),
            ..Default::default()
        }),
        None => Modulation::Off,
    }
}

fn config_to_proto(module: i32, cfg: &RadioConfig) -> ProtoRadioConfig {
    ProtoRadioConfig {
        module,
        freq: cfg.freq.as_hz(),
        channel_spacing: cfg.channel_spacing.as_hz(),
        channel: cfg.channel as u32,
        bandwidth_filter: match cfg.bandwidth_filter {
            BandwidthFilter::Wide => 1,
            BandwidthFilter::Narrow => 0,
        },
    }
}

fn config_from_proto(req: &ProtoRadioConfig) -> RadioConfig {
    RadioConfig {
        freq: Hertz::new(req.freq),
        channel_spacing: Hertz::new(req.channel_spacing),
        channel: req.channel as u16,
        bandwidth_filter: match req.bandwidth_filter {
            1 => BandwidthFilter::Wide,
            _ => BandwidthFilter::Narrow,
        },
    }
}

//***********************************************************************************************//
// Device service
//***********************************************************************************************//

pub struct DeviceService {
    module_count: usize,
    serial: String,
    mtu: u32,
    version: &'static str,
    stats: Vec<SharedModuleStats>,
}

impl DeviceService {
    pub fn new(
        module_count: usize,
        serial: String,
        mtu: u32,
        stats: Vec<SharedModuleStats>,
    ) -> Self {
        Self {
            module_count,
            serial,
            mtu,
            version: env!("CARGO_PKG_VERSION"),
            stats,
        }
    }
}

#[tonic::async_trait]
impl Device for DeviceService {
    async fn get_info(&self, _: Request<Empty>) -> Result<Response<InfoResponse>, Status> {
        Ok(Response::new(InfoResponse {
            module_count: self.module_count as u32,
            serial: self.serial.clone(),
            mtu: self.mtu,
            version: self.version.to_string(),
        }))
    }

    async fn get_statistics(
        &self,
        request: Request<ModuleRequest>,
    ) -> Result<Response<StatisticsResponse>, Status> {
        use std::sync::atomic::Ordering;
        let idx = request.into_inner().module as usize;
        if idx >= self.stats.len() {
            return Err(Status::invalid_argument(format!(
                "module {} out of range",
                idx
            )));
        }
        let s = &self.stats[idx];
        Ok(Response::new(StatisticsResponse {
            rx_packets: s.rx_packets.load(Ordering::Relaxed),
            tx_packets: s.tx_packets.load(Ordering::Relaxed),
            rx_bytes: s.rx_bytes.load(Ordering::Relaxed),
            tx_bytes: s.tx_bytes.load(Ordering::Relaxed),
            rx_errors: s.rx_errors.load(Ordering::Relaxed),
            tx_errors: s.tx_errors.load(Ordering::Relaxed),
        }))
    }
}

//***********************************************************************************************//
// Radio service
//***********************************************************************************************//

pub struct RadioService {
    radios: Vec<SharedRadio>,
    module_rx_send: broadcast::Sender<Box<ReceiveModule>>,
    module_tx_send: broadcast::Sender<Box<TransmitModule>>,
}

impl RadioService {
    pub fn new(
        radios: Vec<SharedRadio>,
        module_rx_send: broadcast::Sender<Box<ReceiveModule>>,
        module_tx_send: broadcast::Sender<Box<TransmitModule>>,
    ) -> Self {
        Self {
            radios,
            module_rx_send,
            module_tx_send,
        }
    }

    fn module_index(&self, module: i32) -> Result<usize, Status> {
        if module < 0 || module as usize >= self.radios.len() {
            return Err(Status::invalid_argument(format!(
                "module {} out of range (have {})",
                module,
                self.radios.len()
            )));
        }
        Ok(module as usize)
    }
}

#[tonic::async_trait]
impl RadioTrait for RadioService {
    // ── GetConfig ───────────────────────────────────────────────────────────

    async fn get_config(
        &self,
        request: Request<ModuleRequest>,
    ) -> Result<Response<ProtoRadioConfig>, Status> {
        let module = request.into_inner().module;
        let idx = self.module_index(module)?;
        let cfg = self.radios[idx].lock().unwrap().get_config();
        Ok(Response::new(config_to_proto(module, &cfg)))
    }

    // ── SetConfig ───────────────────────────────────────────────────────────

    async fn set_config(
        &self,
        request: Request<ProtoRadioConfig>,
    ) -> Result<Response<Empty>, Status> {
        let req = request.into_inner();
        let idx = self.module_index(req.module)?;
        let cfg = config_from_proto(&req);
        self.radios[idx]
            .lock()
            .unwrap()
            .set_config(&cfg)
            .map_err(|e| Status::internal(format!("set_config: {:?}", e)))?;
        Ok(Response::new(Empty {}))
    }

    // ── GetModulation ───────────────────────────────────────────────────────

    async fn get_modulation(
        &self,
        request: Request<ModuleRequest>,
    ) -> Result<Response<RadioModulation>, Status> {
        let module = request.into_inner().module;
        let idx = self.module_index(module)?;
        let modulation = self.radios[idx].lock().unwrap().get_modulation();
        Ok(Response::new(modulation_to_proto(module, &modulation)))
    }

    // ── SetModulation ───────────────────────────────────────────────────────

    async fn set_modulation(
        &self,
        request: Request<RadioModulation>,
    ) -> Result<Response<Empty>, Status> {
        let req = request.into_inner();
        let idx = self.module_index(req.module)?;
        let modulation = modulation_from_proto(&req);
        self.radios[idx]
            .lock()
            .unwrap()
            .set_modulation(&modulation)
            .map_err(|e| Status::internal(format!("set_modulation: {:?}", e)))?;
        Ok(Response::new(Empty {}))
    }

    // ── GetAcceleration ───────────────────────────────────────────────────────

    async fn get_acceleration(
        &self,
        request: Request<ModuleRequest>,
    ) -> Result<Response<RadioAcceleration>, Status> {
        let module = request.into_inner().module;
        let idx = self.module_index(module)?;
        let accelerator = self.radios[idx].lock().unwrap().get_accelerator();
        Ok(Response::new(RadioAcceleration {
            module,
            acceleration: acceleration_to_proto(&accelerator),
        }))
    }

    // ── SetAcceleration ───────────────────────────────────────────────────────

    async fn set_acceleration(
        &self,
        request: Request<RadioAcceleration>,
    ) -> Result<Response<Empty>, Status> {
        let req = request.into_inner();
        let idx = self.module_index(req.module)?;
        let accelerator = acceleration_from_proto(req.acceleration);
        self.radios[idx]
            .lock()
            .unwrap()
            .set_accelerator(&accelerator)
            .map_err(|e| Status::internal(format!("set_acceleration: {:?}", e)))?;
        Ok(Response::new(Empty {}))
    }

    // ── GetAntenna ────────────────────────────────────────────────────────────

    async fn get_antenna(
        &self,
        request: Request<AntennaRequest>,
    ) -> Result<Response<RadioAntenna>, Status> {
        let req = request.into_inner();
        let idx = self.module_index(req.module)?;
        let band = band_from_proto(req.band);
        let antenna = self.radios[idx].lock().unwrap().get_antenna(band);
        Ok(Response::new(RadioAntenna {
            module: req.module,
            band: req.band,
            antenna: antenna_to_proto(&antenna),
        }))
    }

    // ── SetAntenna ────────────────────────────────────────────────────────────

    async fn set_antenna(
        &self,
        request: Request<RadioAntenna>,
    ) -> Result<Response<Empty>, Status> {
        let req = request.into_inner();
        let idx = self.module_index(req.module)?;
        let band = band_from_proto(req.band);
        let antenna = antenna_from_proto(req.antenna);
        self.radios[idx]
            .lock()
            .unwrap()
            .set_antenna(band, antenna)
            .map_err(|e| Status::internal(format!("set_antenna: {:?}", e)))?;
        Ok(Response::new(Empty {}))
    }

    // ── GetFilters ────────────────────────────────────────────────────────────

    async fn get_filters(
        &self,
        request: Request<ModuleRequest>,
    ) -> Result<Response<RadioFilters>, Status> {
        let req = request.into_inner();
        let idx = self.module_index(req.module)?;
        let (state, ranges) = {
            let radio = self.radios[idx].lock().unwrap();
            (radio.get_filter(), radio.band_ranges())
        };
        Ok(Response::new(RadioFilters {
            module: req.module,
            filters: state
                .filters
                .iter()
                .map(|filter| RadioFilter {
                    label: filter.label.to_string(),
                    min_khz: filter.min_khz,
                    max_khz: filter.max_khz,
                })
                .collect(),
            selected: state.selected.map(u32::from),
            active: state.active.map(u32::from),
            ranges: [(RadioBand::Band09, ranges.sub_ghz), (RadioBand::Band24, ranges.band_24)]
                .into_iter()
                .filter_map(|(band, range)| {
                    range.map(|range| RadioBandRange {
                        band: band_to_proto(&band),
                        min_khz: range.min_khz,
                        max_khz: range.max_khz,
                    })
                })
                .collect(),
        }))
    }

    // ── SetFilter ─────────────────────────────────────────────────────────────

    async fn set_filter(
        &self,
        request: Request<RadioFilterSelect>,
    ) -> Result<Response<Empty>, Status> {
        let req = request.into_inner();
        let idx = self.module_index(req.module)?;
        let filter = match req.filter {
            Some(index) => Some(
                u8::try_from(index)
                    .map_err(|_| Status::invalid_argument("set_filter: no such filter"))?,
            ),
            None => None,
        };
        self.radios[idx]
            .lock()
            .unwrap()
            .set_filter(filter)
            .map_err(|e| Status::invalid_argument(format!("set_filter: {:?}", e)))?;
        Ok(Response::new(Empty {}))
    }

    // ── Transmit ────────────────────────────────────────────────────────────

    async fn transmit(
        &self,
        request: Request<TransmitRequest>,
    ) -> Result<Response<TransmitResponse>, Status> {
        let req = request.into_inner();
        let idx = self.module_index(req.module)?;
        let frame = req
            .frame
            .ok_or_else(|| Status::invalid_argument("missing frame"))?;
        let bytes = frame_to_bytes(&frame);

        let start = Instant::now();
        let tx_frame = PlatformRadioFrame::new_from_slice(&bytes);
        self.radios[idx]
            .lock()
            .unwrap()
            .transmit(&tx_frame)
            .map_err(|e| Status::internal(format!("transmit: {:?}", e)))?;
        let _ = self.module_tx_send.send(Box::new(TransmitModule {
            module: idx,
            frame: kaonic_ctrl::protocol::RadioFrame::new_from_frame(&tx_frame),
        }));

        Ok(Response::new(TransmitResponse {
            latency: start.elapsed().as_micros() as u32,
        }))
    }

    // ── ReceiveStream ────────────────────────────────────────────────────────

    type ReceiveStreamStream = ReceiverStream<Result<ReceiveResponse, Status>>;

    async fn receive_stream(
        &self,
        request: Request<ReceiveRequest>,
    ) -> Result<Response<Self::ReceiveStreamStream>, Status> {
        let req = request.into_inner();
        let idx = self.module_index(req.module)?;
        let proto_module = req.module;

        let mut rx = self.module_rx_send.subscribe();
        let (tx, stream_recv) = tokio::sync::mpsc::channel(16);

        tokio::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(msg) => {
                        if msg.module != idx {
                            continue;
                        }
                        let resp = ReceiveResponse {
                            module: proto_module,
                            frame: Some(bytes_to_frame(msg.frame.as_slice())),
                            rssi: msg.rssi as i32,
                            latency: 0,
                        };
                        if tx.send(Ok(resp)).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        });

        Ok(Response::new(ReceiverStream::new(stream_recv)))
    }

    type TransmitEventStreamStream = ReceiverStream<Result<TransmitEventResponse, Status>>;

    async fn transmit_event_stream(
        &self,
        request: Request<TransmitEventRequest>,
    ) -> Result<Response<Self::TransmitEventStreamStream>, Status> {
        let req = request.into_inner();
        let idx = self.module_index(req.module)?;
        let proto_module = req.module;

        let mut rx = self.module_tx_send.subscribe();
        let (tx, stream_recv) = tokio::sync::mpsc::channel(16);

        tokio::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(msg) => {
                        if msg.module != idx {
                            continue;
                        }
                        let resp = TransmitEventResponse {
                            module: proto_module,
                            frame: Some(bytes_to_frame(msg.frame.as_slice())),
                            latency: 0,
                        };
                        if tx.send(Ok(resp)).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        });

        Ok(Response::new(ReceiverStream::new(stream_recv)))
    }
}
