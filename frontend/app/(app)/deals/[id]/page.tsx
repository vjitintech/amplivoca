"use client";
import { LivePosts } from "@/components/features/live-posts";
import { TrustBadge } from "@/components/features/trust-badge";
import { useRouter } from "next/navigation";
import { use, useEffect, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { motion } from "framer-motion";
import { CheckCircle2, FileSignature, Repeat2, Send, XCircle } from "lucide-react";
import { useSession, useToast } from "@/components/providers";
import { activeProfile, api, ApiError } from "@/lib/api";
import { useDealSocket } from "@/lib/realtime";
import { Badge, Button, Card, inr, Input, Skeleton, StatusBadge, Textarea, cx } from "@/components/ui";
import { Milestones } from "@/components/features/milestones";
import { RateDeal } from "@/components/features/rating";
import { ResultsCard } from "@/components/features/results-card";
import { Drafts } from "@/components/features/drafts";

const STEPS = ["negotiating", "terms_agreed", "funded", "in_progress", "completed"];
const LABEL: Record<string, string> = { negotiating: "Negotiating", terms_agreed: "Terms agreed", funded: "Funded", in_progress: "In progress", completed: "Completed" };

export default function DealRoom({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params);
  const live = useDealSocket(id);
  const deal = useQuery({ queryKey: ["deal", id], queryFn: () => api<any>(`/deals/${id}`) });
  if (deal.isLoading) return <Skeleton className="h-[600px]" />;
  if (deal.isError) return <div className="text-muted">Deal not found.</div>;
  const d = deal.data;
  const step = d.status === "disputed" ? 3 : STEPS.indexOf(d.status);
  const other = d.you === "owner" ? d.provider : d.owner;
  return (
    <div>
      <div className="mb-6 flex flex-wrap items-start justify-between gap-4">
        <div>
          <div className="flex items-center gap-2"><Badge tone={d.division === "a" ? "brand" : "coral"}>{d.division === "a" ? "Amplify · Creator deal" : "Pulse · Campaign"}</Badge><StatusBadge status={d.status} />
            <span className={cx("flex items-center gap-1.5 text-[12px] font-medium", live ? "text-emerald-700" : "text-muted")} data-testid="live"><span className={cx("h-2 w-2 rounded-full", live ? "bg-emerald-500 animate-pulse" : "bg-slate-300")} />{live ? "Live" : "Connecting…"}</span>
          </div>
          <h1 className="mt-2 font-display text-[28px] font-bold leading-tight">{d.title}</h1>
          <p className="mt-0.5 text-[14px] text-muted">with <span className="font-semibold text-ink">{other.name}</span> <TrustBadge profileId={other.profile_id} />{d.division === "a" && d.fee_bps < 1000 && <Badge tone="green" className="ml-2">Repeat hire · {d.fee_bps / 100}% fee</Badge>}</p>
        </div>
        {d.you === "owner" && d.division === "a" && d.status === "completed" && <Rehire dealId={d.id} />}
      </div>
      <Card className="mb-6 p-4">
        <ol className="flex items-center gap-2" data-testid="stepper">
          {STEPS.map((s, i) => (
            <li key={s} className="flex flex-1 items-center gap-2">
              <span className={cx("grid h-7 w-7 shrink-0 place-items-center rounded-full text-[12px] font-bold transition-colors duration-500", i < step || d.status === "completed" ? "bg-emerald-500 text-white" : i === step ? "bg-brand-600 text-white ring-4 ring-brand-100" : "bg-slate-100 text-slate-400")}>{i < step || d.status === "completed" ? "✓" : i + 1}</span>
              <span className={cx("hidden text-[12.5px] font-medium md:block", i <= step ? "text-ink" : "text-muted")}>{LABEL[s]}</span>
              {i < STEPS.length - 1 && <span className={cx("h-0.5 flex-1 rounded transition-colors duration-500", i < step ? "bg-emerald-400" : "bg-slate-200")} />}
            </li>
          ))}
        </ol>
        {d.status === "disputed" && <div className="mt-3 rounded-xl bg-red-50 px-3 py-2 text-[13px] font-medium text-red-700">A milestone is under dispute. Funds for that milestone are held until a decision.</div>}
      </Card>
      <div className="grid gap-6 xl:grid-cols-[1.25fr_1fr]">
        <Chat dealId={id} me={d.you === "owner" ? d.owner.profile_id : d.provider.profile_id} names={{ [d.owner.profile_id]: d.owner.name, [d.provider.profile_id]: d.provider.name }} />
        <div className="space-y-6">
          {d.terms ? (
            <>
              <RateDeal d={d} />
              <Milestones d={d} />
              {d.division === "a" && <Drafts dealId={id} isBrand={d.you === "owner"} />}
              {d.division === "a" && <LivePosts dealId={id} isBrand={d.you === "owner"} />}
              {d.division === "a" && <ResultsCard dealId={id} isBrand={d.you === "owner"} />}
              <Terms t={d.terms} />
              <Offers d={d} />
            </>
          ) : (
            <Offers d={d} />
          )}
        </div>
      </div>
    </div>
  );
}

function Chat({ dealId, me, names }: { dealId: string; me: string; names: Record<string, string> }) {
  const qc = useQueryClient();
  const toast = useToast();
  const q = useQuery({ queryKey: ["messages", dealId], queryFn: () => api<any>(`/deals/${dealId}/messages`) });
  const [text, setText] = useState("");
  const end = useRef<HTMLDivElement>(null);
  useEffect(() => { end.current?.scrollIntoView({ behavior: "smooth", block: "nearest" }); }, [q.data?.items.length]);
  const send = useMutation({
    mutationFn: (body: string) => api<any>(`/deals/${dealId}/messages`, { body: { body } }),
    onMutate: async (body) => {
      const tmp = { id: `tmp-${Date.now()}`, sender: me, body, created_at: new Date().toISOString(), pending: true };
      qc.setQueryData(["messages", dealId], (old: any) => ({ items: [...(old?.items ?? []), tmp] }));
      setText("");
      return { tmp };
    },
    onSuccess: (m, _b, ctx) => {
      qc.setQueryData(["messages", dealId], (old: any) => ({ items: old.items.filter((x: any) => x.id !== ctx?.tmp.id && x.id !== m.id).concat(m).sort((a: any, b: any) => a.created_at.localeCompare(b.created_at)) }));
      if (m.contact_hidden) toast("err", "Contact details are hidden until the first payment is held — this keeps both of you protected.");
    },
    onError: (e, _b, ctx) => { qc.setQueryData(["messages", dealId], (old: any) => ({ items: old.items.filter((x: any) => x.id !== ctx?.tmp.id) })); toast("err", (e as ApiError).message); },
  });
  return (
    <Card className="flex h-[640px] flex-col overflow-hidden">
      <div className="border-b border-line px-5 py-3.5"><div className="font-display text-[16px] font-semibold">Conversation</div><div className="text-[12px] text-muted" data-testid="contact-note">Phone numbers, emails and chat links appear once the first payment is held.</div></div>
      <div className="flex-1 space-y-3 overflow-y-auto bg-gradient-to-b from-white to-canvas px-5 py-4" data-testid="messages">
        {q.data?.items.length === 0 && <div className="mt-20 text-center text-[13.5px] text-muted">Say hello — agree scope here, then lock it in with a structured offer.</div>}
        {q.data?.items.map((m: any) => {
          const mine = m.sender === me;
          return (
            <motion.div key={m.id} initial={{ opacity: 0, y: 6 }} animate={{ opacity: m.pending ? 0.6 : 1, y: 0 }} transition={{ duration: 0.2 }} className={cx("flex", mine ? "justify-end" : "justify-start")}>
              <div className={cx("max-w-[78%] rounded-2xl px-4 py-2.5 text-[14.5px] leading-6 shadow-sm", mine ? "rounded-br-md bg-brand-600 text-white" : "rounded-bl-md border border-line bg-white")}>
                {!mine && <div className="mb-0.5 text-[11.5px] font-semibold text-brand-700">{names[m.sender]}</div>}
                {m.body}
                <div className={cx("mt-1 text-right text-[10.5px]", mine ? "text-brand-100" : "text-muted")}>{new Date(m.created_at).toLocaleTimeString("en-IN", { hour: "2-digit", minute: "2-digit" })}</div>
              </div>
            </motion.div>
          );
        })}
        <div ref={end} />
      </div>
      <form className="flex gap-2 border-t border-line p-3" onSubmit={(e) => { e.preventDefault(); if (text.trim()) send.mutate(text.trim()); }}>
        <input aria-label="Message" value={text} onChange={(e) => setText(e.target.value)} placeholder="Write a message…" className="h-11 flex-1 rounded-xl border border-line px-3.5 text-[14.5px] outline-none focus:border-brand-400 focus:ring-4 focus:ring-brand-100" />
        <Button type="submit" disabled={!text.trim()} aria-label="Send"><Send className="h-4 w-4" /></Button>
      </form>
    </Card>
  );
}

function Offers({ d }: { d: any }) {
  const qc = useQueryClient();
  const toast = useToast();
  const { session } = useSession();
  const me = activeProfile(session)?.id;
  const [mode, setMode] = useState<null | { kind: "new" } | { kind: "counter"; id: string } | { kind: "accept"; id: string }>(null);
  const [f, setF] = useState({ amount: "", scope: "", due_on: "", deliverables: "", usage_rights: "", review_days: "5" });
  const done = (msg: string) => ({ onSuccess: (v: any) => { qc.setQueryData(["deal", d.id], v); setMode(null); toast("ok", msg); }, onError: (e: unknown) => toast("err", (e as ApiError).message) });
  const offer = useMutation({ mutationFn: () => api(mode?.kind === "counter" ? `/offers/${(mode as any).id}/counter` : `/deals/${d.id}/offers`, { body: { amount: Math.round(Number(f.amount) * 100), scope: f.scope, due_on: f.due_on } }), ...done(mode?.kind === "counter" ? "Counteroffer sent" : "Offer sent") });
  const isOwner = d.you === "owner";
  const tpls = useQuery({ queryKey: ["templates"], queryFn: () => api<any>("/contract-templates"), enabled: isOwner && mode?.kind === "accept" });
  const accept = useMutation({ mutationFn: (oid: string) => api(`/offers/${oid}/accept`, { body: { deliverables: f.deliverables, usage_rights: f.usage_rights, review_days: Number(f.review_days) } }), ...done("Offer accepted — terms locked") });
  const reject = useMutation({ mutationFn: (oid: string) => api(`/offers/${oid}/reject`, { body: {} }), ...done("Offer rejected") });
  const open = d.offers.find((o: any) => o.status === "open");
  const canOffer = ["negotiating", "terms_agreed", "funded", "in_progress"].includes(d.status);
  return (
    <Card className="p-5" data-testid="offers">
      <div className="flex items-center justify-between"><h2 className="font-display text-[17px] font-semibold">Offers</h2>{canOffer && !open && !mode && <Button size="sm" variant="secondary" onClick={() => setMode({ kind: "new" })}>{d.terms ? "Propose change" : "Make an offer"}</Button>}</div>
      <ol className="mt-4 space-y-2.5">
        {d.offers.length === 0 && <li className="rounded-xl bg-canvas p-3.5 text-[13.5px] text-muted">No offers yet. Structured offers make price and scope changes visible and attributable.</li>}
        {d.offers.map((o: any) => {
          const fromMe = o.from_profile === me;
          return (
            <li key={o.id} className={cx("rounded-xl border p-3.5 transition", o.status === "open" ? "border-brand-300 bg-brand-50/40" : "border-line")}>
              <div className="flex items-center justify-between"><span className="font-display text-[18px] font-bold tabular">{inr(o.amount)}</span><StatusBadge status={o.status} /></div>
              <div className="mt-1 text-[13.5px] text-slate-700">{o.scope}</div>
              <div className="mt-1 text-[12px] text-muted">{fromMe ? "From you" : `From ${o.from_profile === d.owner.profile_id ? d.owner.name : d.provider.name}`} · due {new Date(o.due_on).toLocaleDateString("en-IN", { dateStyle: "medium" })}{o.parent_id && " · counteroffer"}</div>
              {o.status === "open" && !fromMe && !mode && (
                <div className="mt-3 flex flex-wrap gap-2">
                  <Button size="sm" onClick={() => { setF({ ...f, deliverables: o.scope }); setMode({ kind: "accept", id: o.id }); }}><CheckCircle2 className="h-4 w-4" /> Accept</Button>
                  <Button size="sm" variant="secondary" onClick={() => { setF({ ...f, amount: String(o.amount / 100), scope: o.scope, due_on: o.due_on }); setMode({ kind: "counter", id: o.id }); }}><Repeat2 className="h-4 w-4" /> Counter</Button>
                  <Button size="sm" variant="ghost" onClick={() => reject.mutate(o.id)}><XCircle className="h-4 w-4" /> Reject</Button>
                </div>
              )}
            </li>
          );
        })}
      </ol>
      {mode && (mode.kind === "new" || mode.kind === "counter") && (
        <div className="mt-4 space-y-3 rounded-xl border border-line p-4 animate-rise">
          <div className="grid grid-cols-2 gap-3"><Input label="Amount (₹)" name="amount" inputMode="numeric" value={f.amount} onChange={(e) => setF({ ...f, amount: e.target.value })} /><Input label="Due date" name="due_on" type="date" value={f.due_on} onChange={(e) => setF({ ...f, due_on: e.target.value })} /></div>
          <Textarea label="Scope" name="scope" rows={2} value={f.scope} onChange={(e) => setF({ ...f, scope: e.target.value })} placeholder="e.g. 2 Instagram reels (30–45s) + 3 stories, Telugu voiceover" />
          <div className="flex justify-end gap-2"><Button size="sm" variant="ghost" onClick={() => setMode(null)}>Cancel</Button><Button size="sm" onClick={() => offer.mutate()} loading={offer.isPending}>{mode.kind === "counter" ? "Send counteroffer" : "Send offer"}</Button></div>
        </div>
      )}
      {mode?.kind === "accept" && (
        <div className="mt-4 space-y-3 rounded-xl border border-emerald-200 bg-emerald-50/40 p-4 animate-rise">
          <div className="flex items-center gap-2 text-[13.5px] font-semibold text-emerald-800"><FileSignature className="h-4 w-4" /> Lock in the agreed terms</div>
          {isOwner && tpls.data && (
            <select aria-label="Use a contract template" data-testid="use-template" defaultValue="" onChange={(e) => { const t = tpls.data.items.find((x: any) => x.id === e.target.value); if (t) setF({ ...f, deliverables: t.deliverables_text, usage_rights: t.usage_rights, review_days: String(t.review_days) }); }} className="h-10 w-full rounded-xl border border-line bg-white px-2.5 text-[14px]">
              <option value="">Use a contract template…</option>
              {tpls.data.items.map((t: any) => <option key={t.id} value={t.id}>{t.starter ? `${t.name} (starter)` : t.name}</option>)}
            </select>
          )}
          <Textarea label="Agreed deliverables and acceptance checklist" name="deliverables" rows={3} value={f.deliverables} onChange={(e) => setF({ ...f, deliverables: e.target.value })} />
          <div className="grid grid-cols-2 gap-3"><Input label="Usage rights" name="usage_rights" placeholder="Organic use for 6 months" value={f.usage_rights} onChange={(e) => setF({ ...f, usage_rights: e.target.value })} /><Input label="Review window (days)" name="review_days" inputMode="numeric" value={f.review_days} onChange={(e) => setF({ ...f, review_days: e.target.value })} /></div>
          <div className="flex justify-end gap-2"><Button size="sm" variant="ghost" onClick={() => setMode(null)}>Cancel</Button><Button size="sm" onClick={() => accept.mutate((mode as any).id)} loading={accept.isPending}>Accept and lock terms</Button></div>
        </div>
      )}
    </Card>
  );
}

function Terms({ t }: { t: any }) {
  return (
    <Card className="overflow-hidden" data-testid="terms">
      <div className="flex items-center justify-between bg-gradient-to-r from-emerald-50 to-white px-5 py-3.5"><h2 className="flex items-center gap-2 font-display text-[17px] font-semibold"><FileSignature className="h-4.5 w-4.5 text-emerald-600" /> Agreed summary</h2><Badge tone="green">Version {t.version}</Badge></div>
      <dl className="space-y-3 px-5 py-4 text-[13.5px]">
        <div><dt className="text-[12px] font-medium uppercase tracking-wider text-muted">Deliverables</dt><dd className="mt-0.5 text-slate-800">{t.deliverables}</dd></div>
        {t.usage_rights && <div><dt className="text-[12px] font-medium uppercase tracking-wider text-muted">Usage rights</dt><dd className="mt-0.5">{t.usage_rights}</dd></div>}
        <div className="grid grid-cols-2 gap-3"><div><dt className="text-[12px] font-medium uppercase tracking-wider text-muted">Review window</dt><dd className="mt-0.5">{t.review_days} days after submission</dd></div><div><dt className="text-[12px] font-medium uppercase tracking-wider text-muted">Cancellation</dt><dd className="mt-0.5">{t.cancellation}</dd></div></div>
        <div className="text-[12px] text-muted">Accepted {new Date(t.accepted_at).toLocaleString("en-IN", { dateStyle: "medium", timeStyle: "short" })}. Changes need both parties to agree.</div>
      </dl>
    </Card>
  );
}

function Rehire({ dealId }: { dealId: string }) {
  const router = useRouter();
  const toast = useToast();
  const m = useMutation({
    mutationFn: () => api<any>(`/deals/${dealId}/rehire`, { body: {} }),
    onSuccess: (r) => { toast("ok", r.existing ? "You already have an open repeat deal — opening it" : "New deal started at the repeat-work fee"); router.push(`/deals/${r.deal_id}`); },
    onError: (e) => toast("err", (e as ApiError).message),
  });
  return (
    <div className="text-right">
      <Button onClick={() => m.mutate()} loading={m.isPending} data-testid="rehire"><Repeat2 className="h-4 w-4" /> Hire again</Button>
      <div className="mt-1 text-[12px] text-muted">8% fee instead of 10% for repeat work</div>
    </div>
  );
}
