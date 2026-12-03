"use client";
import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { ShieldCheck } from "lucide-react";
import { api } from "@/lib/api";

export type Trust = {
  score: number;
  level: string;
  new: boolean;
  parts: { key: string; points: number; max: number; reason: string }[];
};

const TONE: Record<string, string> = {
  Excellent: "bg-emerald-50 text-emerald-700 ring-emerald-200",
  Strong: "bg-brand-50 text-brand-700 ring-brand-200",
  Good: "bg-sky-50 text-sky-700 ring-sky-200",
  Building: "bg-slate-50 text-slate-600 ring-slate-200",
};
const PART_LABEL: Record<string, string> = {
  identity: "Identity checks",
  reliability: "Reliability",
  reputation: "Reviews",
  experience: "Experience",
};

/** Two-way trust score: shown on creators and brands alike, with the reasons behind it. */
export function TrustBadge({ trust, profileId }: { trust?: Trust; profileId?: string }) {
  const [open, setOpen] = useState(false);
  const q = useQuery({
    queryKey: ["trust", profileId],
    queryFn: () => api<Trust>(`/trust/${profileId}`),
    enabled: !trust && !!profileId,
  });
  const t = trust ?? q.data;
  if (!t) return null;
  return (
    <span className="relative inline-block">
      <button
        type="button"
        data-testid="trust-badge"
        onClick={() => setOpen((o) => !o)}
        className={`inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-[12.5px] font-semibold ring-1 ${TONE[t.level] ?? TONE.Building}`}
      >
        <ShieldCheck className="h-3.5 w-3.5" />
        Trust {t.score} · {t.level}
        {t.new && <span className="font-normal opacity-75">(new)</span>}
      </button>
      {open && (
        <div data-testid="trust-reasons" className="absolute right-0 z-20 mt-2 w-72 rounded-xl border border-line bg-white p-3 text-left text-[12.5px] shadow-xl">
          <div className="mb-2 font-semibold">How this score is worked out</div>
          <ul className="space-y-2">
            {t.parts.map((p) => (
              <li key={p.key}>
                <div className="flex justify-between font-medium">
                  <span>{PART_LABEL[p.key] ?? p.key}</span>
                  <span className="tabular">{p.points}/{p.max}</span>
                </div>
                <div className="text-muted">{p.reason}</div>
              </li>
            ))}
          </ul>
          <p className="mt-2 text-[11.5px] text-muted">
            Based only on what happened on Amplivoca: checks passed, deals finished, payments, disputes and reviews. Brands are scored the same way as creators.
          </p>
        </div>
      )}
    </span>
  );
}
