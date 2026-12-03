"use client";
import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Clock, ExternalLink, Landmark, PackageCheck, Upload, Wallet } from "lucide-react";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { Button, Card, inr, Input, MoneyBreakdown, StatusBadge, Textarea, cx } from "@/components/ui";
import { DisputeAction, DisputeInfo } from "@/components/features/dispute";

const FLOW = ["pending", "funded", "submitted", "released"];

function Tracker({ status }: { status: string }) {
  const idx = status === "disputed" ? 2 : status === "refunded" ? 3 : FLOW.indexOf(status);
  const labels = ["Awaiting funds", "Funded & held", "Under review", status === "refunded" ? "Refunded" : "Paid out"];
  return (
    <div className="mt-3 grid grid-cols-4 gap-1.5" data-testid="money-tracker">
      {labels.map((l, i) => (
        <div key={l}>
          <div className={cx("h-1.5 rounded-full transition-colors duration-700", i <= idx ? (status === "disputed" && i === 2 ? "bg-red-400" : status === "refunded" && i === 3 ? "bg-slate-400" : "bg-emerald-500") : "bg-slate-200")} />
          <div className={cx("mt-1 text-[11px]", i <= idx ? "text-slate-700" : "text-muted")}>{l}</div>
        </div>
      ))}
    </div>
  );
}

function Money({ id }: { id: string }) {
  const q = useQuery({ queryKey: ["money", id], queryFn: () => api<any>(`/milestones/${id}/money`) });
  if (!q.data) return null;
  const m = q.data;
  return (
    <div className="mt-3 grid grid-cols-3 gap-2 rounded-xl bg-canvas p-3 text-center" data-testid="money-lines">
      <div><div className="font-display text-[14px] font-bold tabular">{inr(m.held)}</div><div className="text-[11px] text-muted">Held by partner</div></div>
      <div><div className="font-display text-[14px] font-bold tabular text-emerald-700">{inr(m.released_to_provider)}</div><div className="text-[11px] text-muted">Paid to provider</div></div>
      <div><div className="font-display text-[14px] font-bold tabular">{inr(m.refunded_to_owner)}</div><div className="text-[11px] text-muted">Refunded</div></div>
    </div>
  );
}

