import { useCallback, useRef, useState } from "react";

import { backendStatus, websocketUrl } from "@/lib/backend";

type DictationState = "idle" | "connecting" | "recording" | "stopping" | "error";

export function useDictation() {
  const recorderRef = useRef<MediaRecorder | null>(null);
  const socketRef = useRef<WebSocket | null>(null);
  const [state, setState] = useState<DictationState>("idle");
  const [transcript, setTranscript] = useState("");
  const [detail, setDetail] = useState("Ready for a local microphone session");

  const start = useCallback(async () => {
    if (state !== "idle") return;
    setState("connecting");
    setTranscript("");
    try {
      const media = await navigator.mediaDevices.getUserMedia({ audio: true });
      const status = await backendStatus();
      const socket = new WebSocket(websocketUrl(status.url, "/api/v1/dictation/stream"));
      socketRef.current = socket;

      socket.onopen = () => {
        socket.send(JSON.stringify({ type: "start", language: "auto" }));
        const options = MediaRecorder.isTypeSupported("audio/webm;codecs=opus")
          ? { mimeType: "audio/webm;codecs=opus" }
          : undefined;
        const recorder = new MediaRecorder(media, options);
        recorderRef.current = recorder;
        recorder.ondataavailable = (event) => {
          if (event.data.size > 0 && socket.readyState === WebSocket.OPEN) socket.send(event.data);
        };
        recorder.onstop = () => media.getTracks().forEach((track) => track.stop());
        recorder.start(400);
        setState("recording");
        setDetail("Capturing locally · mock adapter active until a model is installed");
      };
      socket.onmessage = (event) => {
        const message = JSON.parse(event.data) as { type: string; text?: string; detail?: string };
        if (message.type === "partial" && message.text) setTranscript(message.text);
        if (message.detail) setDetail(message.detail);
      };
      socket.onerror = () => {
        setState("error");
        setDetail("The local Python service could not accept the audio stream");
      };
    } catch (error) {
      setState("error");
      setDetail(error instanceof Error ? error.message : "Microphone permission or backend error");
    }
  }, [state]);

  const stop = useCallback(() => {
    if (state !== "recording") return;
    setState("stopping");
    recorderRef.current?.stop();
    if (socketRef.current?.readyState === WebSocket.OPEN) {
      socketRef.current.send(JSON.stringify({ type: "stop" }));
      socketRef.current.close();
    }
    socketRef.current = null;
    recorderRef.current = null;
    setState("idle");
    setDetail("Session saved locally in this view; persistence arrives with the history service");
  }, [state]);

  const reset = useCallback(() => {
    if (state === "recording") stop();
    setTranscript("");
    setDetail("Ready for a local microphone session");
    setState("idle");
  }, [state, stop]);

  return { state, transcript, detail, start, stop, reset };
}
