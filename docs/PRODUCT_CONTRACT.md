# Shenvis — Product Contract

**One-page product contract. Version 1.0. Status: ratified (TODOs 1–3).**

Shenvis is a Persian-first, local-first desktop dictation application. This contract is the
binding agreement between the project and its users. Every feature, dependency, and
business decision must be traceable back to a clause below; anything that contradicts it
is a defect, not a feature.

## The Six Principles

### 1. Local and offline by default

Shenvis is designed to run **fully offline**. The default mode performs capture, voice
activity detection, speech recognition, Persian text normalisation, and text insertion
entirely on the user's machine. Every core dictation feature must work with networking
disabled. Networking is only ever used by explicitly opt-in features (model downloads,
update checks, user-chosen sync), and those features are individually disabled by the
network lock (feature F-PRIV-198).

### 2. No telemetry

Shenvis sends **no telemetry**. There is no analytics SDK, no crash reporter that uploads
data, no usage beacon, and no "phone home" of any kind — in the free core or in any
opt-in mode. Diagnostics are local, structured, and user-controlled (issue-report bundle,
F-A11Y-229). The offline enforcement suite (F-TEST-259) fails CI on any unexpected socket.

### 3. Persian-first

Persian is the primary language of the product: Persian ASR quality gates, Persian
text normalisation (Unicode, spacing, ZWNJ, punctuation), Persian UI locale by default on
Persian systems, and Persian evaluation fixtures. English is supported, but never at the
expense of the Persian quality bar.

### 4. Source available under GPL-3.0-or-later

All Shenvis code is released under the **GNU GPL v3.0 or later**. Practically, this means:

- Anyone may use, study, modify, and redistribute the software.
- Modified versions distributed to others must be under GPL-3.0-or-later and must make
  their source available — copyleft protects user freedom, not our revenue.
- Our own commercial offerings (support, enterprise packaging) are compatible with this:
  they are services and distributions, not a fork that closes the source.
- **Models are not code.** Downloadable models are separate assets with their own
  licences, tracked per the Model Licence Policy (see `MODEL_LICENSE_POLICY.md`). GPL
  copyleft applies to the application code, not to separately downloaded model weights.

### 5. Core dictation is unlimited

The core product — capture, VAD, endpointing, ASR adapters, normalisation, history,
exports — has **no artificial limits**: no word caps, no time caps, no session caps, no
"pro" gating of core functionality. The free core is complete, not a trial.

### 6. No account required

Shenvis requires **no account** and no sign-in for any core function. There is no vendor
cloud, no user database, and no identity. Optional features that involve a network (model
downloads, updates) work anonymously.

## Data minimisation and privacy by design

Following EFF privacy principles, Shenvis applies data minimisation at every layer:

- Only the audio actually needed for the active utterance is held in memory; nothing is
  stored unless the user stores it.
- Raw transcripts are immutable; derived layers (normalisation, punctuation, tone) are
  computed and stored separately so the original is never lost or silently altered.
- Audio is never uploaded, never logged, and never included in diagnostics unless the
  user explicitly attaches it.
- The minimum information needed for a function is the only information that function
  receives (e.g. app profiles read only process identity, never window content).

## Sync modes (resolving the cloud-sync contradiction)

Shenvis offers exactly three sync modes, and **no vendor cloud is contacted in any of them**:

| Mode | Default? | Description |
|---|---|---|
| **Local-only** | ✅ Default | All data lives on this machine. No sync of any kind. |
| **User-chosen folder sync** | No | The user points Shenvis at a folder they own (local disk, their own NAS, their own cloud-synced directory such as their personal Nextcloud/Dropbox). Shenvis writes its database export into that folder; the *user's* tooling moves it between machines. Shenvis itself never contacts a cloud. |
| **Self-hosted encrypted sync plugin** | No (plugin) | An optional, separately installed plugin that syncs between the user's own devices via a server the *user* runs. End-to-end encrypted, keys in the OS keyring, zero knowledge to any third party. Ships only after the plugin system exists (0.7) and is never enabled without explicit user action. |

There is deliberately **no "Shenvis Cloud"**. If a future hosted offering is ever considered,
it requires a new product contract revision and an explicit user decision — it can never
be the default.

## Compliance checks

- `rg "offline|telemetry|Persian|GPL|unlimited|account" docs/PRODUCT_CONTRACT.md` — all six principles present.
- `rg "local-only|folder sync|self-hosted" docs/PRODUCT_CONTRACT.md` — all three sync modes documented.
- No feature may ship that violates clause 1, 2, 5, or 6 without a contract amendment recorded in `docs/adr/`.
