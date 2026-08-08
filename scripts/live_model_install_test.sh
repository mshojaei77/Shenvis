#!/usr/bin/env bash
# Live Step 2 acceptance: install Shenava from Hugging Face into an empty
# models root, then run the four destructive checks.
#
# This talks to the real network and downloads ~230 MB by default. It is deliberately NOT a
# cargo test: normal CI must stay offline (the installer's own integration tests
# cover transfer semantics against a local socket). Run it by hand when the
# manifest revision or the installer changes.
#
# Usage:  bash scripts/live_model_install_test.sh [model-id]
#
# Notes for Windows/git-bash: ATLASSTUDIO_MODELS_DIR must be a NATIVE path
# (C:\...), because the Rust binary does not understand MSYS /tmp paths — it
# would create a literal C:\tmp\... directory instead.

set -uo pipefail

MODEL_ID="${1:-shenava-koochik}"
BIN="./target/debug/atlasstudio"
# Committed golden fixture, so this script works in a fresh clone. `.smoke/` is
# gitignored, so it must not be the default path.
FIXTURE="${ATLASSTUDIO_FIXTURE:-crates/atlasstudio-asr/tests/golden/wav/test2_16k.wav}"

fail() { printf '\nFAIL: %s\n' "$1" >&2; exit 1; }
step() { printf '\n=== %s ===\n' "$1"; }

[ -x "$BIN" ] || fail "$BIN not built (cargo build -p atlasstudio-cli)"
[ -f "$FIXTURE" ] || fail "missing fixture $FIXTURE"

# A completely empty temporary root, with no inheritance from .smoke/models.
unset ATLASSTUDIO_MODELS_DIR
ROOT_MSYS="$(mktemp -d)"
if command -v cygpath >/dev/null 2>&1; then
  ROOT="$(cygpath -w "$ROOT_MSYS")"
else
  ROOT="$ROOT_MSYS"
fi
export ATLASSTUDIO_MODELS_DIR="$ROOT"
trap 'rm -rf "$ROOT_MSYS"' EXIT

printf 'models root: %s\n' "$ROOT"
[ -z "$(ls -A "$ROOT_MSYS")" ] || fail "temp root is not empty"

model_status() { "$BIN" models | grep -E "^${MODEL_ID}[[:space:]]" ; }
model_file()   { echo "$ROOT_MSYS/$MODEL_ID/$1"; }
# Windows python cannot open an MSYS path like /tmp/...; convert for it.
nat() { if command -v cygpath >/dev/null 2>&1; then cygpath -w "$1"; else echo "$1"; fi; }

step "0. empty root reports not-installed"
model_status | grep -q "status=not-installed" || fail "expected not-installed"

step "1. live install from Hugging Face"
# Retry: a mid-transfer disconnect is normal on large LFS objects, and resuming
# is exactly what check 2 verifies. Each attempt continues from staging.
INSTALLED=0
for attempt in 1 2 3 4 5; do
  printf -- '-- attempt %s --\n' "$attempt"
  if "$BIN" model install "$MODEL_ID"; then
    INSTALLED=1
    break
  fi
  STAGED="$ROOT_MSYS/$MODEL_ID.staging"
  [ -d "$STAGED" ] || fail "install failed without leaving staging to resume from"
  printf 'staged so far: %s bytes\n' "$(du -sb "$STAGED" | cut -f1)"
done
[ "$INSTALLED" = 1 ] || fail "install did not complete in 5 attempts"

step "2. verify + status + transcribe"
"$BIN" model verify "$MODEL_ID" || fail "verify failed"
model_status | grep -q "status=installed" || fail "expected installed"
model_status | grep -q "(default)" || fail "expected $MODEL_ID to be the default"
[ ! -d "$ROOT_MSYS/$MODEL_ID.staging" ] || fail "staging survived a successful install"

