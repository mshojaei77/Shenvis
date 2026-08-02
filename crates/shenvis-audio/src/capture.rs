//! Microphone capture via CPAL (TODOs 46–50).
//!
//! The CPAL data callback is realtime: it converts samples to f32, downmixes
//! to mono, and pushes into the caller-provided bounded ring buffer — no
//! allocation, no blocking, no logging (ADR-0002).

use std::sync::mpsc::{channel, Receiver};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use ringbuf::traits::Producer;
use ringbuf::HeapProd;
use serde::Serialize;

use crate::convert::{downmix_to_mono, i16_to_f32, i32_to_f32, u16_to_f32};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub name: String,
    pub is_default: bool,
    pub channels: u16,
    pub sample_rate: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum CaptureError {
    #[error("no input device available")]
    NoDevice,
    #[error("no supported stream config: {0}")]
    NoConfig(String),
    #[error("cpal error: {0}")]
    Cpal(String),
}

/// Enumerate input devices with their current default config (TODO 46–47).
pub fn list_devices() -> Vec<DeviceInfo> {
    let host = cpal::default_host();
    let default_name = host
        .default_input_device()
        .map(|d| d.name().unwrap_or_else(|_| "default".into()));

    host.input_devices()
        .map(|devs| {
            devs.filter_map(|d| {
                let name = d.name().ok()?;
                let cfg = d.default_input_config().ok()?;
                Some(DeviceInfo {
                    is_default: Some(name.clone()) == default_name,
                    name,
                    channels: cfg.channels(),
                    sample_rate: cfg.sample_rate().0,
                })
            })
            .collect()
        })
        .unwrap_or_default()
}

/// Open a capture stream. `on_frames` receives mono f32 blocks on the audio
/// thread; the callback must only push into a bounded buffer (use the
/// producer half of an `AudioRingBuffer`). Returns the live stream, an error
/// receiver, and the device sample rate (needed to build the resampler).
pub fn open_capture_stream(
    device_name: Option<&str>,
    producer: HeapProd<f32>,
) -> Result<(cpal::Stream, Receiver<CaptureError>, u32), CaptureError> {
    let host = cpal::default_host();
    let device = match device_name {
        Some(name) => host
            .input_devices()
            .map_err(|e| CaptureError::Cpal(e.to_string()))?
            .find(|d| d.name().map(|n| n == name).unwrap_or(false))
            .ok_or(CaptureError::NoDevice)?,
        None => host.default_input_device().ok_or(CaptureError::NoDevice)?,
    };

    let config = device
        .default_input_config()
        .map_err(|e| CaptureError::NoConfig(e.to_string()))?;
    let channels = config.channels() as usize;
    let sample_rate = config.sample_rate().0;
    let sample_format = config.sample_format();

    let (err_tx, err_rx) = channel();
    let mut producer = producer;

    let stream = match sample_format {
        cpal::SampleFormat::F32 => device
            .build_input_stream(
                &config.into(),
                move |data: &[f32], _| {
                    let mono = downmix_to_mono(data, channels);
                    let _ = producer.push_slice(&mono);
                },
                move |err| {
                    let _ = err_tx.send(CaptureError::Cpal(err.to_string()));
                },
                None,
            )
            .map_err(|e| CaptureError::Cpal(e.to_string()))?,
        cpal::SampleFormat::I16 => device
            .build_input_stream(
                &config.into(),
                move |data: &[i16], _| {
                    let f = i16_to_f32(data);
                    let mono = downmix_to_mono(&f, channels);
                    let _ = producer.push_slice(&mono);
                },
                move |err| {
                    let _ = err_tx.send(CaptureError::Cpal(err.to_string()));
                },
                None,
            )
            .map_err(|e| CaptureError::Cpal(e.to_string()))?,
        cpal::SampleFormat::U16 => device
            .build_input_stream(
                &config.into(),
                move |data: &[u16], _| {
                    let f = u16_to_f32(data);
                    let mono = downmix_to_mono(&f, channels);
                    let _ = producer.push_slice(&mono);
                },
                move |err| {
                    let _ = err_tx.send(CaptureError::Cpal(err.to_string()));
                },
                None,
            )
            .map_err(|e| CaptureError::Cpal(e.to_string()))?,
        cpal::SampleFormat::I32 => device
            .build_input_stream(
                &config.into(),
                move |data: &[i32], _| {
                    let f = i32_to_f32(data);
                    let mono = downmix_to_mono(&f, channels);
                    let _ = producer.push_slice(&mono);
                },
                move |err| {
                    let _ = err_tx.send(CaptureError::Cpal(err.to_string()));
                },
                None,
            )
            .map_err(|e| CaptureError::Cpal(e.to_string()))?,
        other => {
            return Err(CaptureError::NoConfig(format!(
                "unsupported sample format {other:?}"
            )))
        }
    };

    stream
        .play()
        .map_err(|e| CaptureError::Cpal(e.to_string()))?;
    Ok((stream, err_rx, sample_rate))
}
