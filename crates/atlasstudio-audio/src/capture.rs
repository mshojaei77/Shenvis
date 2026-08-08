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
    /// The audio device was disconnected or became unavailable during capture.
    ///
    /// This is distinct from a generic CPAL error: the caller should attempt
    /// hot-plug recovery (reopen on the system default) rather than stopping
    /// dictation entirely (TODO 63).
    #[error("device disconnected")]
    DeviceDisconnected,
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

/// Which device a capture stream actually opened, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedDevice {
    /// Name of the device actually in use.
    pub name: String,
    /// The preference that was asked for, when one was given.
    pub requested: Option<String>,
    /// True when `requested` was unavailable and the system default was used.
    ///
    /// The caller must **not** rewrite the stored preference in this case: a USB
    /// microphone that is merely unplugged should still be selected when it comes
    /// back, and silently overwriting the preference would lose the user's choice
    /// the first time they undocked.
    pub fell_back: bool,
}

/// Open a capture stream, falling back to the system default when the requested
/// device is unavailable.
///
/// A saved microphone that is currently absent (unplugged, disabled, renamed by a
/// driver update) must not stop dictation — it degrades to the default input and
/// reports the substitution so the UI can say so.
pub fn open_capture_stream_with_fallback(
    device_name: Option<&str>,
    producer: HeapProd<f32>,
) -> Result<(cpal::Stream, Receiver<CaptureError>, u32, OpenedDevice), CaptureError> {
    let host = cpal::default_host();

    // Resolve the preference first so the fallback decision is explicit rather
    // than a side effect of an error path.
    let (device, fell_back) = match device_name {
        Some(requested) => match find_input_device(&host, requested) {
            Some(d) => (d, false),
            None => (
                host.default_input_device().ok_or(CaptureError::NoDevice)?,
                true,
            ),
        },
        None => (
            host.default_input_device().ok_or(CaptureError::NoDevice)?,
            false,
        ),
    };

    let name = device.name().unwrap_or_else(|_| "default".into());
    let (stream, err_rx, sample_rate) = build_stream(device, producer)?;
    Ok((
        stream,
        err_rx,
        sample_rate,
        OpenedDevice {
            name,
            requested: device_name.map(str::to_string),
            fell_back,
        },
    ))
}

fn find_input_device(host: &cpal::Host, name: &str) -> Option<cpal::Device> {
    host.input_devices()
        .ok()?
        .find(|d| d.name().map(|n| n == name).unwrap_or(false))
}

/// Open a capture stream. `on_frames` receives mono f32 blocks on the audio
/// thread; the callback must only push into a bounded buffer (use the
/// producer half of an `AudioRingBuffer`). Returns the live stream, an error
/// receiver, and the device sample rate (needed to build the resampler).
///
/// Fails with [`CaptureError::NoDevice`] when a *named* device is missing. Use
/// [`open_capture_stream_with_fallback`] when an absent preference should degrade
/// to the default instead.
pub fn open_capture_stream(
    device_name: Option<&str>,
    producer: HeapProd<f32>,
) -> Result<(cpal::Stream, Receiver<CaptureError>, u32), CaptureError> {
    let host = cpal::default_host();
    let device = match device_name {
        Some(name) => find_input_device(&host, name).ok_or(CaptureError::NoDevice)?,
        None => host.default_input_device().ok_or(CaptureError::NoDevice)?,
    };
    build_stream(device, producer)
}

/// Map a CPAL stream error to our typed variant so the worker can
/// distinguish device disconnection from transient backend glitches (TODO 63).
fn map_stream_error(err: cpal::StreamError) -> CaptureError {
    match err {
        cpal::StreamError::DeviceNotAvailable => CaptureError::DeviceDisconnected,
        cpal::StreamError::BackendSpecific { err } => CaptureError::Cpal(err.to_string()),
    }
}

