"use client";
import { useQuery } from "@tanstack/react-query";
import { FlaskConical } from "lucide-react";
import { api } from "@/lib/api";
import { Card, cx, inr } from "@/components/ui";

const TONE: Record<string, string> = { "95": "bg-emerald-50 text-emerald-700", "90": "bg-sky-50 text-sky-700", not_significant: "bg-slate-100 text-slate-600", too_few: "bg-amber-50 text-amber-800" };
const TITLE: Record<string, string> = { brand_lift: "Brand lift", packaging_ab: "Packaging A/B", concept: "Concept test", taste: "Taste test", price: "Price check", nps: "Net Promoter Score" };
const Bar = ({ pct, tone = "bg-brand-600" }: { pct: number; tone?: string }) => <div className="h-2.5 flex-1 rounded-full bg-slate-100"><div className={cx("h-2.5 rounded-full", tone)} style={{ width: `${Math.min(100, pct)}%` }} /></div>;

/** T33/T34: study results (two-group lift, or per-question summaries, price range and NPS) and cost per verified customer. */
export function StudyResults({ campaignId }: { campaignId: string }) {
  const q = useQuery({ queryKey: ["study", campaignId], queryFn: () => api<any>(`/campaigns/${campaignId}/study`) });
  if (!q.data) return null;
  const r = q.data;
  const kind = r.study?.type;
  return (
    <div className="mb-6 space-y-4">
      <Card className="grid grid-cols-3 gap-3 p-5 text-center" data-testid="cost-per-verified">
        <div><div className="text-[12px] text-muted">Spent so far</div><div className="font-display text-[20px] font-bold tabular">{inr(r.cost.spend)}</div></div>
        <div><div className="text-[12px] text-muted">Verified customers</div><div className="font-display text-[20px] font-bold tabular">{r.cost.verified_customers}</div></div>
        <div><div className="text-[12px] text-muted">Cost per verified customer</div><div className="font-display text-[20px] font-bold tabular">{r.cost.cost_per_verified != null ? inr(r.cost.cost_per_verified) : "—"}</div></div>
      </Card>
      {kind && (
        <Card className="p-5" data-testid="lift-results">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="flex items-center gap-2 font-display text-[17px] font-bold"><FlaskConical className="h-5 w-5 text-brand-600" />{TITLE[kind]} for {r.study.brand}</h3>
            {r.groups ? <span className="text-[12.5px] text-muted">{r.labels[0]}: {r.groups.exposed} · {r.labels[1]}: {r.groups.control}</span> : <span className="text-[12.5px] text-muted">{r.responses} checked answers</span>}
          </div>
          {r.metrics && (
            <div className="mt-4 space-y-4">
              {r.metrics.map((m: any) => (
                <div key={m.key} data-testid={`lift-${m.key}`}>
                  <div className="flex flex-wrap items-baseline justify-between gap-2 text-[13.5px]">
                    <span className="font-medium">{m.question} <span className="text-muted">({m.measure})</span></span>
                    <span className={cx("font-display text-[16px] font-bold tabular", m.lift_pts > 0 ? "text-emerald-700" : m.lift_pts < 0 ? "text-red-600" : "text-slate-600")}>{m.lift_pts > 0 ? "+" : ""}{m.lift_pts} pts</span>
                  </div>
                  <div className="mt-1.5 space-y-1">
                    {[[r.labels[0], m.exposed_pct, "bg-brand-600"], [r.labels[1], m.control_pct, "bg-slate-400"]].map(([l, v, c]) => (
                      <div key={l as string} className="flex items-center gap-2 text-[12px]"><span className="w-24 text-muted">{l}</span><Bar pct={v as number} tone={c as string} /><span className="w-12 text-right tabular">{v}%</span></div>
                    ))}
                  </div>
                  <span className={cx("mt-1.5 inline-block rounded-full px-2 py-0.5 text-[11.5px] font-medium", TONE[m.confidence])}>{m.confidence_text}</span>
                </div>
              ))}
            </div>
          )}
          {r.extra?.nps && (
            <div className="mt-4 flex flex-wrap items-center gap-6 rounded-xl bg-canvas p-4" data-testid="nps">
              <div><div className="text-[12px] text-muted">NPS</div><div className="font-display text-[32px] font-bold tabular">{r.extra.nps.score > 0 ? "+" : ""}{r.extra.nps.score}</div></div>
              <div className="flex-1 space-y-1 text-[12px]">
                {[["Promoters (9–10)", r.extra.nps.promoters_pct, "bg-emerald-500"], ["Passives (7–8)", r.extra.nps.passives_pct, "bg-slate-400"], ["Detractors (0–6)", r.extra.nps.detractors_pct, "bg-red-400"]].map(([l, v, c]) => (
                  <div key={l as string} className="flex items-center gap-2"><span className="w-28 text-muted">{l}</span><Bar pct={v as number} tone={c as string} /><span className="w-12 text-right tabular">{v}%</span></div>
                ))}
              </div>
            </div>
          )}
          {r.extra?.price_range && (
            <div className="mt-4 rounded-xl bg-canvas p-4 text-[13.5px]" data-testid="price-range">
              {r.extra.price_range.optimal != null ? (
                <>
                  <div>Acceptable range: <span className="font-display text-[18px] font-bold tabular">₹{r.extra.price_range.too_cheap_below} – ₹{r.extra.price_range.too_expensive_above}</span></div>
                  <div className="mt-1">Optimal price: <span className="font-semibold">₹{r.extra.price_range.optimal}</span> · Indifferent price: <span className="font-semibold">₹{r.extra.price_range.indifferent}</span></div>
                </>
              ) : null}
              <p className="mt-1 text-[12px] text-muted">{r.extra.price_range.note}</p>
            </div>
          )}
          {r.questions && (
            <div className="mt-4 space-y-4">
              {r.questions.filter((x: any) => !(kind === "price" && x.kind === "number")).map((x: any) => (
                <div key={x.key} data-testid={`q-${x.key}`} className="text-[13.5px]">
                  <div className="font-medium">{x.question}</div>
                  {x.kind === "scale" && <div className="mt-1 text-slate-700">Average <span className="font-semibold tabular">{x.average ?? "—"}</span> · Top-box {x.top_box_pct}%</div>}
                  {x.kind === "yes_no" && <div className="mt-1 flex items-center gap-2 text-[12px]"><span className="w-10 text-muted">Yes</span><Bar pct={x.yes_pct} /><span className="w-12 text-right tabular">{x.yes_pct}%</span></div>}
                  {x.kind === "choice" && <div className="mt-1 space-y-1">{x.options.map((o: any) => <div key={o.option} className="flex items-center gap-2 text-[12px]"><span className="w-24 text-muted">{o.option}</span><Bar pct={o.pct} tone={o.option === "Just right" ? "bg-emerald-500" : "bg-amber-400"} /><span className="w-12 text-right tabular">{o.pct}%</span></div>)}</div>}
                  {x.kind === "text" && (x.samples.length ? <ul className="mt-1 max-h-40 space-y-1 overflow-y-auto text-[12.5px] text-slate-700">{x.samples.slice(0, 8).map((t: string, i: number) => <li key={i} className="rounded-lg bg-canvas px-2 py-1">“{t}”</li>)}</ul> : <div className="text-[12px] text-muted">No answers yet</div>)}
                </div>
              ))}
            </div>
          )}
          <p className="mt-4 text-[12px] text-muted">{r.method}</p>
        </Card>
      )}
    </div>
  );
}
