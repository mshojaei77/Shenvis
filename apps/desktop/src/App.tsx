import { useQuery } from "@tanstack/react-query";
import { AnimatePresence, motion } from "framer-motion";
import { Activity, Boxes, FileImage, Gauge, Mic2, Settings2, Sparkles, Wifi, WifiOff } from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { DictationView } from "@/features/dictation/DictationView";
import { backendRequest, backendStatus } from "@/lib/backend";
import { useAppStore, type AppView } from "@/store/app-store";

const navigation: { id: AppView; label: string; icon: typeof Gauge }[] = [
  { id: "overview", label: "Overview", icon: Gauge },
  { id: "dictation", label: "Dictation", icon: Mic2 },
  { id: "models", label: "Model library", icon: Boxes },
  { id: "ocr", label: "OCR & batch", icon: FileImage },
  { id: "settings", label: "Settings", icon: Settings2 },
];

function Overview() {
  const health = useQuery({
    queryKey: ["health"],
    queryFn: async () => {
      const status = await backendStatus();
      const response = await backendRequest<{ status: string; version: string; services: Record<string, string> }>({ path: "/health" });
      return { status, health: response.payload };
    },
    refetchInterval: 5_000,
  });

  const online = health.data?.health?.status === "ok";
  return (
    <div className="space-y-6">
      <div className="grid gap-4 md:grid-cols-3">
        {[
          { label: "Python service", value: online ? "Connected" : "Starting", icon: online ? Wifi : WifiOff, tone: online ? "text-emerald-300" : "text-amber-300" },
          { label: "Voice sessions", value: "LiveKit ready", icon: Activity, tone: "text-cyan-300" },
          { label: "Local privacy", value: "Network locked", icon: Sparkles, tone: "text-violet-300" },
        ].map(({ label, value, icon: Icon, tone }) => <Card key={label}><CardContent className="flex items-center gap-4 p-5"><div className={`rounded-xl bg-white/5 p-3 ${tone}`}><Icon size={20} /></div><div><p className="text-xs text-slate-500">{label}</p><p className="mt-1 font-medium text-white">{value}</p></div></CardContent></Card>)}
      </div>
      <div className="grid gap-5 xl:grid-cols-[1.25fr_0.75fr]">
        <Card className="overflow-hidden border-cyan-300/10 bg-gradient-to-br from-cyan-300/[0.08] via-transparent to-violet-400/[0.05]">
          <CardHeader><Badge className="w-fit border-violet-300/20 bg-violet-300/10 text-violet-200">AtlasStudio beta foundation</Badge><CardTitle className="mt-4 text-3xl leading-tight">One calm workspace for every local AI model.</CardTitle></CardHeader>
          <CardContent><p className="max-w-2xl text-sm leading-7 text-slate-400">Voice, documents, and realtime agents are separate capabilities behind one model registry. Start with private dictation, then add the models your machine can run.</p><div className="mt-6 flex flex-wrap gap-3"><Button onClick={() => useAppStore.getState().setActiveView("dictation")}><Mic2 size={16} /> Try dictation</Button><Button variant="secondary" onClick={() => useAppStore.getState().setActiveView("models")}><Boxes size={16} /> Browse models</Button></div></CardContent>
        </Card>
        <Card><CardHeader><CardTitle>Service diagnostics</CardTitle></CardHeader><CardContent className="space-y-4 text-sm"><div className="flex items-center justify-between"><span className="text-slate-500">API</span><Badge className={online ? "border-emerald-300/20 text-emerald-200" : "border-amber-300/20 text-amber-200"}>{online ? "healthy" : "waiting"}</Badge></div><div className="flex items-center justify-between"><span className="text-slate-500">Version</span><span className="text-slate-200">{health.data?.health?.version ?? "—"}</span></div><div className="flex items-center justify-between"><span className="text-slate-500">Backend</span><span className="max-w-[190px] truncate text-right text-slate-400">{health.data?.status.url || "launching"}</span></div><p className="border-t border-white/5 pt-4 text-xs leading-5 text-slate-500">No model is downloaded by default. This keeps first launch fast and gives users control over local storage.</p></CardContent></Card>
      </div>
    </div>
  );
}

