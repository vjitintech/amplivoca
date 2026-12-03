"use client";
import { use, useState } from "react";
import Link from "next/link";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ArrowLeft } from "lucide-react";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { Badge, Button, Card, cx, PageHeader, Skeleton, StatusBadge } from "@/components/ui";
import { Avatar } from "@/components/features/avatar";
import { ExtLink, OwnershipBadge } from "@/components/features/ownership";
import { BRAND_LINK_LABEL } from "@/lib/format";

const OPTS = [
  { v: "verified", label: "Verified", cls: "bg-emerald-600 text-white" },
  { v: "not_provided", label: "Not provided", cls: "bg-amber-500 text-white" },
  { v: "not_applicable", label: "N/A", cls: "bg-slate-500 text-white" },
];

export default function AdminBrand({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params);
  const qc = useQueryClient();
  const toast = useToast();
  const q = useQuery({ queryKey: ["admin-brand", id], queryFn: () => api<any>(`/admin/brands/${id}`) });
  const [reason, setReason] = useState("");
  const refresh = () => { qc.invalidateQueries({ queryKey: ["admin-brand", id] }); qc.invalidateQueries({ queryKey: ["brand-board"] }); };
  const decide = useMutation({
    mutationFn: (decision: string) => api(`/admin/verifications/${q.data.case.id}/decide`, { body: { decision, reason: reason || undefined } }),
    onSuccess: () => { toast("ok", "Decision recorded"); refresh(); },
    onError: (e) => toast("err", (e as ApiError).message),
  });
  const recheck = useMutation({ mutationFn: () => api<any>(`/admin/brands/${id}/recheck`, { body: {} }), onSuccess: (d) => { toast("ok", `Re-check recorded — next on ${new Date(d.next_check_on).toLocaleDateString("en-IN", { dateStyle: "medium" })}`); refresh(); }, onError: (e) => toast("err", (e as ApiError).message) });
  if (q.isLoading) return <Skeleton className="h-96" />;
  const b = q.data;
  const pending = b.checklist.filter((i: any) => i.status === "pending").length;
  return (
    <div>
      <Link href="/admin/brands" className="mb-3 inline-flex items-center gap-1 text-[13.5px] text-muted hover:text-brand-700"><ArrowLeft className="h-4 w-4" /> All brands</Link>
      <PageHeader title={b.name} subtitle={`${b.entity_type} · ${b.brand_kind.replace("_", " ")}${b.city ? ` · ${b.city}` : ""}`} actions={<StatusBadge status={b.status} />} />
      <div className="grid gap-6 lg:grid-cols-[1.5fr_1fr]">
        <Card className="p-6" data-testid="checklist">
          <div className="flex items-center justify-between"><h2 className="font-display text-[18px] font-semibold">Document checklist</h2><span className="text-[13px] text-muted tabular">{b.checklist.length - pending}/{b.checklist.length} reviewed</span></div>
          <ul className="mt-4 divide-y divide-line">
            {b.checklist.map((i: any) => <Item key={i.item} org={id} i={i} onDone={refresh} />)}
          </ul>
        </Card>
        <div className="space-y-6">
          <Card className="p-6">
            <div className="flex items-center gap-3"><Avatar name={b.name} url={b.logo_url} className="h-12 w-12 p-1 text-[18px] ring-1 ring-line" /><div className="text-[13.5px]"><div className="font-semibold">Submitted details</div><div className="text-muted">Contact: {b.contact_email ?? "—"}</div></div></div>
            <dl className="mt-4 grid grid-cols-2 gap-2 text-[13px]">
              {[["CIN", b.cin], ["PAN", b.pan], ["GSTIN", b.gstin], ["Udyam", b.udyam], ["DPIIT", b.dpiit], ["Founded", b.founded_year]].map(([k, v]) => <div key={k as string}><dt className="text-muted">{k}</dt><dd className="font-mono">{v ?? "—"}</dd></div>)}
            </dl>
            <div className="mt-4 space-y-1.5">{b.links.map((l: any) => <div key={l.id} className="flex items-center justify-between gap-2 text-[13px]"><ExtLink href={l.url}>{BRAND_LINK_LABEL[l.kind] ?? l.kind}</ExtLink><OwnershipBadge value={l.ownership} /></div>)}</div>
          </Card>
          <Card className="p-6" data-testid="decision">
            <h2 className="font-display text-[18px] font-semibold">Decision</h2>
            {b.status === "approved" ? (
              <>
                <p className="mt-2 text-[13.5px] text-slate-700">Verified {b.verified_at ? new Date(b.verified_at).toLocaleDateString("en-IN", { dateStyle: "medium" }) : "—"} · next check <span className="font-semibold">{b.next_check_on ? new Date(b.next_check_on).toLocaleDateString("en-IN", { dateStyle: "medium" }) : "—"}</span></p>
                <p className="mt-1 text-[12.5px] text-muted">Re-review the checklist above, then record the 4-monthly re-check.</p>
                <Button className="mt-3 w-full" onClick={() => recheck.mutate()} loading={recheck.isPending}>Record re-check complete</Button>
              </>
            ) : (
              <>
                {pending > 0 && <p className="mt-2 rounded-xl bg-amber-50 p-3 text-[13px] text-amber-900">{pending} item{pending === 1 ? "" : "s"} not yet reviewed.</p>}
                <textarea value={reason} onChange={(e) => setReason(e.target.value)} rows={2} aria-label="Reason" placeholder="Reason (required for needs info / reject — the brand sees this)" className="mt-3 w-full rounded-xl border border-line p-2.5 text-[13.5px]" />
                <div className="mt-3 grid grid-cols-3 gap-2">
                  <Button size="sm" onClick={() => decide.mutate("approve")} disabled={!b.case || pending > 0}>Approve</Button>
                  <Button size="sm" variant="secondary" onClick={() => decide.mutate("needs_info")} disabled={!b.case}>Needs info</Button>
                  <Button size="sm" variant="secondary" onClick={() => decide.mutate("reject")} disabled={!b.case}>Reject</Button>
                </div>
              </>
            )}
          </Card>
        </div>
      </div>
    </div>
  );
}

