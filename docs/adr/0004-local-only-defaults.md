# ADR-0004: Local-only defaults and the network lock

- **Status:** Accepted
- **Date:** 2026-08-02
- **TODO:** 19 (required ADR), 1–3 (product contract), 198 (network lock), 259 (offline tests)

## Context

A dictation app processes the most sensitive user data there is: the user's own voice
and words. Cloud transcription, telemetry, or silent update channels would make the
product's privacy promise unverifiable. The plan's earlier draft contained mandatory
cloud sync and paid-unlimited tiers; both contradict the local-first product contract.

## Decision

- **Local-only is the default and the product contract** (principle 1): capture, VAD,
  ASR, normalisation, and insertion all work with networking disabled. No telemetry,
  no account (principles 2, 6).
- **Sync is never mandatory** (TODO 2): local-only default, user-chosen folder sync,
  or an optional self-hosted end-to-end encrypted sync plugin. No vendor cloud exists.
- An app-level **network lock** (TODO 198) disables model downloads, update checks, and
  sync plugins after setup; network-capable features are individually gated behind it.
- **Offline enforcement is automated** (TODO 259): the app runs dictation, history,
  model use, TTS, and local rewriting with networking blocked; the test fails on any
  unexpected socket.

## Consequences

- Any new dependency that can open sockets requires a privacy-gate review
  (`offline-privacy-gate` skill) and a deny.toml allow-list entry.
- Features that need network (downloads, updates) are explicitly labelled and
  opt-in, and must degrade gracefully when the lock is on.
- The 1.0 release gate includes the offline socket-enforcement suite as a hard
  requirement.
