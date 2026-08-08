import httpx
import pytest

from atlasstudio_service.api.routes import dictation_stream
from atlasstudio_service.main import create_app


@pytest.mark.asyncio
async def test_health_reports_local_service() -> None:
    transport = httpx.ASGITransport(app=create_app())
    async with httpx.AsyncClient(transport=transport, base_url="http://test") as client:
        response = await client.get("/health")

    assert response.status_code == 200
    body = response.json()
    assert body["status"] == "ok"
    assert body["local_only"] is True
    assert body["services"]["dictation"] == "ready"


@pytest.mark.asyncio
async def test_model_registry_exposes_replaceable_adapters() -> None:
    transport = httpx.ASGITransport(app=create_app())
    async with httpx.AsyncClient(transport=transport, base_url="http://test") as client:
        response = await client.get("/api/v1/models")

    assert response.status_code == 200
    models = response.json()["models"]
    ids = {item["id"] for item in models}
    assert {"mock-asr", "faster-whisper", "paddleocr", "ollama"} <= ids


@pytest.mark.asyncio
async def test_batch_boundary_queues_a_job() -> None:
    transport = httpx.ASGITransport(app=create_app())
    async with httpx.AsyncClient(transport=transport, base_url="http://test") as client:
        response = await client.post("/api/v1/batch/jobs", json={"input_path": "notes.wav"})

    assert response.status_code == 202
    assert response.json()["status"] == "queued"


@pytest.mark.asyncio
async def test_dictation_stream_emits_partial_and_final_events() -> None:
    class FakeWebSocket:
        def __init__(self) -> None:
            self.incoming = [
                {"text": '{"type":"start","language":"en"}'},
                {"bytes": b"audio"},
                {"text": '{"type":"stop"}'},
            ]
            self.sent: list[dict[str, object]] = []

        async def accept(self) -> None:
            return None

        async def receive(self) -> dict[str, object]:
            return self.incoming.pop(0)

        async def send_json(self, payload: dict[str, object]) -> None:
            self.sent.append(payload)

        async def close(self) -> None:
            return None

    websocket = FakeWebSocket()
    await dictation_stream(websocket)  # type: ignore[arg-type]

    assert [event["type"] for event in websocket.sent] == ["ready", "started", "partial", "final"]
