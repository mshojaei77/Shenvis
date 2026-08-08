# AtlasStudio — Persian Quality Bar

**Version 1.0. Status: ratified (TODO 9).**

## Why this exists

Persian ASR cannot be judged on one clean read-speech corpus. The PSRB benchmark
(arXiv:2505.21230) shows that ASR systems perform well on standard Persian but
**degrade sharply on regional accents and children's speech**, and that error analysis
must weight substitution errors rather than treating all errors equally. AtlasStudio therefore
defines a multi-cell test matrix, per-cell pass bars, and metrics that separate
aggregate accuracy from critical-keyword preservation.

## Test matrix

Every cell below has labelled fixtures (F-ASR-122, consent + licence documented per
clip), is runnable via `pnpm bench:accuracy` (F-ASR-123), and reports raw and normalised
WER/CER plus critical-keyword pass rate (F-ASR-124).

| Cell | Description | Example fixture content | Pass bar (raw WER) | Critical-keyword pass |
|---|---|---|---|---|
| **Formal Persian** | Standard read/news-style speech, careful articulation | News sentences, academic text | ≤ 10% (mid/high tier), ≤ 15% (low tier) | ≥ 98% |
| **Colloquial Persian** | Spoken register: contractions, informal verbs, relaxed pronunciation | Everyday conversation ("می‌گم", "نمی‌دونم", "بابا") | ≤ 15% | ≥ 95% |
| **Code-switching** | Persian base with embedded English terms (tech, product names, acronyms) | "لپ‌تاپ رو به state رو state کردم" mixed-token fixtures | ≤ 20% word-level on mixed tokens | ≥ 92% (mixed tokens, F-ASR-106) |
| **Noisy room** | Fan noise, keyboard/desk bumps, background TV/voices | Noisy + clean pair of the same script | ≤ 25% | ≥ 88% |
| **Children (7–12)** | Child speakers, higher pitch, imperfect articulation | Child-read short sentences | ≤ 30% | ≥ 85% |
| **Older speakers (60+)** | Slower, softer, age-related articulation | Elderly read/recall speech | ≤ 25% | ≥ 88% |
| **Regional accents (≥ 6)** | At least six accents; intra-cell variance reported | See list below | ≤ 20% mean, worst accent ≤ 30% | ≥ 90% |

### Regional accent cell (minimum set)

1. **Tehrani** (standard colloquial reference)
2. **Esfahani**
3. **Shirazi**
4. **Mashhadi**
5. **Tabrizi** (Azeri-influenced Persian)
6. **Kermani**
7. **Rashti** (Gilaki-influenced Persian)
8. **Kordi-influenced Persian**

Each accent cell contains ≥ 5 speakers, balanced gender, with the accent named in the
fixture metadata so regressions can be attributed (F-ASR-124 keeps per-cell tracking
beyond aggregate WER).

## Metrics

- **Raw WER/CER** — computed on the raw engine transcript (audit preserved), F-ASR-123.
- **Normalised WER/CER** — computed after Persian normalisation (Yeh/Kaf, whitespace,
  ZWNJ, digits), so spacing-variant errors don't inflate scores.
- **Critical-keyword pass rate** — names, numbers, negation, dates, amounts, and
  domain terms must be preserved exactly (F-ASR-124); a separate pass/fail per keyword,
  reported independently of aggregate WER.
- **Weighted substitution metric** — following PSRB's insight, minor/partial substitution
  errors count less than whole-word substitutions.
- **Endpoint quality** — false-cut and delay metrics from labelled endpoint fixtures
  (F-AUD-090: short commands, long dictation, hesitations, code-switching pauses).

## Target mix and demographic policy

- Corpus spans standard, spontaneous, and conversational registers; ages 7–75+;
  both genders; ≥ 6 regional accents; clean and noisy rooms.
- Every clip has documented **consent, licence, and provenance** (F-ASR-122); no clip
  enters the evaluation set without it. The dataset validator fails the build otherwise.
- **Human evaluation** (F-TEST-273) supplements the metrics: consenting reviewers score
  correctness, punctuation, naturalness, latency, and edit effort; results published
  anonymised with confidence intervals.

## Gate

The 1.0 release gate (F-REL-286) requires every cell above to meet its pass bar on the
current default engine (per hardware tier) or be explicitly waived with a tracked
mitigation issue. The quality bar is the product contract's Persian-quality requirement made
measurable.
