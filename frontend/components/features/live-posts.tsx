"use client";
import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Radio } from "lucide-react";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { Badge, Button, Card, Input, Textarea } from "@/components/ui";
import { ExtLink } from "./ownership";
import { ClaimFlags } from "./drafts";

const STATUS: Record<string, [string, "amber" | "green" | "red"]> = { live: ["Live — checks running", "amber"], kept_up: ["Stayed up for the full period", "green"], taken_down: ["Taken down early", "red"] };

/** T35: creator adds the live link; brand checks it is still up until the agreed period ends. */
export function LivePosts({ dealId, isBrand }: { dealId: string; isBrand: boolean }) {
  const qc = useQueryClient();
  const toast = useToast();
  const q = useQuery({ queryKey: ["live-posts", dealId], queryFn: () => api<any>(`/deals/${dealId}/live-posts`) });
  const drafts = useQuery({ queryKey: ["drafts", dealId], queryFn: () => api<any>(`/deals/${dealId}/drafts`) });
  const canPost = !!drafts.data?.items?.some((d: any) => d.status === "approved");
  const [f, setF] = useState({ url: "", caption: "", keep_days: "30" });
  const [note, setNote] = useState("");
  const done = () => qc.invalidateQueries({ queryKey: ["live-posts", dealId] });
  const err = (e: unknown) => toast("err", (e as ApiError).message);
  const add = useMutation({ mutationFn: () => api(`/deals/${dealId}/live-posts`, { body: { url: f.url, caption: f.caption, keep_days: Number(f.keep_days) } }), onSuccess: () => { toast("ok", "Live post added — the brand will check it stays up"); setF({ url: "", caption: "", keep_days: "30" }); done(); }, onError: err });
  const check = useMutation({ mutationFn: ({ id, still_up }: { id: string; still_up: boolean }) => api(`/live-posts/${id}/check`, { body: { still_up, note } }), onSuccess: (_d, v) => { toast("ok", v.still_up ? "Check recorded — post is up" : "Recorded as taken down"); setNote(""); done(); }, onError: err });
  if (q.isLoading) return null;
  const items = q.data.items as any[];
  if (!isBrand && !canPost && items.length === 0) return null;
  return (
    <Card className="p-5" data-testid="live-posts">
      <div className="flex items-center gap-2"><Radio className="h-5 w-5 text-brand-600" /><h3 className="font-display text-[17px] font-semibold">Live posts</h3></div>
      <p className="mt-1 text-[13px] text-muted">{isBrand ? "Open each link and confirm it is still up. A post that stays up for the agreed days is marked as kept up." : "Once your approved content is live, add the link and the caption exactly as posted."}</p>
      {!isBrand && canPost && (
        <div className="mt-3 space-y-3">
          <Input label="Live post link" name="live_url" placeholder="https://instagram.com/p/…" value={f.url} onChange={(e) => setF({ ...f, url: e.target.value })} />
          <Textarea label="Caption as posted" name="live_caption" rows={3} value={f.caption} onChange={(e) => setF({ ...f, caption: e.target.value })} />
          <Input label="Keep it up for (days)" name="keep_days" inputMode="numeric" value={f.keep_days} onChange={(e) => setF({ ...f, keep_days: e.target.value })} />
          <Button size="sm" onClick={() => add.mutate()} loading={add.isPending} disabled={!f.url || f.caption.trim().length < 5}>Add live post</Button>
        </div>
      )}
      <ul className="mt-4 space-y-3">
        {items.map((p) => (
          <li key={p.id} className="rounded-xl border border-line p-3.5" data-testid="live-post">
            <div className="flex flex-wrap items-center justify-between gap-2"><ExtLink href={p.url}>Open live post</ExtLink><Badge tone={STATUS[p.status][1]}>{STATUS[p.status][0]}</Badge></div>
            <div className="mt-1 text-[12.5px] text-muted">Posted {p.posted_on} · keep up until {p.keep_until}{p.status === "live" && ` (${p.days_left} days left)`} · {p.checks} check{p.checks === 1 ? "" : "s"}{p.last_checked_at && `, last ${new Date(p.last_checked_at).toLocaleDateString("en-IN")}`}</div>
            {p.claims?.length > 0 && <div className="mt-2"><ClaimFlags claims={p.claims} /></div>}
            {isBrand && p.status === "live" && (
              <div className="mt-3 space-y-2">
                <input value={note} onChange={(e) => setNote(e.target.value)} aria-label="Check note" placeholder="Note (needed if the post is gone)" className="h-9 w-full rounded-xl border border-line px-3 text-[13.5px]" />
                <div className="flex gap-2"><Button size="sm" onClick={() => check.mutate({ id: p.id, still_up: true })}>{p.period_over ? "Still up — period complete" : "Still up"}</Button><Button size="sm" variant="secondary" onClick={() => check.mutate({ id: p.id, still_up: false })}>Taken down</Button></div>
              </div>
            )}
          </li>
        ))}
        {items.length === 0 && <li className="rounded-xl bg-canvas p-3.5 text-[13px] text-muted">No live posts yet.</li>}
      </ul>
    </Card>
  );
}
