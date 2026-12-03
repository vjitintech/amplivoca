"use client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ProofImage } from "./proof";
import { AlertTriangle, CheckCircle2, Star, Wallet, XCircle } from "lucide-react";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { Button, Card, EmptyState, inr, Skeleton, StatusBadge } from "@/components/ui";
import { CampaignReport } from "@/components/features/campaign-report";

export function CampaignOps({ c, view }: { c: any; view: string }) {
  if (view === "report") return <CampaignReport c={c} />;
  return <Participants c={c} />;
}

function Participants({ c }: { c: any }) {
  const qc = useQueryClient();
  const toast = useToast();
  const q = useQuery({ queryKey: ["participants", c.id], queryFn: () => api<any>(`/campaigns/${c.id}/participations`), enabled: c.status !== "draft" && c.status !== "published" });
  const refresh = () => { qc.invalidateQueries({ queryKey: ["participants", c.id] }); qc.invalidateQueries({ queryKey: ["campaign", c.id] }); };
  const wallet = useQuery({ queryKey: ["wallet"], queryFn: () => api<any>("/wallet"), enabled: c.status === "lead_selected" && c.you !== "lead" });
  const fund = useMutation({ mutationFn: (source: "partner" | "wallet" = "partner") => api(`/campaigns/${c.id}/fund-incentives`, { body: { source } }), onSuccess: () => { refresh(); toast("ok", "Incentive pool funded — recruiting is open"); }, onError: (e) => toast("err", (e as ApiError).message) });
  const verify = useMutation({ mutationFn: ({ id, approve }: { id: string; approve: boolean }) => api(`/participations/${id}/verify`, { body: { approve, reason: approve ? null : "Evidence does not match the task" } }), onSuccess: (_, v) => { refresh(); toast("ok", v.approve ? "Verified — incentive paid" : "Submission rejected"); }, onError: (e) => toast("err", (e as ApiError).message) });
  if (c.status === "lead_selected") {
    const fee = Math.floor((c.incentive_per_participant * c.platform_fee_bps) / 10000);
    const gst = Math.floor((fee * 1800) / 10000);
    const total = (c.incentive_per_participant + fee + gst) * c.target_participants;
    return (
      <Card className="max-w-xl p-6">
        <h2 className="font-display text-[18px] font-semibold">Fund the participant incentive pool</h2>
        <p className="mt-1 text-[14px] text-muted">Recruiting opens once incentives are funded. Unused incentives are refunded when the campaign closes.</p>
        <div className="mt-4 font-display text-[26px] font-bold tabular">{inr(total)}</div>
        <div className="text-[12.5px] text-muted">{c.target_participants} × ({inr(c.incentive_per_participant)} + {inr(fee)} fee + {inr(gst)} GST)</div>
        <div className="mt-5 flex flex-wrap gap-2"><Button onClick={() => fund.mutate("partner")} loading={fund.isPending}><Wallet className="h-4 w-4" /> Fund {inr(total)}</Button>
        {wallet.data && wallet.data.balance >= total && <Button variant="secondary" onClick={() => fund.mutate("wallet")} loading={fund.isPending}>Pay from wallet ({inr(wallet.data.balance)})</Button>}</div>
      </Card>
    );
  }
  if (!q.data) return q.isLoading ? <Skeleton className="h-48" /> : <EmptyState title="Participants appear once the campaign is recruiting" />;
  const items = q.data.items;
  return (
    <div className="space-y-4">
      <div className="grid gap-4 sm:grid-cols-4">
        {[["Joined", items.length], ["Submitted", items.filter((p: any) => ["submitted", "paid", "flagged", "rejected"].includes(p.status)).length], ["Verified & paid", items.filter((p: any) => p.status === "paid").length], ["Flagged", items.filter((p: any) => p.status === "flagged").length]].map(([l, v]) => (
          <Card key={l as string} className="p-4"><div className="text-[12.5px] text-muted">{l}</div><div className="font-display text-[24px] font-bold tabular">{v as number}<span className="text-[14px] font-medium text-muted"> / {c.target_participants}</span></div></Card>
        ))}
      </div>
      {items.length === 0 ? <EmptyState title="No participants yet" body="Share the task with your network — it's visible to participants in the campaign cities." /> : (
        <Card className="divide-y divide-line" data-testid="participants">
          {items.map((p: any) => (
            <div key={p.id} className="flex flex-wrap items-start gap-4 p-4">
              <div className="grid h-10 w-10 place-items-center rounded-xl bg-brand-50 font-display font-bold text-brand-700">{p.name[0]}</div>
              <div className="min-w-[200px] flex-1">
                <div className="flex items-center gap-2 text-[14.5px] font-semibold">{p.name}{p.status === "flagged" && <span className="flex items-center gap-1 text-[12px] font-medium text-red-700"><AlertTriangle className="h-3.5 w-3.5" />{p.proof_reused ? "Proof image reused from another participant — review" : "Possible duplicate — review"}</span>}</div>
                {p.answers ? (
                  <div className="mt-1 space-y-0.5 text-[13.5px] text-slate-700">
                    <div className="flex items-center gap-1">{[1, 2, 3, 4, 5].map((n) => <Star key={n} className={n <= p.rating ? "h-3.5 w-3.5 fill-amber-400 text-amber-400" : "h-3.5 w-3.5 text-slate-300"} />)}</div>
                    <div><span className="text-muted">Worked:</span> {p.answers.what_worked}</div>
                    <div><span className="text-muted">Improve:</span> {p.answers.what_to_improve}</div>
                    <div className="text-[12.5px] text-muted">Evidence: {p.answers.evidence}</div>
                  </div>
                ) : <div className="text-[13px] text-muted">{p.consented ? "Consented · task in progress" : "Joined · awaiting consent"}</div>}
              </div>
              {p.has_proof && <ProofImage pid={p.id} />}
              <div className="flex items-center gap-2">
                {["submitted", "flagged"].includes(p.status) && p.answers ? (<>
                  <Button size="sm" variant="ghost" onClick={() => verify.mutate({ id: p.id, approve: false })}><XCircle className="h-4 w-4" /> Reject</Button>
                  <Button size="sm" onClick={() => verify.mutate({ id: p.id, approve: true })}><CheckCircle2 className="h-4 w-4" /> Verify & pay</Button>
                </>) : <StatusBadge status={p.status} />}
              </div>
            </div>
          ))}
        </Card>
      )}
    </div>
  );
}