/// Shared stream construction for both entry points.
fn build_stream(
    device: cpal::Device,
    producer: HeapProd<f32>,
) -> Result<(cpal::Stream, Receiver<CaptureError>, u32), CaptureError> {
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
                    let _ = err_tx.send(map_stream_error(err));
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
                    let _ = err_tx.send(map_stream_error(err));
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
                    let _ = err_tx.send(map_stream_error(err));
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
                    let _ = err_tx.send(map_stream_error(err));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ring::AudioRingBuffer;

    /// True when the host has any input device; most of these tests are
    /// meaningless on a machine with no microphone (CI containers).
    fn has_input() -> bool {
        cpal::default_host().default_input_device().is_some()
    }

    #[test]
    fn a_named_device_that_does_not_exist_is_an_error_without_fallback() {
        let ring = AudioRingBuffer::new(1_024);
        let (producer, _c) = ring.into_parts();
        // `cpal::Stream` is not `Debug`, so the Ok arm cannot be unwrapped in a
        // message; match instead.
        match open_capture_stream(Some("Nonexistent Device 9000"), producer) {
            Err(CaptureError::NoDevice) => {}
            Err(other) => panic!("expected NoDevice, got {other}"),
            Ok(_) => panic!("a nonexistent device must not open a stream"),
        }
    }

    #[test]
    fn an_absent_named_device_falls_back_and_says_so() {
        if !has_input() {
            eprintln!("skipped: no input device on this host");
            return;
        }
        let ring = AudioRingBuffer::new(48_000);
        let (producer, _c) = ring.into_parts();
        let (stream, _err, rate, opened) =
            open_capture_stream_with_fallback(Some("Nonexistent Device 9000"), producer).unwrap();

        assert!(opened.fell_back, "must report the substitution");
        assert_eq!(
            opened.requested.as_deref(),
            Some("Nonexistent Device 9000"),
            "the requested name is echoed back so the UI can name it"
        );
        assert_ne!(
            opened.name, "Nonexistent Device 9000",
            "the opened device is a real one"
        );
        assert!(rate > 0);
        drop(stream);
    }

    #[test]
    fn an_available_device_is_not_reported_as_a_fallback() {
        if !has_input() {
            eprintln!("skipped: no input device on this host");
            return;
        }
        let Some(default_name) = list_devices()
            .into_iter()
            .find(|d| d.is_default)
            .map(|d| d.name)
        else {
            eprintln!("skipped: no default input device");
            return;
        };
        let ring = AudioRingBuffer::new(48_000);
        let (producer, _c) = ring.into_parts();
        let (stream, _err, _rate, opened) =
            open_capture_stream_with_fallback(Some(&default_name), producer).unwrap();
        assert!(!opened.fell_back, "an available device is not a fallback");
        assert_eq!(opened.name, default_name);
        drop(stream);
    }

    #[test]
    fn no_preference_is_not_a_fallback() {
        if !has_input() {
            eprintln!("skipped: no input device on this host");
            return;
        }
        let ring = AudioRingBuffer::new(48_000);
        let (producer, _c) = ring.into_parts();
        let (stream, _err, _rate, opened) =
            open_capture_stream_with_fallback(None, producer).unwrap();
        // Using the default *because none was requested* is not a substitution;
        // conflating the two would show the user a spurious warning every launch.
        assert!(!opened.fell_back);
        assert_eq!(opened.requested, None);
        drop(stream);
    }

    /// DeviceDisconnected maps from CPAL's DeviceNotAvailable so the worker
    /// can distinguish hot-plug events from generic backend errors (TODO 63).
    #[test]
    fn device_not_available_maps_to_disconnected() {
        let mapped = super::map_stream_error(cpal::StreamError::DeviceNotAvailable);
        assert!(
            matches!(mapped, CaptureError::DeviceDisconnected),
            "DeviceNotAvailable must map to DeviceDisconnected, got {mapped:?}"
        );
    }

    /// Backend-specific errors stay as Cpal strings, not DeviceDisconnected.
    #[test]
    fn backend_specific_maps_to_cpal() {
        let err = cpal::StreamError::BackendSpecific {
            err: cpal::BackendSpecificError {
                description: "test error".into(),
            },
        };
        let mapped = super::map_stream_error(err);
        match mapped {
            CaptureError::Cpal(msg) => assert!(msg.contains("test error")),
            other => panic!("expected Cpal, got {other:?}"),
        }
    }
}
