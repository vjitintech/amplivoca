"use client";
import { useQuery } from "@tanstack/react-query";
import { FlaskConical } from "lucide-react";
import { api } from "@/lib/api";
import { Card, cx, inr } from "@/components/ui";

const TONE: Record<string, string> = { "95": "bg-emerald-50 text-emerald-700", "90": "bg-sky-50 text-sky-700", not_significant: "bg-slate-100 text-slate-600", too_few: "bg-amber-50 text-amber-800" };

/** T33: brand lift (exposed vs control) and cost per verified customer for a Pulse campaign. */
export function StudyResults({ campaignId }: { campaignId: string }) {
  const q = useQuery({ queryKey: ["study", campaignId], queryFn: () => api<any>(`/campaigns/${campaignId}/study`) });
  if (!q.data) return null;
  const r = q.data;
  return (
    <div className="mb-6 space-y-4">
      <Card className="grid grid-cols-3 gap-3 p-5 text-center" data-testid="cost-per-verified">
        <div><div className="text-[12px] text-muted">Spent so far</div><div className="font-display text-[20px] font-bold tabular">{inr(r.cost.spend)}</div></div>
        <div><div className="text-[12px] text-muted">Verified customers</div><div className="font-display text-[20px] font-bold tabular">{r.cost.verified_customers}</div></div>
        <div><div className="text-[12px] text-muted">Cost per verified customer</div><div className="font-display text-[20px] font-bold tabular">{r.cost.cost_per_verified != null ? inr(r.cost.cost_per_verified) : "—"}</div></div>
      </Card>
      {r.study?.type === "brand_lift" && (
        <Card className="p-5" data-testid="lift-results">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="flex items-center gap-2 font-display text-[17px] font-bold"><FlaskConical className="h-5 w-5 text-brand-600" />Brand lift for {r.study.brand}</h3>
            <span className="text-[12.5px] text-muted">Saw the content: {r.groups.exposed} · Did not: {r.groups.control}</span>
          </div>
          <div className="mt-4 space-y-4">
            {r.metrics.map((m: any) => (
              <div key={m.key} data-testid={`lift-${m.key}`}>
                <div className="flex flex-wrap items-baseline justify-between gap-2 text-[13.5px]">
                  <span className="font-medium">{m.question} <span className="text-muted">({m.measure})</span></span>
                  <span className={cx("font-display text-[16px] font-bold tabular", m.lift_pts > 0 ? "text-emerald-700" : m.lift_pts < 0 ? "text-red-600" : "text-slate-600")}>{m.lift_pts > 0 ? "+" : ""}{m.lift_pts} pts</span>
                </div>
                <div className="mt-1.5 space-y-1">
                  {[["Saw content", m.exposed_pct, "bg-brand-600"], ["Did not", m.control_pct, "bg-slate-400"]].map(([l, v, c]) => (
                    <div key={l as string} className="flex items-center gap-2 text-[12px]"><span className="w-20 text-muted">{l}</span><div className="h-2.5 flex-1 rounded-full bg-slate-100"><div className={cx("h-2.5 rounded-full", c as string)} style={{ width: `${v}%` }} /></div><span className="w-12 text-right tabular">{v}%</span></div>
                  ))}
                </div>
                <span className={cx("mt-1.5 inline-block rounded-full px-2 py-0.5 text-[11.5px] font-medium", TONE[m.confidence])}>{m.confidence_text}</span>
              </div>
            ))}
          </div>
          <p className="mt-4 text-[12px] text-muted">{r.method}</p>
        </Card>
      )}
    </div>
  );
}
