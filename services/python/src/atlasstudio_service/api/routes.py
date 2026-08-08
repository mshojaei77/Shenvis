from __future__ import annotations

import json
import logging
from dataclasses import dataclass
from uuid import uuid4

from fastapi import APIRouter, File, Request, UploadFile, WebSocket, WebSocketDisconnect
from fastapi.responses import JSONResponse
from pydantic import BaseModel, Field

from atlasstudio_service import __version__
from atlasstudio_service.models.adapters import MockAsrAdapter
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
    return {"models": [item.as_dict() for item in state.registry.list()], "active": state.registry.active()}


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
async def transcribe(file: UploadFile = File(...), language: str = "auto") -> dict[str, object]:
    audio = await file.read()
    text = await MockAsrAdapter().transcribe(audio, language)
    return {"text": text, "adapter": "mock-asr", "bytes": len(audio), "language": language}


@router.websocket("/api/v1/dictation/stream")
async def dictation_stream(websocket: WebSocket) -> None:
    await websocket.accept()
    adapter = MockAsrAdapter()
    chunks = 0
    language = "auto"
    await websocket.send_json({"type": "ready", "detail": "Python dictation stream is ready"})
    try:
        while True:
            message = await websocket.receive()
            if message.get("bytes") is not None:
                chunks += 1
                await websocket.send_json({"type": "partial", "text": adapter.partial(chunks), "chunks": chunks})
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
                await websocket.send_json({"type": "started", "language": language})
            elif command.get("type") == "stop":
                await websocket.send_json({"type": "final", "text": adapter.final(chunks), "language": language})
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
