from __future__ import annotations

import json
import logging
from dataclasses import dataclass
from uuid import uuid4

from fastapi import APIRouter, File, Request, UploadFile, WebSocket, WebSocketDisconnect
from fastapi.responses import JSONResponse
from pydantic import BaseModel, Field

from atlasstudio_service import __version__
from atlasstudio_service.core.audio_utils import AudioPreprocessingError, NormalizedAudio, ensure_16k_mono
from atlasstudio_service.models.adapters import MockAsrAdapter
from atlasstudio_service.models.interfaces import ModelUnavailableError
from atlasstudio_service.models.registry import ModelRegistry

logger = logging.getLogger(__name__)
router = APIRouter()


@dataclass(slots=True)
class ServiceState:
    registry: ModelRegistry


class BatchRequest(BaseModel):
    operation: str = Field(default="transcribe")
    input_path: str
    model_id: str | None = None


@router.get("/health")
async def health(request: Request) -> dict[str, object]:
    state: ServiceState = request.app.state.service_state
    return {
        "status": "ok",
        "service": "atlasstudio-python",
        "version": __version__,
        "local_only": True,
        "services": {
            "dictation": "ready",
            "models": f"{len(state.registry.list())} adapters registered",
            "ocr": "optional",
            "batch": "queued-boundary",
            "livekit": "optional",
        },
    }


@router.get("/api/v1/models")
async def models(request: Request) -> dict[str, object]:
    state: ServiceState = request.app.state.service_state
    return {
        "models": [item.as_dict() for item in state.registry.list()],
        "active": state.registry.active(),
        "presets": state.registry.presets(),
    }


@router.post("/api/v1/models/{model_id}/activate")
async def activate_model(model_id: str, request: Request) -> JSONResponse:
    state: ServiceState = request.app.state.service_state
    try:
        descriptor = state.registry.activate(model_id)
    except KeyError:
        return JSONResponse(status_code=404, content={"error": "model_not_found", "model_id": model_id})
    except RuntimeError as error:
        return JSONResponse(status_code=409, content={"error": "model_not_ready", "detail": str(error)})
    return JSONResponse(content={"model": descriptor.as_dict(), "active": state.registry.active()})


@router.post("/api/v1/dictation/transcribe")
async def transcribe(
    request: Request,
    file: UploadFile = File(...),
    language: str = "auto",
    model_id: str | None = None,
) -> dict[str, object] | JSONResponse:
    audio = await file.read()
    state: ServiceState = request.app.state.service_state
    requested = model_id or state.registry.active().get("asr", "mock-asr")
    descriptor = state.registry.get(requested)
    if descriptor is None:
        return JSONResponse(status_code=404, content={"error": "model_not_found", "model_id": requested})

    fallback_from: str | None = None
    try:
        adapter = state.registry.create_asr_adapter(requested)
    except (KeyError, RuntimeError) as error:
        return JSONResponse(status_code=409, content={"error": "model_not_supported", "detail": str(error)})

    try:
        normalized = ensure_16k_mono(audio)
    except AudioPreprocessingError as error:
        if descriptor.adapter_kind != "mock":
            return JSONResponse(status_code=422, content={"error": "audio_not_supported", "detail": str(error)})
        normalized = NormalizedAudio(pcm_s16le=audio, wav_bytes=audio)

    try:
        result = await adapter.transcribe_batch(normalized, language)  # type: ignore[attr-defined]
    except ModelUnavailableError:
        fallback_from = requested
        fallback = MockAsrAdapter(state.registry.get("mock-asr"))
        result = await fallback.transcribe_batch(normalized, language)
    return {
        **result.as_dict(),
        "adapter": result.model_id,
        "requested_model_id": requested,
        "fallback_from": fallback_from,
        "bytes": len(audio),
    }


