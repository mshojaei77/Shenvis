//! Bounded lock-free SPSC audio ring buffer (TODO 51) with overflow metric.
//! Wraps the `ringbuf` crate; the CPAL callback pushes, the audio worker pops.

use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};
use std::sync::atomic::{AtomicU64, Ordering};

pub struct AudioRingBuffer {
    producer: HeapProd<f32>,
    consumer: HeapCons<f32>,
    overflowed: AtomicU64,
}

impl AudioRingBuffer {
    /// Capacity in frames. 16 kHz mono -> 2 seconds = 32_000 frames.
    pub fn new(capacity: usize) -> Self {
        let rb = HeapRb::<f32>::new(capacity);
        let (producer, consumer) = rb.split();
        Self {
            producer,
            consumer,
            overflowed: AtomicU64::new(0),
        }
    }

    /// Push a block of frames. Returns the number of frames actually written;
    /// increments the overflow counter for the dropped tail.
    pub fn push(&mut self, frames: &[f32]) -> usize {
        let written = self.producer.push_slice(frames);
        if written < frames.len() {
            self.overflowed
                .fetch_add((frames.len() - written) as u64, Ordering::Relaxed);
        }
        written
    }

    /// Pop up to `out.len()` frames. Returns the number actually read.
    pub fn pop(&mut self, out: &mut [f32]) -> usize {
        self.consumer.pop_slice(out)
    }

    pub fn available(&self) -> usize {
        self.consumer.occupied_len()
    }

    pub fn overflow_count(&self) -> u64 {
        self.overflowed.load(Ordering::Relaxed)
    }

    pub fn is_empty(&self) -> bool {
        self.consumer.is_empty()
    }

    /// Split into the raw producer (for the CPAL callback) and consumer
    /// (for the audio worker thread).
    pub fn into_parts(self) -> (HeapProd<f32>, HeapCons<f32>) {
        (self.producer, self.consumer)
    }
}

/// Owning wrapper over the producer half.
///
/// Lets crates that do not depend on `ringbuf` (the CLI, tests) feed a ring —
/// e.g. to drive the recorder from generated audio — without importing the
/// `ringbuf` traits or pinning its version.
pub struct RingProducer {
    inner: HeapProd<f32>,
}

impl RingProducer {
    pub fn new(inner: HeapProd<f32>) -> Self {
        Self { inner }
    }

    /// Push what fits; returns the number of frames written (0 when full).
    pub fn push(&mut self, frames: &[f32]) -> usize {
        self.inner.push_slice(frames)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_pop_roundtrip() {
        let mut rb = AudioRingBuffer::new(16);
        assert!(rb.is_empty());
        let data: Vec<f32> = (0..16).map(|i| i as f32).collect();
        assert_eq!(rb.push(&data), 16);
        assert_eq!(rb.available(), 16);
        let mut out = vec![0f32; 16];
        assert_eq!(rb.pop(&mut out), 16);
        assert_eq!(out, data);
        assert!(rb.is_empty());
        assert_eq!(rb.overflow_count(), 0);
    }

    #[test]
    fn overflow_is_counted_and_bounded() {
        let mut rb = AudioRingBuffer::new(8);
        rb.push(&[1.0; 8]);
        rb.push(&[2.0; 8]); // full -> drops 8, counts overflow
        assert_eq!(rb.available(), 8);
        assert_eq!(rb.overflow_count(), 8);
    }
}
