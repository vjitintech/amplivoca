"use client";
import Link from "next/link";
import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { motion } from "framer-motion";
import { BadgeCheck, Check, ChevronDown, Info, MapPin } from "lucide-react";
import { api } from "@/lib/api";
import { Badge, Card, EmptyState, ScoreRing, Skeleton, cx } from "@/components/ui";
import { compact, PLATFORM_LABEL } from "@/lib/format";

const CONF: Record<string, { tone: "green" | "sky" | "amber"; label: string }> = {
  high: { tone: "green", label: "High confidence · verified data" },
  medium: { tone: "sky", label: "Medium confidence · externally checked" },
  low: { tone: "amber", label: "Low confidence · self-declared data" },
};

export function BriefMatches({ briefId, action }: { briefId: string; action?: (m: any) => React.ReactNode }) {
  const q = useQuery({ queryKey: ["matches", briefId], queryFn: () => api<any>(`/briefs/${briefId}/matches`) });
  const [open, setOpen] = useState<string | null>(null);
  if (q.isLoading) return <div className="space-y-3">{[0, 1, 2].map((i) => <Skeleton key={i} className="h-32" />)}</div>;
  if (q.isError) return null;
  const items = q.data.items;
  return (
    <section>
      <div className="mb-4 flex items-end justify-between gap-4">
        <div>
          <h2 className="font-display text-[22px] font-bold">Ranked matches</h2>
          <p className="mt-0.5 flex items-center gap-1.5 text-[13px] text-muted"><Info className="h-3.5 w-3.5" />{q.data.disclaimer}</p>
        </div>
        <span className="text-[13px] text-muted">{items.length} creators</span>
      </div>
      {items.length === 0 ? <EmptyState title="No eligible creators yet" body="Try widening cities or platforms." /> : (
        <div className="space-y-3" data-testid="matches">
          {items.map((m: any, i: number) => {
            const c = m.creator;
            const isOpen = open === c.profile_id;
            return (
              <motion.div key={c.profile_id} initial={{ opacity: 0, y: 10 }} animate={{ opacity: 1, y: 0 }} transition={{ delay: Math.min(i * 0.04, 0.4), duration: 0.35, ease: [0.2, 0.8, 0.2, 1] }}>
                <Card className="p-5" data-testid="match-row">
                  <div className="flex flex-wrap items-center gap-5">
                    <ScoreRing score={m.score} />
                    <div className="min-w-[220px] flex-1">
                      <Link href={`/creators/${c.profile_id}`} className="flex items-center gap-1.5 font-display text-[17px] font-semibold hover:text-brand-700">{c.display_name}{c.verification_status === "approved" && <BadgeCheck className="h-4.5 w-4.5 text-brand-600" />}</Link>
                      <div className="mt-0.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-[12.5px] text-muted">
                        {c.city && <span className="flex items-center gap-1 capitalize"><MapPin className="h-3.5 w-3.5" />{c.city}</span>}
                        {c.socials.slice(0, 2).map((s: any) => <span key={s.platform} className="tabular">{PLATFORM_LABEL[s.platform]} {compact(s.followers)}</span>)}
                      </div>
                      <ul className="mt-2.5 flex flex-wrap gap-x-4 gap-y-1" data-testid="reasons">
                        {m.reasons.map((r: string) => <li key={r} className="flex items-center gap-1.5 text-[13.5px] text-slate-700"><Check className="h-4 w-4 text-emerald-600" />{r}</li>)}
                      </ul>
                    </div>
                    <div className="flex flex-col items-end gap-2">
                      <Badge tone={CONF[m.confidence].tone}>{CONF[m.confidence].label}</Badge>
                      <div className="flex items-center gap-2">
                        <button onClick={() => setOpen(isOpen ? null : c.profile_id)} className="flex items-center gap-1 text-[13px] font-medium text-brand-700 hover:underline">Why this match <ChevronDown className={cx("h-4 w-4 transition", isOpen && "rotate-180")} /></button>
                        {action?.(m)}
                      </div>
                    </div>
                  </div>
                  {isOpen && (
                    <div className="mt-5 grid gap-3 border-t border-line pt-4 sm:grid-cols-2 animate-rise" data-testid="factors">
                      {m.factors.map((f: any) => (
                        <div key={f.key}>
                          <div className="flex justify-between text-[12.5px]"><span className="text-slate-700">{f.label}</span><span className="tabular text-muted">{Math.round(f.weight * 100)}% weight</span></div>
                          <div className="mt-1.5 h-2 overflow-hidden rounded-full bg-slate-100"><div className="h-full rounded-full bg-gradient-to-r from-brand-500 to-brand-400 transition-all duration-700" style={{ width: `${Math.round(f.sub * 100)}%` }} /></div>
                        </div>
                      ))}
                    </div>
                  )}
                </Card>
              </motion.div>
            );
          })}
        </div>
      )}
    </section>
  );
}