function Placeholder({ title, description, icon: Icon }: { title: string; description: string; icon: typeof Boxes }) {
  return <Card className="min-h-[420px]"><CardContent className="flex h-full min-h-[420px] flex-col items-center justify-center text-center"><div className="rounded-2xl bg-cyan-300/10 p-4 text-cyan-200"><Icon size={26} /></div><h2 className="mt-5 text-xl font-semibold text-white">{title}</h2><p className="mt-3 max-w-md text-sm leading-6 text-slate-500">{description}</p><Badge className="mt-5">Scaffolded service boundary</Badge></CardContent></Card>;
}

export default function App() {
  const activeView = useAppStore((state) => state.activeView);
  const setActiveView = useAppStore((state) => state.setActiveView);
  const content = activeView === "overview" ? <Overview /> : activeView === "dictation" ? <DictationView /> : activeView === "models" ? <Placeholder title="Model library" description="Inspect capabilities, hardware requirements, licenses, and download state from the Python registry." icon={Boxes} /> : activeView === "ocr" ? <Placeholder title="OCR & batch" description="Send documents to PaddleOCR, Surya, or a vision model, then stream progress back into this workspace." icon={FileImage} /> : <Placeholder title="Settings" description="Configure privacy, language, hotkeys, model roots, and optional LiveKit connectivity." icon={Settings2} />;

  return <div className="min-h-screen bg-[#0b1020] text-slate-100"><div className="ambient ambient-one" /><div className="ambient ambient-two" /><div className="relative flex min-h-screen"><aside className="hidden w-64 shrink-0 border-r border-white/10 bg-slate-950/30 p-5 lg:flex lg:flex-col"><div className="flex items-center gap-3 px-2"><div className="brand-mark"><span /></div><div><p className="font-semibold tracking-tight text-white">AtlasStudio</p><p className="text-[11px] text-slate-500">Local AI workspace</p></div></div><nav className="mt-12 space-y-1">{navigation.map(({ id, label, icon: Icon }) => <button key={id} className={`nav-item ${activeView === id ? "nav-item-active" : ""}`} onClick={() => setActiveView(id)}><Icon size={17} />{label}</button>)}</nav><div className="mt-auto rounded-2xl border border-white/10 bg-white/[0.03] p-4"><div className="flex items-center gap-2 text-xs text-emerald-300"><span className="h-2 w-2 rounded-full bg-emerald-300 shadow-[0_0_12px_rgba(110,231,183,0.8)]" /> Local-first mode</div><p className="mt-2 text-xs leading-5 text-slate-500">Your recordings and model files stay under your control.</p></div></aside><main className="min-w-0 flex-1"><header className="flex items-center justify-between border-b border-white/10 px-6 py-5 lg:px-10"><div><p className="text-xs font-medium uppercase tracking-[0.24em] text-cyan-300/70">{navigation.find((item) => item.id === activeView)?.label}</p><h1 className="mt-1 text-2xl font-semibold tracking-tight text-white">Build your own intelligence stack.</h1></div><div className="flex items-center gap-3"><Badge className="hidden sm:inline-flex">v0.1 foundation</Badge><button className="rounded-xl border border-white/10 bg-white/[0.04] p-2.5 text-slate-400 hover:text-white" aria-label="Open settings" onClick={() => setActiveView("settings")}><Settings2 size={17} /></button></div></header><div className="border-b border-white/10 px-5 py-3 lg:hidden"><div className="flex gap-1 overflow-x-auto">{navigation.map(({ id, label }) => <Button key={id} size="sm" variant={activeView === id ? "secondary" : "ghost"} onClick={() => setActiveView(id)}>{label}</Button>)}</div></div><section className="p-5 lg:p-10"><AnimatePresence mode="wait"><motion.div key={activeView} initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -8 }} transition={{ duration: 0.18 }}>{content}</motion.div></AnimatePresence></section></main></div></div>;
}
