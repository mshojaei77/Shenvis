from __future__ import annotations

import io
import struct
import subprocess
import wave
from dataclasses import dataclass


TARGET_SAMPLE_RATE = 16_000
PCM16_SAMPLE_WIDTH = 2


class AudioPreprocessingError(ValueError):
    """Raised when an audio payload cannot be normalized safely."""


@dataclass(frozen=True, slots=True)
class NormalizedAudio:
    """Canonical audio representation passed to local model adapters."""

    pcm_s16le: bytes
    wav_bytes: bytes
    sample_rate: int = TARGET_SAMPLE_RATE
    channels: int = 1

    @property
    def duration_seconds(self) -> float:
        return len(self.pcm_s16le) / (self.sample_rate * PCM16_SAMPLE_WIDTH * self.channels)


def ensure_16k_mono(
    audio: bytes,
    *,
    input_sample_rate: int | None = None,
    input_channels: int | None = None,
    input_sample_width: int = PCM16_SAMPLE_WIDTH,
    ffmpeg_path: str | None = None,
) -> NormalizedAudio:
    """Normalize WAV or raw PCM audio to 16 kHz mono signed 16-bit PCM.

    Browser streaming should send raw PCM and provide its sample rate/channels.
    File uploads may be WAV; other containers use the optional ffmpeg fallback.
    """

    if not audio:
        raise AudioPreprocessingError("Audio payload is empty")

    if audio[:4] == b"RIFF" and audio[8:12] == b"WAVE":
        try:
            with wave.open(io.BytesIO(audio), "rb") as source:
                if source.getcomptype() != "NONE":
                    raise AudioPreprocessingError("Only uncompressed PCM WAV is supported without ffmpeg")
                sample_rate = source.getframerate()
                channels = source.getnchannels()
                sample_width = source.getsampwidth()
                frames = source.readframes(source.getnframes())
        except (wave.Error, EOFError) as error:
            raise AudioPreprocessingError(f"Invalid WAV audio: {error}") from error
        return _from_pcm(frames, sample_rate, channels, sample_width)

    if input_sample_rate and input_channels:
        return _from_pcm(audio, input_sample_rate, input_channels, input_sample_width)

    try:
        completed = subprocess.run(
            [
                ffmpeg_path or "ffmpeg",
                "-hide_banner",
                "-loglevel",
                "error",
                "-i",
                "pipe:0",
                "-f",
                "s16le",
                "-ar",
                str(TARGET_SAMPLE_RATE),
                "-ac",
                "1",
                "pipe:1",
            ],
            input=audio,
            capture_output=True,
            check=False,
        )
    except OSError as error:
        raise AudioPreprocessingError(
            "Audio is not WAV/raw PCM and ffmpeg is not available; install ffmpeg for container uploads"
        ) from error
    if completed.returncode != 0 or not completed.stdout:
        detail = completed.stderr.decode("utf-8", errors="replace").strip()
        raise AudioPreprocessingError(f"ffmpeg could not decode the audio: {detail or 'unknown error'}")
    return _from_pcm(completed.stdout, TARGET_SAMPLE_RATE, 1, PCM16_SAMPLE_WIDTH)


def _from_pcm(raw: bytes, sample_rate: int, channels: int, sample_width: int) -> NormalizedAudio:
    if sample_rate <= 0 or channels <= 0:
        raise AudioPreprocessingError("Audio must declare a positive sample rate and channel count")
    if sample_width not in {1, 2, 3, 4}:
        raise AudioPreprocessingError(f"Unsupported PCM sample width: {sample_width} bytes")
    frame_width = channels * sample_width
    if len(raw) % frame_width:
        raw = raw[: len(raw) - (len(raw) % frame_width)]
    mono = [_downmix_frame(raw, offset, channels, sample_width) for offset in range(0, len(raw), frame_width)]
    resampled = _resample(mono, sample_rate, TARGET_SAMPLE_RATE)
    pcm = b"".join(struct.pack("<h", sample) for sample in resampled)
    return NormalizedAudio(pcm_s16le=pcm, wav_bytes=_to_wav(pcm))


def _downmix_frame(raw: bytes, offset: int, channels: int, sample_width: int) -> int:
    values = [_decode_sample(raw[offset + index * sample_width : offset + (index + 1) * sample_width], sample_width) for index in range(channels)]
    return max(-32768, min(32767, round(sum(values) / len(values))))


def _decode_sample(raw: bytes, sample_width: int) -> int:
    if sample_width == 1:
        return (raw[0] - 128) << 8
    if sample_width == 2:
        return struct.unpack("<h", raw)[0]
    value = int.from_bytes(raw, "little", signed=True)
    return value >> (8 * (sample_width - 2))


def _resample(samples: list[int], source_rate: int, target_rate: int) -> list[int]:
    if not samples:
        return []
    if source_rate == target_rate:
        return samples
    output_size = max(1, round(len(samples) * target_rate / source_rate))
    output: list[int] = []
    scale = source_rate / target_rate
    for index in range(output_size):
        position = index * scale
        left = min(int(position), len(samples) - 1)
        right = min(left + 1, len(samples) - 1)
        fraction = position - left
        value = round(samples[left] + (samples[right] - samples[left]) * fraction)
        output.append(max(-32768, min(32767, value)))
    return output


def _to_wav(pcm: bytes) -> bytes:
    buffer = io.BytesIO()
    with wave.open(buffer, "wb") as output:
        output.setnchannels(1)
        output.setsampwidth(PCM16_SAMPLE_WIDTH)
        output.setframerate(TARGET_SAMPLE_RATE)
        output.writeframes(pcm)
    return buffer.getvalue()
