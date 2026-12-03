"use client";
import Link from "next/link";
import { StudyResults } from "@/components/features/study-results";
import { use, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ArrowRight, CheckCircle2, ClipboardList, FileCheck2, MapPin, Target } from "lucide-react";
import { useSession, useToast } from "@/components/providers";
import { activeProfile, api, ApiError } from "@/lib/api";
import { KIND_LABEL } from "@/lib/labels";
import { Badge, Button, Card, cx, EmptyState, inr, Input, MoneyBreakdown, PageHeader, ScoreRing, Skeleton, StatusBadge, Textarea } from "@/components/ui";
import { CampaignOps } from "@/components/features/campaign-ops";

export default function CampaignDetail({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params);
  const { session } = useSession();
  const role = activeProfile(session)?.role;
  const q = useQuery({ queryKey: ["campaign", id], queryFn: () => api<any>(`/campaigns/${id}`) });
  const [tab, setTab] = useState("overview");
  if (q.isLoading) return <Skeleton className="h-96" />;
  const c = q.data;
  const isOwner = role === "business" && c.owner_profile === activeProfile(session)?.id;
  const isLead = role === "lead" && c.lead_profile === activeProfile(session)?.id;
  const tabs = isOwner ? ["overview", "leads", "participants", "report"] : isLead ? ["overview", "participants"] : ["overview"];
  return (
    <div>
      <PageHeader title={c.title} subtitle={c.objective} actions={<><Badge tone="coral">{KIND_LABEL[c.kind]}</Badge><StatusBadge status={c.status} /></>} />
      {tabs.length > 1 && (
        <div className="mb-6 flex w-fit gap-1 rounded-xl bg-white p-1 ring-1 ring-line">
          {tabs.map((t) => <button key={t} onClick={() => setTab(t)} className={cx("rounded-lg px-4 py-1.5 text-[13.5px] font-medium capitalize transition", tab === t ? "bg-brand-600 text-white" : "text-slate-600 hover:bg-canvas")}>{t}</button>)}
        </div>
      )}
      {tab === "overview" && <Overview c={c} role={role} />}
      {tab === "leads" && <Leads c={c} />}
      {tab === "report" && <StudyResults campaignId={c.id} />}
      {(tab === "participants" || tab === "report") && <CampaignOps c={c} view={tab} />}
    </div>
  );
}

function Overview({ c, role }: { c: any; role?: string }) {
  return (
    <div className="grid gap-6 lg:grid-cols-[1.4fr_1fr]">
      <div className="space-y-6">
        <Card className="grid gap-4 p-5 sm:grid-cols-4">
          <div><div className="flex items-center gap-1 text-[12.5px] text-muted"><MapPin className="h-3.5 w-3.5" />Cities</div><div className="mt-1 font-semibold capitalize">{c.cities.join(", ")}</div></div>
          <div><div className="flex items-center gap-1 text-[12.5px] text-muted"><Target className="h-3.5 w-3.5" />Target</div><div className="mt-1 font-semibold tabular">{c.target_participants} people</div></div>
          <div><div className="text-[12.5px] text-muted">Dates</div><div className="mt-1 font-semibold">{new Date(c.starts_on).toLocaleDateString("en-IN", { day: "numeric", month: "short" })} – {new Date(c.ends_on).toLocaleDateString("en-IN", { day: "numeric", month: "short" })}</div></div>
          <div><div className="text-[12.5px] text-muted">Owner</div><div className="mt-1 font-semibold">{c.owner_name}</div></div>
        </Card>
        <Card className="space-y-4 p-6">
          {[{ icon: <ClipboardList />, t: "Participant task", b: c.task_spec }, { icon: <FileCheck2 />, t: "Evidence of completion", b: c.evidence_spec }, { icon: <CheckCircle2 />, t: "Completed participant means", b: c.completion_rule }].map((x) => (
            <div key={x.t} className="flex gap-3"><span className="grid h-9 w-9 shrink-0 place-items-center rounded-xl bg-brand-50 text-brand-600 [&>svg]:h-4.5 [&>svg]:w-4.5">{x.icon}</span><div><div className="text-[13px] font-semibold">{x.t}</div><p className="text-[14px] text-slate-700">{x.b}</p></div></div>
          ))}
        </Card>
        {role === "lead" && <Apply c={c} />}
        {c.deal && <Link href={`/deals/${c.deal.id}`} className="flex items-center justify-between rounded-2xl border border-brand-200 bg-brand-50 p-4 text-[14px] font-semibold text-brand-800 hover:bg-brand-100">Lead agreement in the Deal Room <span className="flex items-center gap-2"><StatusBadge status={c.deal.status} /><ArrowRight className="h-4 w-4" /></span></Link>}
      </div>
      <Card className="h-fit p-6">
        <h2 className="font-display text-[17px] font-semibold">Budget</h2>
        <div className="mt-4"><MoneyBreakdown rows={[{ label: "Lead compensation", value: c.budget.lead_compensation }, { label: "Participant incentives", value: c.budget.participant_incentives, hint: `${inr(c.incentive_per_participant)} × ${c.target_participants}` }, { label: `Platform fee (${c.platform_fee_bps / 100}%)`, value: c.budget.platform_fee }, { label: "GST on fee", value: c.budget.gst }]} total={{ label: "Total", value: c.budget.total }} /></div>
        {c.lead_type_required && <p className="mt-3 text-[13px] text-muted">Requires a <span className="font-semibold capitalize text-ink">{c.lead_type_required}</span> lead.</p>}
      </Card>
    </div>
  );
}

