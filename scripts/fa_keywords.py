#!/usr/bin/env python3
"""Critical-term scoring for Persian ASR evaluation (#290).

Beyond aggregate WER, measure exact preservation of:
  - names        (proper nouns: people, places, brands — capitalised Latin or
                 detected via a small Persian proper-noun heuristic + explicit
                 lists from the corpus references)
  - numbers      (IDs, digits, spoken numbers, phone fragments)
  - dates        (days/months/years, e.g. ۱۴۰۳, ۲۵ بهمن, ۲۰۲۴)
  - amounts      (تومان/ریال/دلار + quantity, percentages)
  - negation     (نمی, نه, نیست, ندارم, نمی‌شه ...)
Pass rate = fraction of reference terms appearing verbatim (after scoring
normalisation) in the hypothesis. Reported per category, not folded into WER.
"""
from __future__ import annotations

import re

from fa_scoring import scoring_normalise

PERSIAN_DIGIT = r"[۰-۹0-9]"
PERSIAN_NUMBER = re.compile(rf"{PERSIAN_DIGIT}+(?:[\.,/]{PERSIAN_DIGIT}+)*")
LATIN_CAPS_WORD = re.compile(r"\b[A-Z][A-Za-z0-9&.'-]+\b")

# --- Persian numeral -> spoken words (for digit<->spoken equivalence) ---
_ONES = ["", "یک", "دو", "سه", "چهار", "پنج", "شش", "هفت", "هشت", "نه"]
_TEENS = ["ده", "یازده", "دوازده", "سیزده", "چهارده", "پانزده", "شانزده", "هفده", "هجده", "نوزده"]
_TENS = ["", "", "بیست", "سی", "چهل", "پنجاه", "شصت", "هفتاد", "هشتاد", "نود"]
_HUNDREDS = ["", "صد", "دویست", "سیصد", "چهارصد", "پانصد", "ششصد", "هفتصد", "هشتصد", "نهصد"]


