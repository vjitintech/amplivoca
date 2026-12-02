"use client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { motion } from "framer-motion";
import { AlertTriangle, Info, Lock, MessageSquareQuote, Star, ThumbsUp, Wrench } from "lucide-react";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { Badge, Button, Card, inr, Skeleton } from "@/components/ui";

export function CampaignReport({ c }: { c: any }) {
  const qc = useQueryClient();
  const toast = useToast();
  const q = useQuery({ queryKey: ["report", c.id], queryFn: () => api<any>(`/campaigns/${c.id}/report`) });
  const close = useMutation({
    mutationFn: () => api<any>(`/campaigns/${c.id}/close`, { body: {} }),
    onSuccess: (r) => { toast("ok", `Campaign closed — ${inr(r.refunded_unused_incentives)} unused incentives refunded`); qc.invalidateQueries({ queryKey: ["report", c.id] }); qc.invalidateQueries({ queryKey: ["campaign", c.id] }); },
    onError: (e) => toast("err", (e as ApiError).message),
  });
  if (q.isLoading) return <Skeleton className="h-96" />;
  const r = q.data;
  const f = r.funnel;
  const stages = [["Target", f.target], ["Joined", f.joined], ["Consented", f.consented], ["Submitted", f.submitted], ["Verified & paid", f.verified_paid]] as [string, number][];
  const max = Math.max(f.target, f.joined, 1);
  const maxDist = Math.max(...r.ratings.distribution, 1);
  return (
    <div className="space-y-6" data-testid="report">
      {r.method.caution && <div className="flex items-start gap-2 rounded-2xl border border-amber-200 bg-amber-50 p-4 text-[14px] text-amber-900"><AlertTriangle className="mt-0.5 h-4.5 w-4.5 shrink-0" />{r.method.caution}</div>}
      <div className="grid gap-6 lg:grid-cols-2">
        <Card className="p-6">
          <h3 className="font-display text-[17px] font-semibold">Participation funnel</h3>
          <p className="text-[13px] text-muted">Counted only when the agreed completion rule is met.</p>
          <div className="mt-5 space-y-3">
            {stages.map(([label, v], i) => (
              <div key={label}>
                <div className="mb-1 flex justify-between text-[13px]"><span className="font-medium">{label}</span><span className="tabular text-muted">{v}</span></div>
                <div className="h-7 overflow-hidden rounded-lg bg-slate-100"><motion.div initial={{ width: 0 }} animate={{ width: `${(v / max) * 100}%` }} transition={{ duration: 0.7, delay: i * 0.08, ease: [0.2, 0.8, 0.2, 1] }} className={i === stages.length - 1 ? "h-full rounded-lg bg-gradient-to-r from-emerald-500 to-emerald-400" : "h-full rounded-lg bg-gradient-to-r from-brand-600 to-brand-400"} /></div>
              </div>
            ))}
          </div>
          {(f.flagged > 0 || f.rejected > 0 || f.withdrawn > 0) && <div className="mt-4 flex flex-wrap gap-2 text-[12.5px]">{f.flagged > 0 && <Badge tone="red">{f.flagged} flagged</Badge>}{f.rejected > 0 && <Badge tone="slate">{f.rejected} rejected</Badge>}{f.withdrawn > 0 && <Badge tone="slate">{f.withdrawn} withdrew</Badge>}</div>}
        </Card>
        <Card className="p-6">
          <div className="flex items-start justify-between"><div><h3 className="font-display text-[17px] font-semibold">Experience rating</h3><p className="text-[13px] text-muted">All responses included, regardless of sentiment.</p></div><div className="text-right"><div className="flex items-center gap-1 font-display text-[28px] font-bold tabular"><Star className="h-6 w-6 fill-amber-400 text-amber-400" />{r.ratings.average ?? "—"}</div><div className="text-[12px] text-muted">n = {r.method.sample_size}</div></div></div>
          <div className="mt-5 space-y-2">
            {[5, 4, 3, 2, 1].map((s) => (
              <div key={s} className="flex items-center gap-3 text-[13px]"><span className="w-6 tabular text-muted">{s}★</span><div className="h-3 flex-1 overflow-hidden rounded-full bg-slate-100"><motion.div initial={{ width: 0 }} animate={{ width: `${(r.ratings.distribution[s - 1] / maxDist) * 100}%` }} transition={{ duration: 0.6 }} className={s <= 2 ? "h-full bg-red-400" : s === 3 ? "h-full bg-amber-400" : "h-full bg-emerald-500"} /></div><span className="w-6 text-right tabular">{r.ratings.distribution[s - 1]}</span></div>
            ))}
          </div>
        </Card>
      </div>
      <div className="grid gap-6 lg:grid-cols-2">
        {[["What worked", r.themes.what_worked, <ThumbsUp key="t" className="h-4.5 w-4.5 text-emerald-600" />, "bg-emerald-50 text-emerald-800 ring-emerald-200"], ["What to improve", r.themes.to_improve, <Wrench key="w" className="h-4.5 w-4.5 text-coral-600" />, "bg-orange-50 text-orange-800 ring-orange-200"]].map(([title, themes, icon, tone]: any) => (
          <Card key={title} className="p-6" data-testid={`themes-${title === "What worked" ? "worked" : "improve"}`}>
            <h3 className="flex items-center gap-2 font-display text-[17px] font-semibold">{icon}{title}</h3>
            <p className="text-[13px] text-muted">Recurring themes (mentioned by 2+ participants).</p>
            <div className="mt-4 flex flex-wrap gap-2">{themes.length === 0 ? <span className="text-[13px] text-muted">Not enough repeated mentions yet.</span> : themes.map((t: any) => <span key={t.theme} className={`rounded-full px-3 py-1.5 text-[13px] font-medium ring-1 ${tone}`}>{t.theme.length <= 3 ? t.theme.toUpperCase() : t.theme[0].toUpperCase() + t.theme.slice(1)} <span className="tabular opacity-70">× {t.mentions}</span></span>)}</div>
          </Card>
        ))}
      </div>
      {r.critical_feedback.length > 0 && (
        <Card className="p-6" data-testid="critical">
          <h3 className="flex items-center gap-2 font-display text-[17px] font-semibold"><MessageSquareQuote className="h-5 w-5 text-red-500" />Critical and mixed feedback</h3>
          <p className="text-[13px] text-muted">Preserved in full — the business can respond but cannot remove valid negative findings.</p>
          <div className="mt-4 grid gap-3 md:grid-cols-2">{r.critical_feedback.map((x: any, i: number) => <blockquote key={i} className="rounded-xl border-l-4 border-red-300 bg-red-50/40 px-4 py-3 text-[14px]"><div className="mb-1 text-[12px] font-semibold text-red-700">{x.rating}★</div>&ldquo;{x.what_to_improve}&rdquo;</blockquote>)}</div>
        </Card>
      )}
      <div className="grid gap-6 lg:grid-cols-[1.4fr_1fr]">
        <Card className="p-6">
          <h3 className="flex items-center gap-2 font-display text-[17px] font-semibold"><Info className="h-4.5 w-4.5 text-brand-600" />Method</h3>
          <dl className="mt-3 grid grid-cols-2 gap-3 text-[13.5px]">
            <div><dt className="text-muted">Sample size</dt><dd className="font-semibold tabular">{r.method.sample_size}</dd></div>
            <div><dt className="text-muted">Cities</dt><dd className="font-semibold capitalize">{r.cities.join(", ")}</dd></div>
            <div><dt className="text-muted">Collected</dt><dd className="font-semibold">{r.method.collected_from ? `${new Date(r.method.collected_from).toLocaleDateString("en-IN", { dateStyle: "medium" })} – ${new Date(r.method.collected_to).toLocaleDateString("en-IN", { dateStyle: "medium" })}` : "—"}</dd></div>
            <div><dt className="text-muted">Completion rule</dt><dd>{r.method.completion_rule}</dd></div>
          </dl>
          <p className="mt-3 text-[12.5px] text-muted">{r.method.note}</p>
        </Card>
        <Card className="p-6">
          <h3 className="font-display text-[17px] font-semibold">Incentive pool</h3>
          <div className="mt-3 space-y-2 text-[14px]"><div className="flex justify-between"><span className="text-muted">Funded</span><span className="tabular font-semibold">{inr(r.money.pool_funded)}</span></div><div className="flex justify-between"><span className="text-muted">Paid to participants</span><span className="tabular font-semibold text-emerald-700">{inr(r.money.incentives_paid)}</span></div><div className="flex justify-between"><span className="text-muted">Remaining (refunded on close)</span><span className="tabular font-semibold">{inr(r.money.pool_remaining)}</span></div></div>
          {["recruiting", "live"].includes(r.status) && c.owner_profile && <Button className="mt-5 w-full" variant="secondary" onClick={() => close.mutate()} loading={close.isPending}><Lock className="h-4 w-4" /> Close campaign and refund unused</Button>}
        </Card>
      </div>
    </div>
  );
}
