from __future__ import annotations

import logging

logger = logging.getLogger(__name__)


def run() -> None:
    """Start the optional LiveKit voice worker.

    The dependency is intentionally optional so local dictation, OCR, and batch
    features remain usable without a LiveKit installation or cloud credentials.
    Provider configuration belongs in the model registry and environment files.
    """
    try:
        from livekit.agents import Agent, AgentServer, JobContext, cli
        from livekit.plugins import openai, silero
    except ImportError as error:
        raise SystemExit("Install the voice extra first: uv sync --extra voice") from error

    server = AgentServer()

    @server.rtc_session()
    async def entrypoint(ctx: JobContext) -> None:
        session = __import__("livekit.agents", fromlist=["AgentSession"]).AgentSession(
            vad=silero.VAD.load(),
            stt=openai.STT(),
            llm=openai.LLM(),
            tts=openai.TTS(),
        )
        await session.start(room=ctx.room, agent=Agent(instructions="You are the AtlasStudio realtime voice assistant."))

    logger.info("Starting AtlasStudio LiveKit AgentServer")
    cli.run_app(server)