export function Milestones({ d }: { d: any }) {
  const qc = useQueryClient();
  const toast = useToast();
  const [fundOpen, setFundOpen] = useState<string | null>(null);
  const [evOpen, setEvOpen] = useState<string | null>(null);
  const [ev, setEv] = useState({ description: "", url: "" });
  const owner = d.you === "owner";
  const after = (msg: string) => ({
    onSuccess: (v: any) => { qc.setQueryData(["deal", d.id], v); qc.invalidateQueries({ queryKey: ["money"] }); setFundOpen(null); setEvOpen(null); toast("ok", msg); },
    onError: (e: unknown) => toast("err", (e as ApiError).message),
  });
  const wallet = useQuery({ queryKey: ["wallet"], queryFn: () => api<any>("/wallet"), enabled: owner && d.division === "a" });
  const fund = useMutation({ mutationFn: ({ id, source }: { id: string; source: "partner" | "wallet" }) => api(`/milestones/${id}/fund`, { body: { source } }), ...after("Milestone funded — held until you approve the work") });
  const submit = useMutation({ mutationFn: (id: string) => api(`/milestones/${id}/evidence`, { body: { description: ev.description, url: ev.url || null } }), ...after("Evidence submitted — review window started") });
  const approve = useMutation({ mutationFn: (id: string) => api(`/milestones/${id}/approve`, { body: {} }), ...after("Approved — payout released") });
  if (!d.milestones.length) return null;
  return (
    <Card className="p-5" data-testid="milestones">
      <h2 className="font-display text-[17px] font-semibold">Milestones & payments</h2>
      <ul className="mt-3 space-y-3">
        {d.milestones.map((m: any) => {
          const fee = Math.floor((m.amount * (d.fee_bps ?? 1000)) / 10000);
          const gst = Math.floor((fee * 1800) / 10000);
          return (
            <li key={m.id} className="rounded-xl border border-line p-4" data-testid="milestone">
              <div className="flex items-start justify-between gap-3">
                <div><div className="text-[14.5px] font-semibold">{m.title}</div><div className="mt-0.5 font-display text-[18px] font-bold tabular">{inr(m.amount)}</div></div>
                <StatusBadge status={m.status} />
              </div>
              <Tracker status={m.status} />
              {m.status !== "pending" && <Money id={m.id} />}
              {m.review_deadline && m.status === "submitted" && (
                <div className="mt-3 flex items-center gap-1.5 text-[12.5px] text-amber-800"><Clock className="h-3.5 w-3.5" />Review by {new Date(m.review_deadline).toLocaleString("en-IN", { dateStyle: "medium", timeStyle: "short" })} — auto-approved after this if no dispute.</div>
              )}
              {m.evidence.length > 0 && (
                <div className="mt-3 space-y-1.5">
                  {m.evidence.map((e: any) => (
                    <div key={e.id} className="flex items-start gap-2 rounded-lg bg-canvas px-3 py-2 text-[13px]"><PackageCheck className="mt-0.5 h-4 w-4 shrink-0 text-brand-600" /><div><div>{e.description}</div>{e.url && <a href={e.url} target="_blank" rel="noreferrer" className="flex items-center gap-1 text-brand-700 hover:underline">{e.url}<ExternalLink className="h-3 w-3" /></a>}</div></div>
                  ))}
                </div>
              )}
              {m.dispute && <DisputeInfo dispute={m.dispute} />}

              {owner && m.status === "pending" && (fundOpen === m.id ? (
                <div className="mt-4 space-y-3 animate-rise">
                  <MoneyBreakdown rows={[{ label: "Creator / lead receives", value: m.amount, hint: "Released only after you approve" }, { label: `Platform fee (${(d.fee_bps ?? 1000) / 100}%)`, value: fee }, { label: "GST on fee (18%)", value: gst }]} total={{ label: "You pay now", value: m.amount + fee + gst }} />
                  <p className="flex items-center gap-1.5 text-[12.5px] text-muted"><Landmark className="h-3.5 w-3.5" />Funds are held by an RBI-authorised payment partner, not by Amplivoca.</p>
                  <div className="flex justify-end gap-2"><Button size="sm" variant="ghost" onClick={() => setFundOpen(null)}>Cancel</Button>{wallet.data && wallet.data.balance >= m.amount + fee + gst && <Button size="sm" variant="secondary" data-testid="pay-wallet" onClick={() => fund.mutate({ id: m.id, source: "wallet" })} loading={fund.isPending}>Pay from wallet ({inr(wallet.data.balance)})</Button>}<Button size="sm" onClick={() => fund.mutate({ id: m.id, source: "partner" })} loading={fund.isPending}><Wallet className="h-4 w-4" /> Pay {inr(m.amount + fee + gst)}</Button></div>
                </div>
              ) : <Button className="mt-4 w-full" size="sm" onClick={() => setFundOpen(m.id)}><Wallet className="h-4 w-4" /> Fund milestone</Button>)}

              {!owner && m.status === "funded" && (evOpen === m.id ? (
                <div className="mt-4 space-y-3 animate-rise">
                  <Textarea label="What was delivered" name="evidence" rows={2} value={ev.description} onChange={(e) => setEv({ ...ev, description: e.target.value })} placeholder="e.g. Reel 1 and reel 2 published with #ad disclosure; 3 stories posted." />
                  <Input label="Link (optional)" name="evidence_url" placeholder="https://instagram.com/p/…" value={ev.url} onChange={(e) => setEv({ ...ev, url: e.target.value })} />
                  <div className="flex justify-end gap-2"><Button size="sm" variant="ghost" onClick={() => setEvOpen(null)}>Cancel</Button><Button size="sm" onClick={() => submit.mutate(m.id)} loading={submit.isPending}>Submit evidence</Button></div>
                </div>
              ) : <Button className="mt-4 w-full" size="sm" onClick={() => setEvOpen(m.id)}><Upload className="h-4 w-4" /> Submit evidence</Button>)}
              {!owner && m.status === "pending" && <p className="mt-3 text-[12.5px] text-muted">Waiting for the business to fund this milestone. Start work once it shows as funded.</p>}

              {owner && m.status === "submitted" && (
                <div className="mt-4 flex flex-wrap gap-2">
                  <Button size="sm" className="flex-1" onClick={() => approve.mutate(m.id)} loading={approve.isPending}><PackageCheck className="h-4 w-4" /> Approve & release</Button>
                  <DisputeAction milestoneId={m.id} dealId={d.id} />
                </div>
              )}
            </li>
          );
        })}
      </ul>
    </Card>
  );
}
