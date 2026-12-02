"use client";
import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Gavel, PackageCheck, Scale } from "lucide-react";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { Badge, Button, Card, EmptyState, inr, PageHeader, Skeleton, Textarea, cx } from "@/components/ui";

export default function Disputes() {
  const q = useQuery({ queryKey: ["admin-disputes"], queryFn: () => api<any>("/admin/disputes?status=open") });
  return (
    <div>
      <PageHeader title="Disputes" subtitle="Decide on evidence and the agreed terms. Outcomes are proportional and every decision is recorded." />
      {q.isLoading ? <Skeleton className="h-64" /> : q.data.items.length === 0 ? <EmptyState icon={<Scale />} title="No open disputes" body="Nothing needs a decision right now." /> : (
        <div className="space-y-4" data-testid="disputes">{q.data.items.map((d: any) => <DisputeCard key={d.id} d={d} />)}</div>
      )}
    </div>
  );
}

function DisputeCard({ d }: { d: any }) {
  const qc = useQueryClient();
  const toast = useToast();
  const [outcome, setOutcome] = useState("partial");
  const [share, setShare] = useState(50);
  const [note, setNote] = useState("");
  const m = useMutation({
    mutationFn: () => api(`/admin/disputes/${d.id}/decide`, { body: { outcome, release_bps: outcome === "partial" ? share * 100 : null, note } }),
    onSuccess: () => { toast("ok", "Decision recorded and funds settled"); qc.invalidateQueries({ queryKey: ["admin-disputes"] }); },
    onError: (e) => toast("err", (e as ApiError).message),
  });
  const toProvider = outcome === "release" ? d.milestone.amount : outcome === "partial" ? Math.floor((d.milestone.amount * share) / 100) : 0;
  return (
    <Card className="p-6">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <div className="flex items-center gap-2"><Gavel className="h-5 w-5 text-red-600" /><span className="font-display text-[18px] font-semibold">{d.deal_title}</span></div>
          <div className="mt-0.5 text-[13px] text-muted">{d.owner} vs {d.provider} · raised {new Date(d.created_at).toLocaleString("en-IN", { dateStyle: "medium", timeStyle: "short" })}</div>
        </div>
        <Badge tone="red">{d.rule}</Badge>
      </div>
      <div className="mt-5 grid gap-4 lg:grid-cols-3">
        <div className="rounded-xl bg-canvas p-4"><div className="text-[12px] font-semibold uppercase tracking-wider text-muted">Agreed acceptance</div><p className="mt-1 text-[13.5px]">{d.milestone.acceptance}</p><div className="mt-2 font-display text-[16px] font-bold tabular">{inr(d.milestone.amount)}</div></div>
        <div className="rounded-xl bg-canvas p-4"><div className="text-[12px] font-semibold uppercase tracking-wider text-muted">Evidence submitted</div>{d.evidence.map((e: any, i: number) => <p key={i} className="mt-1 flex gap-1.5 text-[13.5px]"><PackageCheck className="mt-0.5 h-4 w-4 shrink-0 text-brand-600" />{e.description}</p>)}</div>
        <div className="rounded-xl border border-red-200 bg-red-50/50 p-4"><div className="text-[12px] font-semibold uppercase tracking-wider text-red-700">Dispute reason</div><p className="mt-1 text-[13.5px]">{d.reason}</p></div>
      </div>
      <div className="mt-5 border-t border-line pt-5">
        <div className="flex flex-wrap gap-2">
          {["release", "partial", "refund", "rework"].map((o) => (
            <button key={o} onClick={() => setOutcome(o)} className={cx("rounded-xl border px-4 py-2 text-[13.5px] font-medium capitalize transition", outcome === o ? "border-brand-500 bg-brand-600 text-white" : "border-line bg-white hover:border-brand-300")}>{o === "partial" ? "Partial release" : o === "rework" ? "Request rework" : o === "release" ? "Release in full" : "Refund in full"}</button>
          ))}
        </div>
        {outcome === "partial" && (
          <div className="mt-4">
            <label className="flex items-center justify-between text-[13px] font-medium" htmlFor={`share-${d.id}`}><span>Share released to provider</span><span className="tabular">{share}% · {inr(toProvider)}</span></label>
            <input id={`share-${d.id}`} type="range" min={5} max={95} step={5} value={share} onChange={(e) => setShare(Number(e.target.value))} className="mt-2 w-full accent-brand-600" />
          </div>
        )}
        <div className="mt-4"><Textarea label="Decision note (shared with both parties)" name={`note-${d.id}`} rows={2} value={note} onChange={(e) => setNote(e.target.value)} /></div>
        <div className="mt-3 flex items-center justify-between gap-3">
          <span className="text-[13px] text-muted">{outcome === "rework" ? "Funds stay held; the provider resubmits evidence." : `Provider receives ${inr(toProvider)}; the remainder (with its fee and GST) is refunded.`}</span>
          <Button onClick={() => m.mutate()} loading={m.isPending}>Record decision</Button>
        </div>
      </div>
    </Card>
  );
}
