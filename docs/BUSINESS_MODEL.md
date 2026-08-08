# AtlasStudio — Business Model

**Version 1.0. Status: ratified (TODO 3).**

## What the core product is

AtlasStudio's core dictation product is **free and unlimited, forever, for everyone**:

- No word limits, no time limits, no session caps.
- No "paid-unlimited" tier — there is no gated unlimited mode because the free core
  *is* unlimited.
- No feature-hostage: no core capability (capture, VAD, ASR, normalisation, history,
  exports, system-wide insertion) is reserved for paying users.
- No account, no sign-up, no licence key, no activation.

This is a deliberate, non-negotiable decision. The GPL-3.0-or-later licence (product
contract, principle 4) means anyone can take the code and compete with us anyway —
so "artificial scarcity" would only punish our own users. Our moat is **quality,
privacy, and Persian excellence**, not lock-in.

## How development is funded

Open-source products fund development without hostage-taking. AtlasStudio uses four mechanisms:

### 1. Donations (individual)

A voluntary donation link and a sponsorship page. No donor-exclusive features, no
donor-only builds — donations are gratitude, not a paywall.

### 2. Paid support (individuals and organisations)

Contractual support: installation help, model tuning, custom dictionaries/vocabulary
packs, integration assistance, and priority issue triage. This is a service, not a
product gate.

### 3. Enterprise packaging

For organisations that need managed deployments:

- Signed, validated installer bundles (Windows MSIX/signing, macOS notarisation,
  Linux packages) with SLA-backed delivery.
- Offline model packs pre-loaded and licence-cleared for the organisation.
- Policy configuration (network lock, history retention, private-session defaults)
  rolled out via managed profiles.
- The software those packages contain remains GPL-3.0-or-later and fully open.

### 4. Sponsored model hosting and evaluation

- Sponsors may fund training/fine-tuning of permissively licensed Persian models
  (e.g. improved open ASR or TTS voices), which then ship to everyone.
- Sponsored benchmark runs and published evaluation reports are transparently labelled.

## What is never sold or gated

- The unlimited core. Never.
- User data. Never — we do not collect it, so we cannot sell it.
- Silence. No ads, no sponsored content inside the app, no bundling.
- Privacy. The network lock, private-session mode, and no-telemetry guarantee apply
  to every user, paying or not.

## Financial policy guardrails

- The **free core must remain fully usable with networking disabled** in every
  revenue scenario; a business decision that breaks offline core functionality is void.
- Model licences are independent of business model: a non-commercial model
  (e.g. Shenava, CC-BY-NC-4.0) stays non-commercial regardless of any revenue
  arrangement (see `MODEL_LICENSE_POLICY.md`).
- Any future paid product must be a *separate* product or service, never a
  degradation of the free core.

## Verification

- Open `docs/BUSINESS_MODEL.md`: the core app is explicitly unlimited and free,
  with no paid-unlimited gating — this section is the record.
- The free core's "works offline, unlimited" property is continuously enforced by
  F-TEST-259 (offline socket enforcement) and the release gate F-REL-286.
