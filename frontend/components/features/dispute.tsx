"use client";
import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Gavel, ShieldAlert } from "lucide-react";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { Badge, Button, Select, Textarea } from "@/components/ui";

export function DisputeAction({ milestoneId, dealId }: { milestoneId: string; dealId: string }) {
  const qc = useQueryClient();
  const toast = useToast();
  const rules = useQuery({ queryKey: ["dispute-rules"], queryFn: () => api<any>("/disputes/rules") });
  const [open, setOpen] = useState(false);
  const [f, setF] = useState({ rule_ref: "quality_below_spec", reason: "" });
  const m = useMutation({
    mutationFn: () => api(`/milestones/${milestoneId}/dispute`, { body: f }),
    onSuccess: (v) => { qc.setQueryData(["deal", dealId], v); setOpen(false); toast("ok", "Dispute raised — funds for this milestone stay held until a decision"); },
    onError: (e) => toast("err", (e as ApiError).message),
  });
  if (!open) return <Button size="sm" variant="secondary" onClick={() => setOpen(true)}><ShieldAlert className="h-4 w-4" /> Raise dispute</Button>;
  return (
    <div className="mt-2 w-full space-y-3 rounded-xl border border-red-200 bg-red-50/40 p-4 animate-rise">
      <Select label="Which agreed rule was not met?" name="rule_ref" value={f.rule_ref} onChange={(e) => setF({ ...f, rule_ref: e.target.value })} options={(rules.data?.rules ?? []).map((r: any) => ({ value: r.key, label: r.label }))} />
      <Textarea label="What is wrong, with specific evidence" name="reason" rows={3} value={f.reason} onChange={(e) => setF({ ...f, reason: e.target.value })} placeholder="e.g. Reel 2 is 12 seconds long; the agreed checklist says 30–45 seconds." />
      <p className="text-[12px] text-muted">Disputes must point to the agreed terms. Acceptance criteria cannot be changed after work is delivered.</p>
      <div className="flex justify-end gap-2"><Button size="sm" variant="ghost" onClick={() => setOpen(false)}>Cancel</Button><Button size="sm" variant="danger" onClick={() => m.mutate()} loading={m.isPending}>Raise dispute</Button></div>
    </div>
  );
}

const OUTCOME: Record<string, string> = { release: "Released in full", partial: "Partial release", refund: "Refunded", rework: "Rework requested" };

export function DisputeInfo({ dispute }: { dispute: any }) {
  return (
    <div className="mt-3 rounded-xl border border-red-200 bg-red-50/50 p-3 text-[13px]" data-testid="dispute-info">
      <div className="flex items-center justify-between"><span className="flex items-center gap-1.5 font-semibold text-red-800"><Gavel className="h-4 w-4" /> Dispute · {dispute.rule_ref.replace(/_/g, " ")}</span><Badge tone={dispute.status === "resolved" ? "green" : "red"}>{dispute.status === "resolved" ? OUTCOME[dispute.outcome] : "Under review"}</Badge></div>
      <p className="mt-1 text-slate-700">{dispute.reason}</p>
    </div>
  );
}
