import { Mic, RotateCcw, Square } from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { useDictation } from "@/features/dictation/use-dictation";

export function DictationView() {
  const dictation = useDictation();
  const recording = dictation.state === "recording";

  return (
    <div className="grid gap-5 xl:grid-cols-[1.2fr_0.8fr]">
      <Card className="min-h-[480px]">
        <CardHeader className="flex-row items-start justify-between">
          <div>
            <Badge className="border-cyan-400/20 bg-cyan-400/10 text-cyan-200">Local pipeline</Badge>
            <CardTitle className="mt-3 text-2xl">Dictation workspace</CardTitle>
            <p className="mt-2 max-w-xl text-sm leading-6 text-slate-400">Speak naturally. Audio stays on this machine and streams directly to the Python service.</p>
          </div>
          <div className={`status-dot ${recording ? "status-dot-live" : ""}`} aria-label={recording ? "Recording" : "Idle"} />
        </CardHeader>
        <CardContent className="flex min-h-[340px] flex-col justify-between">
          <div className="flex flex-1 flex-col justify-center">
            <div className="mb-8 flex items-center justify-center gap-1.5" aria-hidden="true">
              {Array.from({ length: 28 }, (_, index) => <span key={index} className={`wave-bar ${recording ? "wave-bar-live" : ""}`} style={{ animationDelay: `${index * 35}ms`, height: `${18 + ((index * 17) % 44)}px` }} />)}
            </div>
            <p className="min-h-16 text-center text-lg leading-8 text-slate-200">{dictation.transcript || "Your transcript will appear here as you speak."}</p>
            <p className="mt-4 text-center text-xs text-slate-500">{dictation.detail}</p>
          </div>
          <div className="flex items-center justify-center gap-3">
            <Button variant="outline" size="icon" onClick={dictation.reset} aria-label="Reset dictation"><RotateCcw size={17} /></Button>
            {recording ? (
              <Button variant="danger" size="lg" onClick={dictation.stop}><Square size={16} fill="currentColor" /> Stop session</Button>
            ) : (
              <Button size="lg" onClick={dictation.start}><Mic size={18} /> Start dictation</Button>
            )}
          </div>
        </CardContent>
      </Card>

      <div className="space-y-5">
        <Card>
          <CardHeader><CardTitle>Active path</CardTitle></CardHeader>
          <CardContent className="space-y-3 text-sm">
            {[["Capture", "Electron microphone"], ["Transport", "localhost WebSocket"], ["VAD", "Silero · planned"], ["ASR", "Mock adapter · replaceable"]].map(([label, value]) => <div className="flex items-center justify-between gap-4 border-b border-white/5 pb-3 last:border-0 last:pb-0" key={label}><span className="text-slate-500">{label}</span><span className="text-right text-slate-200">{value}</span></div>)}
          </CardContent>
        </Card>
        <Card className="border-amber-300/10 bg-amber-300/[0.04]">
          <CardHeader><CardTitle className="text-amber-100">Model readiness</CardTitle></CardHeader>
          <CardContent><p className="text-sm leading-6 text-amber-100/65">The service is intentionally usable before heavyweight model downloads. Install faster-whisper, Silero, or another registry adapter without changing this screen.</p></CardContent>
        </Card>
      </div>
    </div>
  );
}
