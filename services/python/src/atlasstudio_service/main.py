from __future__ import annotations

import argparse

from fastapi import FastAPI
from fastapi.middleware.cors import CORSMiddleware
import uvicorn

from atlasstudio_service import __version__
from atlasstudio_service.api.routes import ServiceState, router
from atlasstudio_service.core.config import Settings
from atlasstudio_service.core.logging import configure_logging
from atlasstudio_service.models.registry import ModelRegistry


def create_app(settings: Settings | None = None) -> FastAPI:
    resolved = settings or Settings.from_env()
    application = FastAPI(title="AtlasStudio Python Service", version=__version__)
    application.add_middleware(
        CORSMiddleware,
        allow_origins=["http://localhost:5173", "http://127.0.0.1:5173", "null"],
        allow_credentials=False,
        allow_methods=["*"],
        allow_headers=["*"],
    )
    application.state.settings = resolved
    application.state.service_state = ServiceState(registry=ModelRegistry())
    application.include_router(router)
    return application


def run() -> None:
    parser = argparse.ArgumentParser(description="Run AtlasStudio local Python services")
    parser.add_argument("--host", default=None)
    parser.add_argument("--port", type=int, default=None)
    args = parser.parse_args()
    settings = Settings.from_env()
    configure_logging(settings.log_level)
    uvicorn.run(create_app(settings), host=args.host or settings.host, port=args.port or settings.port, log_level=settings.log_level)


if __name__ == "__main__":
    run()
