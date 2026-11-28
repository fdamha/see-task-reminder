import { useEffect, useState } from "react";
import { ping } from "./lib/tauriApi";
import "./App.css";

function App() {
  const [backendStatus, setBackendStatus] = useState<string>("checking...");

  useEffect(() => {
    ping()
      .then((res) => setBackendStatus(res))
      .catch((err) => setBackendStatus(`error: ${String(err)}`));
  }, []);

  return (
    <main className="flex min-h-screen flex-col justify-between bg-zinc-950 p-4 text-zinc-100">
      <header className="space-y-1">
        <h1 className="text-base font-semibold tracking-tight">
          See - Task Reminder
        </h1>
        <p className="text-xs text-zinc-400">
          Tauri v2 + React + TypeScript + Tailwind CSS scaffold
        </p>
      </header>

      <footer className="border-t border-zinc-800 pt-2 text-xs text-zinc-400">
        IPC status: <span className="font-mono text-emerald-400">{backendStatus}</span>
      </footer>
    </main>
  );
}

export default App;
