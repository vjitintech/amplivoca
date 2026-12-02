"use client";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import React, { createContext, useCallback, useContext, useEffect, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { CheckCircle2, AlertCircle } from "lucide-react";
import { getSession, Session } from "@/lib/api";

type Toast = { id: number; kind: "ok" | "err"; text: string };
const ToastCtx = createContext<(kind: Toast["kind"], text: string) => void>(() => {});
export const useToast = () => useContext(ToastCtx);

const SessionCtx = createContext<{ session: Session | null; ready: boolean }>({ session: null, ready: false });
export const useSession = () => useContext(SessionCtx);

export function Providers({ children }: { children: React.ReactNode }) {
  const [qc] = useState(() => new QueryClient({ defaultOptions: { queries: { staleTime: 15_000, refetchOnWindowFocus: false, retry: 1 } } }));
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [session, setS] = useState<Session | null>(null);
  const [ready, setReady] = useState(false);

  useEffect(() => {
    const sync = () => setS(getSession());
    sync();
    setReady(true);
    window.addEventListener("ubgm-session", sync);
    window.addEventListener("storage", sync);
    return () => {
      window.removeEventListener("ubgm-session", sync);
      window.removeEventListener("storage", sync);
    };
  }, []);

  const push = useCallback((kind: Toast["kind"], text: string) => {
    const id = Date.now() + Math.random();
    setToasts((t) => [...t, { id, kind, text }]);
    setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), 3800);
  }, []);

  return (
    <QueryClientProvider client={qc}>
      <SessionCtx.Provider value={{ session, ready }}>
        <ToastCtx.Provider value={push}>
          {children}
          <div className="pointer-events-none fixed bottom-6 right-6 z-50 flex flex-col gap-2" aria-live="polite">
            <AnimatePresence>
              {toasts.map((t) => (
                <motion.div
                  key={t.id}
                  initial={{ opacity: 0, y: 12, scale: 0.98 }}
                  animate={{ opacity: 1, y: 0, scale: 1 }}
                  exit={{ opacity: 0, y: 8 }}
                  transition={{ duration: 0.22, ease: [0.2, 0.8, 0.2, 1] }}
                  className="pointer-events-auto flex max-w-sm items-start gap-2.5 rounded-2xl border border-line bg-white px-4 py-3 text-[14px] shadow-[var(--shadow-lift)]"
                  role="status"
                >
                  {t.kind === "ok" ? <CheckCircle2 className="mt-0.5 h-4.5 w-4.5 text-emerald-600" /> : <AlertCircle className="mt-0.5 h-4.5 w-4.5 text-red-600" />}
                  <span>{t.text}</span>
                </motion.div>
              ))}
            </AnimatePresence>
          </div>
        </ToastCtx.Provider>
      </SessionCtx.Provider>
    </QueryClientProvider>
  );
}