@router.websocket("/api/v1/dictation/stream")
async def dictation_stream(websocket: WebSocket) -> None:
    await websocket.accept()
    state = getattr(getattr(websocket, "app", None), "state", None)
    registry = getattr(getattr(state, "service_state", None), "registry", ModelRegistry())
    adapter: object = MockAsrAdapter(registry.get("mock-asr"))
    stream_session = None
    chunks = 0
    language = "auto"
    sample_rate = 16_000
    requested_model = registry.active().get("asr", "mock-asr")
    await websocket.send_json({
        "type": "ready",
        "detail": "Python dictation stream is ready",
        "model_id": requested_model,
        "sample_rate": sample_rate,
    })
    try:
        while True:
            message = await websocket.receive()
            if message.get("bytes") is not None:
                chunks += 1
                payload = message["bytes"]
                if stream_session is not None:
                    try:
                        normalized = ensure_16k_mono(
                            payload,
                            input_sample_rate=sample_rate,
                            input_channels=1,
                            input_sample_width=2,
                        )
                        partial = await stream_session.push_pcm(normalized.pcm_s16le)
                        if partial:
                            await websocket.send_json({"type": "partial", "text": partial, "chunks": chunks})
                    except ModelUnavailableError as error:
                        logger.warning("ASR stream became unavailable; falling back to mock: %s", error)
                        adapter = MockAsrAdapter(registry.get("mock-asr"))
                        stream_session = None
                        await websocket.send_json({
                            "type": "fallback",
                            "adapter": "mock-asr",
                            "detail": "Selected model is unavailable; using the deterministic mock adapter.",
                        })
                if stream_session is None:
                    await websocket.send_json({"type": "partial", "text": adapter.partial(chunks), "chunks": chunks})  # type: ignore[attr-defined]
                continue
            text = message.get("text")
            if text is None:
                continue
            try:
                command = json.loads(text)
            except json.JSONDecodeError:
                command = {"type": "unknown"}
            if command.get("type") == "start":
                language = str(command.get("language", "auto"))
                sample_rate = int(command.get("sample_rate", 16_000))
                requested_model = str(command.get("model_id") or registry.active().get("asr", "mock-asr"))
                fallback_from: str | None = None
                try:
                    adapter = registry.create_asr_adapter(requested_model)
                    if hasattr(adapter, "start_stream"):
                        stream_session = await adapter.start_stream(language)  # type: ignore[attr-defined]
                    else:
                        stream_session = None
                except (KeyError, RuntimeError, ModelUnavailableError) as error:
                    logger.info("Using mock ASR fallback for %s: %s", requested_model, error)
                    fallback_from = requested_model
                    adapter = MockAsrAdapter(registry.get("mock-asr"))
                    stream_session = None
                payload: dict[str, object] = {
                    "type": "started", "language": language, "model_id": requested_model,
                    "adapter": getattr(getattr(adapter, "descriptor", None), "id", "mock-asr"),
                }
                if fallback_from:
                    payload["fallback_from"] = fallback_from
                    payload["detail"] = "Selected model is not installed; using the deterministic mock adapter."
                await websocket.send_json(payload)
            elif command.get("type") == "stop":
                if stream_session is not None:
                    try:
                        result = await stream_session.finish()
                        final_text = result.text
                    except ModelUnavailableError:
                        final_text = adapter.final(chunks)  # type: ignore[attr-defined]
                else:
                    final_text = adapter.final(chunks)  # type: ignore[attr-defined]
                await websocket.send_json({"type": "final", "text": final_text, "language": language, "model_id": requested_model})
                await websocket.close()
                return
    except WebSocketDisconnect:
        logger.debug("Dictation client disconnected after %s chunks", chunks)


@router.post("/api/v1/ocr")
async def ocr(file: UploadFile = File(...)) -> JSONResponse:
    del file
    return JSONResponse(
        status_code=501,
        content={
            "error": "ocr_model_not_installed",
            "detail": "Install the local extra and activate PaddleOCR or Surya through the model registry.",
        },
    )


@router.post("/api/v1/batch/jobs", status_code=202)
async def create_batch_job(payload: BatchRequest) -> dict[str, object]:
    return {
        "job_id": f"job_{uuid4().hex[:12]}",
        "status": "queued",
        "operation": payload.operation,
        "input_path": payload.input_path,
        "model_id": payload.model_id,
    }