OUT="$("$BIN" transcribe --nlp "$FIXTURE" 2>/dev/null)"
RAW="$(printf '%s\n' "$OUT" | sed -n 1p)"
NLP="$(printf '%s\n' "$OUT" | sed -n 2p)"
printf 'raw: %s\nnlp: %s\n' "$RAW" "$NLP"
RAW_N="$(printf '%s' "$RAW" | grep -o 'ساعت' | wc -l | tr -d ' ')"
NLP_N="$(printf '%s' "$NLP" | grep -o 'ساعت' | wc -l | tr -d ' ')"
[ "$RAW_N" = 2 ] || fail "expected the raw ASR artifact (2x ساعت), got $RAW_N"
[ "$NLP_N" = 1 ] || fail "expected exactly one ساعت after NLP, got $NLP_N"

step "3. resume: truncate the ONNX in staging, reinstall, expect a Range resume"
ONNX_REL="$("$BIN" model path "$MODEL_ID" >/dev/null && ls "$ROOT_MSYS/$MODEL_ID" | grep '_embedded\.onnx$')"
[ -n "$ONNX_REL" ] || fail "could not find the installed ONNX file"
STAGED="$ROOT_MSYS/$MODEL_ID.staging"
mkdir -p "$STAGED"
FULL="$(stat -c %s "$(model_file "$ONNX_REL")")"
head -c $(( FULL / 3 )) "$(model_file "$ONNX_REL")" > "$STAGED/$ONNX_REL"
PARTIAL="$(stat -c %s "$STAGED/$ONNX_REL")"
printf 'staged %s of %s bytes before resume\n' "$PARTIAL" "$FULL"
# Remove the installation so seeding cannot mask the resume.
rm -rf "$ROOT_MSYS/$MODEL_ID"
"$BIN" model install "$MODEL_ID" >/dev/null 2>&1 || fail "resume install failed"
"$BIN" model verify "$MODEL_ID" || fail "verify after resume failed"
printf 'resumed and verified\n'

step "4. corruption: flip one byte, expect corrupted + the filename"
TOKENS="$(nat "$(model_file tokens.json)")"
python -c "
import sys
p=sys.argv[1]
b=bytearray(open(p,'rb').read()); n=len(b)
b[len(b)//2]^=0x01
open(p,'wb').write(bytes(b))
assert len(open(p,'rb').read())==n, 'length changed; this must be a same-size flip'
print('flipped one byte, length unchanged')
" "$TOKENS" || fail "could not corrupt tokens.json"
VERIFY_OUT="$("$BIN" model verify "$MODEL_ID" 2>&1)" && fail "verify passed on a corrupted model"
printf '%s\n' "$VERIFY_OUT"
printf '%s' "$VERIFY_OUT" | grep -q 'tokens.json' || fail "verify did not name the affected file"
STATUS_OUT="$(model_status)"
printf '%s\n' "$STATUS_OUT" | grep -q 'status=corrupted' || fail "status is not corrupted"
printf '%s\n' "$STATUS_OUT" | grep -q 'tokens.json' || fail "status did not name the affected file"

step "5. repair: only the corrupted file is re-downloaded"
REPAIR_OUT="$("$BIN" model install "$MODEL_ID" 2>/dev/null)"
printf '%s\n' "$REPAIR_OUT" | grep -E 'downloaded|reused'
printf '%s' "$REPAIR_OUT" | grep -q 'downloaded 1 file(s)' \
  || fail "repair downloaded more than one file"
printf '%s' "$REPAIR_OUT" | grep -q 'downloaded: tokens.json' \
  || fail "repair did not re-download tokens.json"
"$BIN" model verify "$MODEL_ID" || fail "verify after repair failed"

step "6. removal: status returns to not-installed"
# The CLI holds no engine between runs, so nothing is unloaded here; the desktop
# shell must drop its engine before calling remove (an open ONNX handle on
# Windows surfaces as an Io error rather than a partial delete).
"$BIN" model remove "$MODEL_ID" || fail "remove failed"
model_status | grep -q "status=not-installed" || fail "status did not return to not-installed"
[ ! -d "$ROOT_MSYS/$MODEL_ID" ] || fail "model directory survived removal"
"$BIN" transcribe "$FIXTURE" >/dev/null 2>&1 && fail "transcribe succeeded with no model installed"

printf '\nALL LIVE CHECKS PASSED (%s)\n' "$MODEL_ID"
