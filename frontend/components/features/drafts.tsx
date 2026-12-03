"use client";
import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AlertTriangle, CheckCircle2, FileText } from "lucide-react";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { Badge, Button, Card, cx, Input, Textarea } from "@/components/ui";
import { ExtLink } from "./ownership";

export function ClaimFlags({ claims }: { claims: { category: string; phrase: string; severity: "high" | "medium"; advice: string }[] }) {
  if (!claims?.length) return null;
  return (
    <ul className="space-y-1.5" data-testid="claim-flags">
      {claims.map((c, i) => (
        <li key={i} className={cx("rounded-lg p-2 text-[12.5px]", c.severity === "high" ? "bg-red-50 text-red-900" : "bg-amber-50 text-amber-900")}>
          <span className="font-semibold">{c.severity === "high" ? "Needs proof" : "Check"} · {c.category}:</span> “{c.phrase}”. <span className="opacity-90">{c.advice}</span>
        </li>
      ))}
    </ul>
  );
}

const TONE: Record<string, "amber" | "green" | "red"> = { in_review: "amber", approved: "green", changes_requested: "red" };
const LABEL: Record<string, string> = { in_review: "Waiting for brand", approved: "Approved to post", changes_requested: "Changes requested" };

/** T27: creator shares a draft; brand approves or asks for changes before posting. */
export function Drafts({ dealId, isBrand }: { dealId: string; isBrand: boolean }) {
  const qc = useQueryClient();
  const toast = useToast();
  const q = useQuery({ queryKey: ["drafts", dealId], queryFn: () => api<any>(`/deals/${dealId}/drafts`) });
  const [f, setF] = useState({ caption: "", preview_url: "" });
  const [live, setLive] = useState<{ disclosure: string; message: string; claims: any[] } | null>(null);
  const [ack, setAck] = useState(false);
  const [note, setNote] = useState("");
  useEffect(() => {
    if (f.caption.trim().length < 5) return setLive(null);
    const t = setTimeout(() => api<any>("/disclosure/check", { body: { caption: f.caption } }).then(setLive).catch(() => {}), 350);
    return () => clearTimeout(t);
  }, [f.caption]);
  const done = () => qc.invalidateQueries({ queryKey: ["drafts", dealId] });
  const submit = useMutation({ mutationFn: () => api(`/deals/${dealId}/drafts`, { body: f }), onSuccess: () => { toast("ok", "Draft shared with the brand"); setF({ caption: "", preview_url: "" }); done(); }, onError: (e) => toast("err", (e as ApiError).message) });
  const review = useMutation({ mutationFn: ({ id, approve }: { id: string; approve: boolean }) => api(`/drafts/${id}/review`, { body: { approve, note, claims_ack: ack } }), onSuccess: (_d, v) => { toast("ok", v.approve ? "Draft approved — the creator can post it" : "Changes requested"); setNote(""); setAck(false); done(); }, onError: (e) => toast("err", (e as ApiError).message) });
  if (q.isLoading) return null;
  const items = q.data.items as any[];
  const waiting = items.find((d) => d.status === "in_review");
  return (
    <Card className="p-5" data-testid="drafts">
      <div className="flex items-center gap-2"><FileText className="h-5 w-5 text-brand-600" /><h3 className="font-display text-[17px] font-semibold">Content approval</h3></div>
      <p className="mt-1 text-[13px] text-muted">{isBrand ? "Review drafts before they go live. Approval needs a visible ad label." : "Share your draft before posting. The brand approves it or asks for changes."}</p>
      {!isBrand && !waiting && (
        <div className="mt-3 space-y-3">
          <Textarea label="Caption" name="draft_caption" rows={4} placeholder="#ad Exam-week snack hack: Millet Bites…" value={f.caption} onChange={(e) => setF({ ...f, caption: e.target.value })} />
          {live && <div data-testid="disclosure-live" className={cx("flex gap-2 rounded-xl p-2.5 text-[12.5px]", live.disclosure === "ok" ? "bg-emerald-50 text-emerald-900" : "bg-amber-50 text-amber-900")}>{live.disclosure === "ok" ? <CheckCircle2 className="h-4 w-4 shrink-0" /> : <AlertTriangle className="h-4 w-4 shrink-0" />}{live.message}</div>}
          {live && <ClaimFlags claims={live.claims} />}
          <Input label="Draft preview URL (optional)" name="preview_url" placeholder="https://drive.google.com/…" value={f.preview_url} onChange={(e) => setF({ ...f, preview_url: e.target.value })} />
          <Button size="sm" onClick={() => submit.mutate()} loading={submit.isPending} disabled={f.caption.trim().length < 5}>Share draft</Button>
        </div>
      )}
      <ul className="mt-4 space-y-3">
        {items.map((d) => (
          <li key={d.id} className="rounded-xl border border-line p-3.5" data-testid={`draft-v${d.version}`}>
            <div className="flex items-center justify-between gap-2"><span className="text-[12.5px] font-semibold text-muted">Draft {d.version}</span><Badge tone={TONE[d.status]}>{LABEL[d.status]}</Badge></div>
            <p className="mt-1.5 whitespace-pre-line text-[14px] text-slate-800">{d.caption}</p>
            {d.preview_url && <div className="mt-1.5 text-[13px]"><ExtLink href={d.preview_url}>Open preview</ExtLink></div>}
            <div className={cx("mt-2 text-[12px]", d.disclosure === "ok" ? "text-emerald-700" : "text-amber-700")}>{d.disclosure_message}</div>
            {d.claims?.length > 0 && <div className="mt-2"><ClaimFlags claims={d.claims} /></div>}
            {d.claims_ack && <div className="mt-1 text-[12px] text-slate-600">Brand confirmed it holds proof for the flagged claims.</div>}
            {d.reviewer_note && <div className="mt-2 rounded-lg bg-canvas p-2 text-[12.5px]"><span className="font-semibold">Brand: </span>{d.reviewer_note}</div>}
            {isBrand && d.status === "in_review" && (
              <div className="mt-3 space-y-2">
                <input value={note} onChange={(e) => setNote(e.target.value)} aria-label="Note to creator" placeholder="Note to the creator (needed when asking for changes)" className="h-9 w-full rounded-xl border border-line px-3 text-[13.5px]" />
                {d.needs_proof && <label className="flex items-start gap-2 text-[12.5px]"><input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} aria-label="I hold proof for these claims" className="mt-0.5" />I hold documented proof for the high-risk claims flagged above and accept responsibility for them.</label>}
                <div className="flex gap-2"><Button size="sm" onClick={() => review.mutate({ id: d.id, approve: true })} disabled={d.disclosure !== "ok" || (d.needs_proof && !ack)}>Approve to post</Button><Button size="sm" variant="secondary" onClick={() => review.mutate({ id: d.id, approve: false })}>Ask for changes</Button></div>
              </div>
            )}
          </li>
        ))}
        {items.length === 0 && <li className="rounded-xl bg-canvas p-3.5 text-[13px] text-muted">No drafts yet.</li>}
      </ul>
    </Card>
  );
}
