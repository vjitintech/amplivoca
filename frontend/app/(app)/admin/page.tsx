"use client";
import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { CheckCircle2, ShieldAlert, ShieldCheck, XCircle } from "lucide-react";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { Badge, Button, Card, EmptyState, PageHeader, Skeleton, StatusBadge, Textarea, cx } from "@/components/ui";

const TABS = ["pending", "needs_info", "approved", "rejected"];

export default function AdminPage() {
  const qc = useQueryClient();
  const toast = useToast();
  const [tab, setTab] = useState("pending");
  const [open, setOpen] = useState<string | null>(null);
  const [reason, setReason] = useState("");
  const q = useQuery({ queryKey: ["queue", tab], queryFn: () => api<any>(`/admin/verifications?status=${tab}`) });
  const audit = useQuery({ queryKey: ["audit"], queryFn: () => api<any>("/admin/audit/verify") });
  const decide = useMutation({
    mutationFn: ({ id, decision }: { id: string; decision: string }) => api(`/admin/verifications/${id}/decide`, { body: { decision, reason: reason || null } }),
    onSuccess: (_, v) => { toast("ok", v.decision === "approve" ? "Approved" : "Decision recorded"); setOpen(null); setReason(""); qc.invalidateQueries({ queryKey: ["queue"] }); qc.invalidateQueries({ queryKey: ["audit"] }); },
    onError: (e) => toast("err", (e as ApiError).message),
  });
  return (
    <div>
      <PageHeader title="Verification queue" subtitle="Documented criteria, a reason for every non-approval, and a tamper-evident audit trail." />
      <div className="mb-6 grid gap-4 sm:grid-cols-3">
        <Card className="flex items-center gap-4 p-5" data-testid="audit-card">
          <span className={cx("grid h-11 w-11 place-items-center rounded-2xl", audit.data?.valid ? "bg-emerald-50 text-emerald-600" : "bg-red-50 text-red-600")}>{audit.data?.valid ? <ShieldCheck /> : <ShieldAlert />}</span>
          <div>
            <div className="text-[13px] text-muted">Audit chain</div>
            <div className="font-display text-[17px] font-semibold">{audit.isLoading ? "Checking…" : audit.data?.valid ? `Intact · ${audit.data.events} events` : "Broken — investigate"}</div>
          </div>
        </Card>
      </div>
      <div className="mb-4 flex gap-1 rounded-xl bg-white p-1 ring-1 ring-line w-fit">
        {TABS.map((t) => (
          <button key={t} onClick={() => setTab(t)} className={cx("rounded-lg px-3.5 py-1.5 text-[13.5px] font-medium capitalize", tab === t ? "bg-brand-600 text-white" : "text-slate-600 hover:bg-canvas")}>{t.replace("_", " ")}</button>
        ))}
      </div>
      {q.isLoading ? <Skeleton className="h-64" /> : q.data.items.length === 0 ? (
        <EmptyState icon={<CheckCircle2 />} title="Nothing here" body="No cases in this state." />
      ) : (
        <div className="space-y-3" data-testid="queue">
          {q.data.items.map((c: any) => (
            <Card key={c.id} className="p-5">
              <div className="flex flex-wrap items-start justify-between gap-4">
                <div>
                  <div className="flex items-center gap-2">
                    <span className="font-display text-[16px] font-semibold">{c.organisation?.legal_name ?? c.display_name}</span>
                    <Badge tone="brand" className="capitalize">{c.role}</Badge>
                    <StatusBadge status={c.status} />
                  </div>
                  <div className="mt-1 text-[13px] text-muted">
                    {c.check_type.replace("_", " ").toUpperCase()} · submitted {new Date(c.created_at).toLocaleString("en-IN", { dateStyle: "medium", timeStyle: "short" })}
                    {c.organisation && <> · {c.organisation.entity_type} · PAN <span className="font-mono">{c.organisation.pan ?? "—"}</span>{c.organisation.cin && <> · CIN <span className="font-mono">{c.organisation.cin}</span></>}</>}
                  </div>
                  {c.reason && <div className="mt-2 text-[13px] text-amber-800">Reason: {c.reason}</div>}
                  {c.risk_flags?.map((f: string) => <div key={f} className="mt-2 inline-flex items-center gap-1.5 rounded-lg bg-red-50 px-2.5 py-1 text-[12.5px] font-medium text-red-700" data-testid="risk-flag"><ShieldAlert className="h-3.5 w-3.5" />{f} — review before approving</div>)}
                </div>
                {c.status === "pending" && (
                  <div className="flex gap-2">
                    <Button size="sm" onClick={() => decide.mutate({ id: c.id, decision: "approve" })}><CheckCircle2 className="h-4 w-4" /> Approve</Button>
                    <Button size="sm" variant="secondary" onClick={() => setOpen(open === c.id ? null : c.id)}>More info / reject</Button>
                  </div>
                )}
              </div>
              {open === c.id && (
                <div className="mt-4 space-y-3 border-t border-line pt-4 animate-rise">
                  <Textarea label="Reason shown to the applicant" name="reason" value={reason} onChange={(e) => setReason(e.target.value)} placeholder="e.g. The PAN image is unreadable — please upload a clearer copy." />
                  <div className="flex justify-end gap-2">
                    <Button size="sm" variant="secondary" onClick={() => decide.mutate({ id: c.id, decision: "needs_info" })}>Request more information</Button>
                    <Button size="sm" variant="danger" onClick={() => decide.mutate({ id: c.id, decision: "reject" })}><XCircle className="h-4 w-4" /> Reject</Button>
                  </div>
                </div>
              )}
            </Card>
          ))}
        </div>
      )}
    </div>
  );
}
