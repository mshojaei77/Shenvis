from __future__ import annotations

import os
from dataclasses import dataclass


@dataclass(frozen=True, slots=True)
class Settings:
    host: str = "127.0.0.1"
    port: int = 8765
    log_level: str = "info"
    data_dir: str = "app-data"
    local_only: bool = True

    @classmethod
    def from_env(cls) -> "Settings":
        return cls(
            host=os.getenv("ATLASSTUDIO_API_HOST", "127.0.0.1"),
            port=int(os.getenv("ATLASSTUDIO_API_PORT", "8765")),
            log_level=os.getenv("ATLASSTUDIO_LOG_LEVEL", "info"),
            data_dir=os.getenv("ATLASSTUDIO_DATA_DIR", "app-data"),
            local_only=os.getenv("ATLASSTUDIO_LOCAL_ONLY", "1").lower() not in {"0", "false", "no"},
        )