function Apply({ c }: { c: any }) {
  const qc = useQueryClient();
  const toast = useToast();
  const [f, setF] = useState({ plan: "", fee: String(c.lead_fee / 100) });
  const m = useMutation({
    mutationFn: () => api(`/campaigns/${c.id}/applications`, { body: { plan: f.plan, proposed_fee: Math.round(Number(f.fee) * 100) } }),
    onSuccess: () => { toast("ok", "Application sent"); qc.invalidateQueries({ queryKey: ["campaign", c.id] }); },
    onError: (e) => toast("err", (e as ApiError).message),
  });
  if (c.my_application) return <Card className="flex items-center justify-between p-5"><span className="text-[14px] font-medium">Your application</span><StatusBadge status={c.my_application} /></Card>;
  if (c.status !== "published") return null;
  return (
    <Card className="space-y-4 p-6" data-testid="apply">
      <h2 className="font-display text-[17px] font-semibold">Apply to lead this campaign</h2>
      <Textarea label="Your plan" name="plan" rows={4} value={f.plan} onChange={(e) => setF({ ...f, plan: e.target.value })} placeholder="How you will recruit, coordinate and verify participants — and any subcontractors you will use." />
      <Input label="Your proposed fee (₹)" name="proposed_fee" inputMode="numeric" value={f.fee} onChange={(e) => setF({ ...f, fee: e.target.value })} hint="Participant incentives are paid separately and are never part of your fee." />
      <div className="flex justify-end"><Button onClick={() => m.mutate()} loading={m.isPending}>Send application</Button></div>
    </Card>
  );
}

function Leads({ c }: { c: any }) {
  const qc = useQueryClient();
  const toast = useToast();
  const q = useQuery({ queryKey: ["apps", c.id], queryFn: () => api<any>(`/campaigns/${c.id}/applications`) });
  const sel = useMutation({
    mutationFn: (id: string) => api<any>(`/applications/${id}/select`, { body: {} }),
    onSuccess: () => { toast("ok", "Lead selected — agree their fee in the Deal Room"); qc.invalidateQueries({ queryKey: ["campaign", c.id] }); qc.invalidateQueries({ queryKey: ["apps", c.id] }); },
    onError: (e) => toast("err", (e as ApiError).message),
  });
  if (q.isLoading) return <Skeleton className="h-48" />;
  if (!q.data.items.length) return <EmptyState title="No applications yet" body="Leads who cover your cities will apply here." />;
  return (
    <div className="space-y-3" data-testid="applications">
      {q.data.items.map((a: any) => (
        <Card key={a.id} className="p-5">
          <div className="flex flex-wrap items-start gap-5">
            <ScoreRing score={a.score} />
            <div className="min-w-[240px] flex-1">
              <div className="flex items-center gap-2"><span className="font-display text-[17px] font-semibold">{a.name}</span><Badge tone="brand" className="capitalize">{a.lead_type}</Badge><StatusBadge status={a.verification_status} /></div>
              <div className="mt-1 text-[13px] capitalize text-muted">Covers {a.coverage.join(", ")} · capacity {a.capacity}</div>
              <ul className="mt-2 flex flex-wrap gap-x-4 text-[13px] text-slate-700">{a.reasons.map((r: string) => <li key={r} className="flex items-center gap-1"><CheckCircle2 className="h-3.5 w-3.5 text-emerald-600" />{r}</li>)}</ul>
              <p className="mt-3 rounded-xl bg-canvas p-3 text-[13.5px] text-slate-700">{a.plan}</p>
            </div>
            <div className="flex flex-col items-end gap-2">
              <div className="font-display text-[18px] font-bold tabular">{inr(a.proposed_fee)}</div>
              {a.status === "applied" && c.status === "published" ? <Button size="sm" onClick={() => sel.mutate(a.id)} loading={sel.isPending}>Select lead</Button> : <StatusBadge status={a.status} />}
            </div>
          </div>
        </Card>
      ))}
    </div>
  );
}
