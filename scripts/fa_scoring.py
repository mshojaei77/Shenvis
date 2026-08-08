#!/usr/bin/env python3
"""Scoring normalisation for Persian ASR evaluation (#290).

Mirrors the AtlasStudio `atlasstudio-nlp` normaliser semantics exactly (crates/atlasstudio-nlp/
src/normalise.rs + punctuation.rs) so eval scoring and app behaviour agree:
  - Arabic Yeh (ي U+064A) / Alef Maksura (ى U+0649) -> Persian Yeh (ی U+06CC)
  - Arabic Kaf (ك U+0643) -> Persian Kaf (ک U+06A9)
  - Arabic-Indic digits (٠..٩) -> Persian digits (۰..۹); Latin digits kept
  - ZWNJ: REMOVED for scoring (spacing variant, not a recognition error)
  - whitespace collapse + trim
Eval-only additions (never applied to stored transcripts):
  - strip Arabic/Persian diacritics (tashkeel) and tatweel
  - strip punctuation (.,;:!?؟،()[]«»"…- and Persian comma)
  - collapse repeated spaces again after stripping
"""
from __future__ import annotations

import re
import unicodedata

ARABIC_YEH = "\u064A"
ALEF_MAKSURA = "\u0649"
PERSIAN_YEH = "\u06CC"
ARABIC_KAF = "\u0643"
PERSIAN_KAF = "\u06A9"

ARABIC_INDIC = "٠١٢٣٤٥٦٧٨٩"
PERSIAN_DIGITS = "۰۱۲۳۴۵۶۷۸۹"
_AR2FA = dict(zip(ARABIC_INDIC, PERSIAN_DIGITS))

DIACRITICS = "\u064B\u064C\u064D\u064E\u064F\u0650\u0651\u0652\u0653\u0654\u0655\u0656\u0670"  # noqa: E501
TATWEEL = "\u0640"

PUNCT_RE = re.compile(
    r"[\.,;:!?؟،؛()\[\]{}«»\"'“”‘’…\u2010\u2013\u2014\u2015\u00A0\u2000-\u200B\t]+"
)


def normalise_yeh_kaf(text: str) -> str:
    return (
        text.replace(ARABIC_YEH, PERSIAN_YEH)
        .replace(ALEF_MAKSURA, PERSIAN_YEH)
        .replace(ARABIC_KAF, PERSIAN_KAF)
    )


def normalise_digits(text: str) -> str:
    return "".join(_AR2FA.get(ch, ch) for ch in text)


def remove_zwnj(text: str) -> str:
    return text.replace("\u200C", "")


def remove_diacritics(text: str) -> str:
    out = []
    for ch in text:
        if ch in DIACRITICS or ch == TATWEEL:
            continue
        out.append(ch)
    return "".join(out)


def strip_punctuation(text: str) -> str:
    return PUNCT_RE.sub(" ", text)


def collapse_whitespace(text: str) -> str:
    return " ".join(text.split())


def scoring_normalise(text: str, *, zwnj: str = "remove") -> str:
    """The one scoring normaliser used for BOTH hypothesis and reference."""
    t = unicodedata.normalize("NFC", text)
    t = normalise_yeh_kaf(t)
    t = normalise_digits(t)
    if zwnj == "remove":
        t = remove_zwnj(t)
    t = remove_diacritics(t)
    t = strip_punctuation(t)
    t = collapse_whitespace(t)
    return t


def words(text: str) -> list[str]:
    return scoring_normalise(text).split()


def chars(text: str) -> list[str]:
    return list(scoring_normalise(text).replace(" ", ""))


def wer_raw(ref_words: list[str], hyp_words: list[str]) -> float:
    """Word error rate via Levenshtein on word sequences."""
    return _levenshtein_ratio(ref_words, hyp_words)


def cer_raw(ref_chars: list[str], hyp_chars: list[str]) -> float:
    return _levenshtein_ratio(ref_chars, hyp_chars)


def _levenshtein_ratio(ref: list, hyp: list) -> float:
    """Edit-distance based error rate (errors / ref length); 1.0 if ref empty."""
    if not ref:
        return 0.0 if not hyp else 1.0
    n, m = len(ref), len(hyp)
    prev = list(range(m + 1))
    for i in range(1, n + 1):
        cur = [i] + [0] * m
        for j in range(1, m + 1):
            cost = 0 if ref[i - 1] == hyp[j - 1] else 1
            cur[j] = min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + cost)
        prev = cur
    return prev[m] / n


def wer_report(ref: str, hyp: str) -> dict:
    """Raw + normalised WER/CER plus token counts for one pair."""
    ref_w_raw = ref.split()
    hyp_w_raw = hyp.split()
    ref_w_norm = words(ref)
    hyp_w_norm = words(hyp)
    return {
        "wer_raw": _levenshtein_ratio(ref_w_raw, hyp_w_raw),
        "wer_norm": _levenshtein_ratio(ref_w_norm, hyp_w_norm),
        "cer_raw": _levenshtein_ratio(list(ref.replace(" ", "")), list(hyp.replace(" ", ""))),
        "cer_norm": _levenshtein_ratio(chars(ref), chars(hyp)),
        "ref_words": len(ref_w_raw),
        "hyp_words": len(hyp_w_raw),
    }


if __name__ == "__main__":
    # quick self-check
    r = "می‌روم به کتابخانه، قیمت ۴۵۰۰ تومان است!"
    h = "میروم به کتابخانه قیمت ۴۵۰۰ تومان است"
    import json

    print(json.dumps(wer_report(r, h), ensure_ascii=False, indent=1))
    print("norm ref:", scoring_normalise(r))
    print("norm hyp:", scoring_normalise(h))