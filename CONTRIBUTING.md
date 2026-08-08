# Contributing to AtlasStudio

**Version 1.0. Status: ratified (TODO 18).**

Thanks for contributing to AtlasStudio — a multilingual, local-only desktop AI studio.
Everything in this file is binding for pull requests.

## Code of conduct

Be respectful and constructive. Persian is a current quality focus, not a product-scope
restriction. English is the working language of the repository; Persian appears in product
UI, fixtures, and docs where it is the subject matter. All communications are public and durable.

## Getting started

1. Read `IDEA.md` (the 286-TODO source of truth) and the release slices at its foot.
2. Read the product contract (`docs/PRODUCT_CONTRACT.md`) — a PR that breaks a
   contract clause (offline, no telemetry, unlimited core, no account) is rejected.
3. Read the architecture ADRs (`docs/adr/`) — especially the audio-callback isolation
   rule (ADR-0002) and typed-IPC rule.
4. Set up: `pnpm install` (pnpm is the only JavaScript package manager) and
   `cargo build` in the workspace. See `docs/SUPPORT_MATRIX.md` for platform
   prerequisites.
5. Pick an issue. `good first issue` items have acceptance criteria in the issue body.

## Conventional commits (mandatory)

Every commit uses [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/):

| Type | When | Example |
|---|---|---|
| `feat:` | new user-visible feature (must map to an `F-*` ID in `docs/FEATURES.md`) | `feat: add Silero VAD integration (F-VAD-071)` |
| `fix:` | bug fix | `fix: restore clipboard content after failed paste (F-INS-172)` |
| `perf:` | performance improvement | `perf: batch ring-buffer drains in audio worker (F-AUD-051)` |
| `docs:` | documentation only | `docs: add ADR for pluggable ASR (ADR-0003)` |
| `refactor:` | behaviour-preserving restructuring | `refactor: move endpoint state machine into core` |
| `test:` | adding/fixing tests | `test: add ZWNJ golden fixtures (F-NLP-130)` |
| `chore:` | tooling/deps without product change | `chore: bump cargo-deny to 0.16` |
| `build:` / `ci:` | build system / CI changes | `ci: add macOS matrix job (F-CI-022)` |

Breaking changes are marked with `!` and MUST be described in the commit body and in the
PR description:

```
feat!: switch model manifest format to signed JSON (F-MODEL-240)

BREAKING CHANGE: model manifests now require the `checksum` and
`commercial_use` fields; older manifests are rejected with a migration hint.
```

Rules:

- One logical change per commit; small reviewable PRs (< 400 changed lines unless
  discussed).
- Squash WIP commits before merge; the merge commit must be conventional.
- PR titles follow the same convention (the squash commit title).

## What the CI gates enforce

- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` (TODO 16)
- `pnpm tsc --noEmit` (strict TS, TODO 15), `pnpm lint` (TODO 17)
- `cargo deny check` (TODO 20), `pnpm audit` (TODO 21)
- Offline enforcement suite (TODO 259) — the app must not open unexpected sockets
- Naming gates: the banned-component-name grep defined in ADR-0006 must return no
  matches across code, config, UI strings, and product docs (the plan and the rule's
  own documents are the only exemptions).

## Persian data rules

- New fixtures: every clip records consent, licence, and provenance (TODO 122);
  the dataset validator fails otherwise.
- Text transforms: raw transcript is immutable; transforms operate on derived layers
  (TODO 126). Unit tests cover idempotence, protected tokens, Unicode validity
  (TODO 265).
- Mixed Persian-English fixtures are required wherever relevant (definition of done).

## Licensing

- Code is GPL-3.0-or-later (product contract principle 4). By contributing you agree
  your contribution is licensed accordingly.
- Models/voices/datasets are separate assets: see `docs/MODEL_LICENSE_POLICY.md`.
  Never add a non-commercial or no-redistribution model to the catalogue without a
  licence warning and download gating (TODO 5).
- New dependencies must be on the `deny.toml` allow-list; socket-capable deps need a
  privacy review (ADR-0004).

## Review expectations

- PRs must reference the TODO/F-ID they implement and its acceptance test
  ("Expected visible result").
- Audio-callback changes get extra scrutiny (no allocation/IO/locks in callbacks).
- Untyped IPC (`serde_json::Value` across the boundary) is a review blocker.
- No transcript/audio content may appear in logs; redaction fixtures must pass
  (TODO 260).

## Issue selection

Start with `good first issue` (docs, fixtures, UI labels, vocabulary tests, platform
compatibility, accessibility). Larger work: propose a plan on the issue first; the
maintainer will confirm the TODO mapping before you invest.

## Questions

Open a discussion or comment on the relevant issue. For security issues, use the
private reporting path in `SECURITY.md` (TODO 281).
