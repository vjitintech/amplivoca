"use client";
import Link from "next/link";
import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Bookmark, Send, Trash2 } from "lucide-react";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { Avatar } from "@/components/features/avatar";
import { Badge, Button, Card, cx, EmptyState, inr, Input, PageHeader, Skeleton } from "@/components/ui";
import { compact } from "@/lib/format";

/** T40: saved creator shortlists; invite a whole list to a brief in one go. */
export default function Shortlists() {
  const qc = useQueryClient();
  const toast = useToast();
  const lists = useQuery({ queryKey: ["shortlists"], queryFn: () => api<any>("/shortlists") });
  const [sel, setSel] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [brief, setBrief] = useState("");
  const [msg, setMsg] = useState("");
  const items = (lists.data?.items ?? []) as any[];
  useEffect(() => { if (!sel && items.length) setSel(items[0].id); }, [items, sel]);
  const list = useQuery({ queryKey: ["shortlist", sel], queryFn: () => api<any>(`/shortlists/${sel}`), enabled: !!sel });
  const briefs = useQuery({ queryKey: ["briefs"], queryFn: () => api<any>("/briefs") });
  const open = ((briefs.data?.items ?? []) as any[]).filter((b) => b.status === "open");
  const refresh = () => { qc.invalidateQueries({ queryKey: ["shortlists"] }); qc.invalidateQueries({ queryKey: ["shortlist"] }); };
  const err = (e: unknown) => toast("err", (e as ApiError).message);
  const create = useMutation({ mutationFn: () => api<any>("/shortlists", { body: { name } }), onSuccess: (l) => { setName(""); setSel(l.id); refresh(); }, onError: err });
  const del = useMutation({ mutationFn: (id: string) => api(`/shortlists/${id}`, { method: "DELETE" }), onSuccess: () => { setSel(null); refresh(); toast("ok", "Shortlist deleted"); }, onError: err });
  const remove = useMutation({ mutationFn: (c: string) => api(`/shortlists/${sel}/items/${c}`, { method: "DELETE" }), onSuccess: refresh, onError: err });
  const invite = useMutation({
    mutationFn: () => api<any>(`/shortlists/${sel}/invite`, { body: { brief_id: brief || open[0]?.id, message: msg } }),
    onSuccess: (r) => toast("ok", `Invited ${r.invited.length}${r.skipped.length ? ` · skipped ${r.skipped.length} (${r.skipped.map((s: any) => `${s.name}: ${s.reason}`).join("; ")})` : ""}`),
    onError: err,
  });
  if (lists.isLoading) return <Skeleton className="h-96" />;
  return (
    <div>
      <PageHeader title="Shortlists" subtitle="Save creators while you browse, compare them side by side, and invite a whole list to a brief at once." />
      <div className="grid gap-6 lg:grid-cols-[260px_1fr]">
        <Card className="h-fit p-3">
          <ul className="space-y-1" data-testid="shortlist-names">
            {items.map((l) => <li key={l.id}><button onClick={() => setSel(l.id)} className={cx("flex w-full items-center justify-between rounded-xl px-3 py-2 text-left text-[14px]", sel === l.id ? "bg-brand-50 font-semibold text-brand-700" : "hover:bg-canvas")}>{l.name}<span className="text-[12px] text-muted">{l.count}</span></button></li>)}
          </ul>
          <div className="mt-2 flex gap-1.5 border-t border-line pt-2"><input aria-label="New shortlist name" value={name} onChange={(e) => setName(e.target.value)} placeholder="New shortlist" className="h-9 flex-1 rounded-lg border border-line px-2 text-[13.5px]" /><Button size="sm" onClick={() => create.mutate()} disabled={name.trim().length < 2}>Add</Button></div>
        </Card>
        {!sel ? <EmptyState icon={<Bookmark />} title="No shortlists yet" body="Use 'Save' on any creator to start one." action={<Link href="/creators" className="font-semibold text-brand-700">Find creators</Link>} /> : list.data && (
          <div className="space-y-4">
            <Card className="p-5" data-testid="shortlist-detail">
              <div className="flex items-center justify-between"><h2 className="font-display text-[18px] font-semibold">{list.data.name}</h2><Button size="sm" variant="ghost" onClick={() => del.mutate(sel)}><Trash2 className="h-4 w-4" />Delete list</Button></div>
              <ul className="mt-3 divide-y divide-line">
                {list.data.items.map((c: any) => (
                  <li key={c.creator_profile} className="flex flex-wrap items-center gap-3 py-3">
                    <Avatar name={c.display_name} url={c.avatar_url} className="h-10 w-10 text-[15px]" rounded="rounded-xl" />
                    <div className="min-w-[180px] flex-1"><Link href={`/creators/${c.creator_profile}`} className="font-semibold hover:text-brand-700">{c.display_name}</Link><div className="text-[12.5px] capitalize text-muted">{c.city ?? "—"} · {compact(c.followers)} ({c.band}) · {c.tags.slice(0, 3).join(", ")}</div></div>
                    <div className="text-[13px] tabular">{c.rate_min ? `${inr(c.rate_min)}–${inr(c.rate_max)}` : "Rate on request"}</div>
                    {!c.available && <Badge tone="amber">Not taking work</Badge>}
                    <Button size="sm" variant="ghost" aria-label={`Remove ${c.display_name}`} onClick={() => remove.mutate(c.creator_profile)}><Trash2 className="h-4 w-4" /></Button>
                  </li>
                ))}
                {list.data.items.length === 0 && <li className="py-3 text-[13px] text-muted">Empty — use “Save” on a creator&apos;s profile.</li>}
              </ul>
            </Card>
            {list.data.items.length > 0 && (
              <Card className="space-y-3 p-5" data-testid="invite-all">
                <h3 className="font-display text-[16px] font-semibold">Invite everyone on this list</h3>
                {open.length === 0 ? <p className="text-[13.5px]">You have no open briefs. <Link href="/briefs/new" className="font-semibold text-brand-700">Create a brief</Link> first.</p> : (<>
                  <select aria-label="Brief" value={brief || open[0].id} onChange={(e) => setBrief(e.target.value)} className="h-10 w-full rounded-xl border border-line px-2.5 text-[14px]">{open.map((b: any) => <option key={b.id} value={b.id}>{b.title}</option>)}</select>
                  <Input label="Message (optional)" name="bulk_msg" value={msg} onChange={(e) => setMsg(e.target.value)} placeholder="Short intro — chat opens after they accept." />
                  <div className="flex justify-end"><Button onClick={() => invite.mutate()} loading={invite.isPending}><Send className="h-4 w-4" />Invite {list.data.items.length}</Button></div>
                </>)}
              </Card>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