function Item({ org, i, onDone }: { org: string; i: any; onDone: () => void }) {
  const toast = useToast();
  const [note, setNote] = useState(i.note ?? "");
  const m = useMutation({ mutationFn: (status: string) => api(`/admin/brands/${org}/items/${i.item}`, { method: "PUT", body: { status, note } }), onSuccess: onDone, onError: (e) => toast("err", (e as ApiError).message) });
  return (
    <li className="py-3.5" data-testid={`item-${i.item}`}>
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="min-w-0 flex-1"><div className="flex items-center gap-2 text-[14.5px] font-semibold">{i.label}{i.status !== "pending" && <Badge tone={i.status === "verified" ? "green" : i.status === "not_provided" ? "amber" : "slate"}>{i.status.replace("_", " ")}</Badge>}</div><div className="mt-0.5 text-[12.5px] text-muted">{i.guidance}</div></div>
        <div className="flex gap-1.5">{OPTS.map((o) => <button key={o.v} onClick={() => m.mutate(o.v)} className={cx("rounded-lg px-2.5 py-1.5 text-[12.5px] font-semibold ring-1 ring-line transition", i.status === o.v ? o.cls : "bg-white text-slate-700 hover:bg-canvas")}>{o.label}</button>)}</div>
      </div>
      <input value={note} onChange={(e) => setNote(e.target.value)} onBlur={() => note !== (i.note ?? "") && i.status !== "pending" && m.mutate(i.status)} aria-label={`Private note for ${i.label}`} placeholder="Private note (reviewers only)" className="mt-2 h-8 w-full rounded-lg border border-line px-2.5 text-[12.5px]" />
    </li>
  );
}
