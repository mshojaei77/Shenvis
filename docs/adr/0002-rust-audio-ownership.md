# ADR-0002: Rust audio ownership — realtime callback isolation

- **Status:** Accepted
- **Date:** 2026-08-02
- **TODO:** 19 (required ADR), 50–51 (capture stream, ring buffer)

## Context

CPAL delivers audio frames on a realtime OS callback thread. Any allocation, lock,
filesystem access, or logging in that callback causes dropouts and glitches. The audio
graph (denoise → resample → VAD → endpointing → ASR) is stateful and must not block
the callback.

## Decision

The **CPAL data callback is realtime-safe and minimal**: it converts frames and pushes
them into a **bounded lock-free SPSC ring buffer** (`ringbuf`), incrementing overflow
counters on failure. It performs **no allocation, no blocking, no IO, no logging, and no
locking** — enforced by code review and by the audio health metrics (TODO 65). All heavy
processing runs on dedicated worker threads consuming the ring buffer. Every queue in the
pipeline is bounded with an explicit overflow/drop policy and a metric (audio ring,
event channels, ASR input queues).

## Consequences

- 20-minute capture must show flat memory (ring buffer bounded, TODO 51).
- Underruns/overruns/callback duration are recorded as health metrics (TODO 65) without
  storing speech.
- Cancellation is cooperative and propagates through the worker threads (TODO 115);
  the panic shortcut (TODO 195) stops capture and clears volatile buffers.
- Any PR that allocates/logs inside a CPAL callback is a review blocker.