def _fa_num_under_1000(n: int) -> str:
    out = []
    if n >= 100:
        out.append(_HUNDREDS[n // 100])
        n %= 100
        if n:
            out.append("و")
    if n >= 20:
        out.append(_TENS[n // 10])
        n %= 10
        if n:
            out.append("و")
            out.append(_ONES[n])
    elif n >= 10:
        out.append(_TEENS[n - 10])
    elif n:
        out.append(_ONES[n])
    return " ".join(out)


def fa_number_to_words(n: int) -> str:
    """Persian spoken form of an integer (supports up to 999,999,999,999)."""
    if n == 0:
        return "صفر"
    if n < 0:
        return "منفی " + fa_number_to_words(-n)
    parts = []
    for unit, scale in (("میلیارد", 1_000_000_000), ("میلیون", 1_000_000), ("هزار", 1_000)):
        if n >= scale:
            head, n = divmod(n, scale)
            if head == 1:
                parts.append(unit)
            else:
                parts.append(f"{_fa_num_under_1000(head)} {unit}".strip())
    if n:
        parts.append(_fa_num_under_1000(n))
    joined = " ".join(p for p in parts if p).strip()
    # insert «و» between scale chunks and a following remainder
    for scale_word in ("میلیارد", "میلیون", "هزار"):
        joined = joined.replace(f"{scale_word} ", f"{scale_word} و ")
    return joined


def _digit_token_to_int(tok: str) -> int | None:
    """Parse a digit token (Persian or Latin digits) to int; None if not pure."""
    t = tok.replace("،", "").replace(",", "")
    if not t or not all(c in "۰۱۲۳۴۵۶۷۸۹01" for c in t):
        return None
    tr = str.maketrans("۰۱۲۳۴۵۶۷۸۹", "0123456789")
    try:
        return int(t.translate(tr))
    except ValueError:
        return None


def _spoken_tokens(n: int) -> set[str]:
    """All word-token variants of a number's spoken form."""
    words = fa_number_to_words(n).split()
    out = set(words)
    # also allow joined variants without spaces (میلیون forms)
    out.add("".join(words))
    return out


def _spoken_composite_ok(n: int, hyp_set: set[str], extra: list[str]) -> bool:
    """True if str(n) spoken fully + `extra` tokens are all present in hyp."""
    base = fa_number_to_words(n).split()
    # try full form and the natural form without leading «یک» before a scale word
    candidates = [base]
    if (
        base and base[0] == "یک"
        and len(base) >= 2
        and base[1] in ("هزار", "میلیون", "میلیارد")
    ):
        candidates.append(base[1:])
    for cand in candidates:
        if all(tk in hyp_set for tk in cand + extra):
            return True
    return False

PERSIAN_MONTHS = (
    "فروردین|اردیبهشت|خرداد|تیر|مرداد|شهریور|مهر|آبان|آذر|دی|بهمن|اسفند"
)
PERSIAN_MONTH_RE = re.compile(rf"\b(?:{PERSIAN_MONTHS})\b")
GREGORIAN_MONTHS = (
    "ژانویه|فوریه|مارس|آوریل|مه|ژوئن|ژوئیه|اوت|سپتامبر|اکتبر|نوامبر|دسامبر"
)
GREGORIAN_MONTH_RE = re.compile(rf"\b(?:{GREGORIAN_MONTHS})\b")
WEEKDAYS = re.compile(r"\b(?:شنبه|یکشنبه|دوشنبه|سه‌شنبه|سه شنبه|چهارشنبه|پنجشنبه|پنج شنبه|جمعه)\b")

CURRENCY = re.compile(r"\b(?:تومان|ریال|دلار|یورو|پوند|میلیون|میلیارد|هزار|درصد|٪)\b")

NEGATION = re.compile(
    r"(?:نمی|نمیشه|نمیشود|نیست|نیستم|نیستی|نیستیم|نیستید|نیستند|"
    r"نخواهم|نخواهی|نخواهد|نمی‌شه|نمی‌کنم|نمی‌کنی|نمی‌کند|نه\b|نباش|نباشه|ندارم|نداری|ندارد|"
    r"no\b|not\b|don't|doesn't|didn't|won't|can't|cannot)"
)

# Names: Latin capitalised tokens always; Persian names come from explicit
# lists per corpus (Common Voice / FLEURS references contain many). A small
# generic list of common Persian given names + Arabic-origin names found in
# the references, plus detection of tokens inside «» or after "آقای/خانم/استاد".
PERSIAN_NAMES = (
    "علی|حسین|حسن|محمد|رضا|مهدی|احمد|مصطفی|حمید|امیر|امیرعلی|آرش|بهرام|"
    "سارا|مریم|زهرا|فاطمه|نازنین|نگار|الهام|شیما|لیلا|مینا|رویا|پریسا|"
    "تهران|شیراز|اصفهان|مشهد|تبریز|یزد|کرمان|رشت|اهواز|قم|کرج|ارومیه|"
    "ایران|فارس|گیلان|مازندران|کردستان|آذربایجان|خوزستان|خراسان|"
    "خلیج|دماوند|البرز|زاینده‌رود|کارون|رودخانه"
)
PERSIAN_NAME_RE = re.compile(rf"\b(?:{PERSIAN_NAMES})\b")
HONORIFIC = re.compile(r"(?:آقای|خانم|استاد|دکتر|مهندس|برادر|خواهر)\s+([^\s،.]+)")
QUOTED_NAME = re.compile(r"«([^»]+)»")


def _term_set(text: str) -> set[str]:
    return set(scoring_normalise(text).split())


def extract_terms(reference: str) -> dict[str, list[str]]:
    """Extract critical terms from a reference. Latin tokens are lowercased
    for matching; Persian terms stay as-is (normalised)."""
    terms: dict[str, list[str]] = {"names": [], "numbers": [], "dates": [], "amounts": [], "negation": []}
    ref = reference

    for m in LATIN_CAPS_WORD.finditer(ref):
        terms["names"].append(m.group(0))
    for m in PERSIAN_NAME_RE.finditer(ref):
        terms["names"].append(m.group(0))
    for m in HONORIFIC.finditer(ref):
        terms["names"].append(m.group(1))
    for m in QUOTED_NAME.finditer(ref):
        terms["names"].append(m.group(0).strip())

    for m in PERSIAN_NUMBER.finditer(ref):
        terms["numbers"].append(m.group(0))

    for m in PERSIAN_MONTH_RE.finditer(ref):
        terms["dates"].append(m.group(0))
    for m in GREGORIAN_MONTH_RE.finditer(ref):
        terms["dates"].append(m.group(0))
    for m in WEEKDAYS.finditer(ref):
        terms["dates"].append(m.group(0))
    # year-like numbers (4-digit) count as dates
    for m in PERSIAN_NUMBER.finditer(ref):
        if len(m.group(0).replace("۰", "0").replace("۱", "1").replace("۲", "2")
               .replace("۳", "3").replace("۴", "4").replace("۵", "5")
               .replace("۶", "6").replace("۷", "7").replace("۸", "8").replace("۹", "9")) == 4:
            terms["dates"].append(m.group(0))

    for m in CURRENCY.finditer(ref):
        terms["amounts"].append(m.group(0))
    # amount = number immediately adjacent to a currency word (same window)
    for m in re.finditer(rf"({PERSIAN_DIGIT}+(?:[\.,/]{PERSIAN_DIGIT}+)*)\s*({CURRENCY.pattern})", ref):
        terms["amounts"].append(m.group(1) + " " + m.group(2))

    for m in NEGATION.finditer(ref):
        terms["negation"].append(m.group(0))

    # dedupe preserving order
    for k in terms:
        seen: set[str] = set()
        out = []
        for t in terms[k]:
            key = t.lower()
            if key not in seen:
                seen.add(key)
                out.append(t)
        terms[k] = out
    return terms


def keyword_pass_rate(reference: str, hypothesis: str) -> dict:
    """Per-category exact-preservation pass rates."""
    ref_terms = extract_terms(reference)
    hyp_norm = scoring_normalise(hypothesis)
    hyp_set = _term_set(hypothesis)
    hyp_lower = hyp_norm.lower()

    result: dict = {}
    for cat, terms in ref_terms.items():
        if not terms:
            result[cat] = None  # no terms in this reference
            continue
        kept = 0
        for t in terms:
            key = t.lower()
            if cat == "negation":
                # نمی is a productive prefix: match if the key is a prefix of
                # any hypothesis token OR appears as a whole token.
                ok = any(w.startswith(key) for w in hyp_set)
            elif cat in ("numbers", "amounts"):
                # Whole-token match, OR digit<->spoken equivalence (Shenava
                # emits ۴۵ as «چهل و پنج»; reference may hold either form).
                # Multi-token amounts (e.g. "۲۵۰۰۰ تومان") count if either the
                # digit form or every spoken-mapped token is present.
                key_toks = key.split()
                ok = all(tk in hyp_set for tk in key_toks)
                if not ok and key_toks:
                    n = _digit_token_to_int(key_toks[0])
                    if n is not None:
                        ok = _spoken_composite_ok(n, hyp_set, key_toks[1:])
            else:
                # whole-token match only (avoids ۱۴ matching inside ۱۴۳۰)
                ok = key in hyp_set
            if ok:
                kept += 1
        result[cat] = kept / len(terms)
    result["terms_found"] = {k: len(v) for k, v in ref_terms.items()}
    return result


if __name__ == "__main__":
    import json

    refs = [
        "رضا گفت فردا ساعت ۱۴:۳۰ به دفتر می‌آید و ۲۵۰۰۰ تومان پرداخت می‌کند",
        "پروژه تا ۲۵ بهمن ۱۴۰۳ تمام نمی‌شود، نمی‌توانم قبول کنم",
        "این bug را تا قبل از deadline فیکس نمی‌کنم",
    ]
    for r in refs:
        print(json.dumps({"ref": r, "terms": extract_terms(r)}, ensure_ascii=False))
        print("  pass (perfect):", json.dumps(keyword_pass_rate(r, r), ensure_ascii=False))
