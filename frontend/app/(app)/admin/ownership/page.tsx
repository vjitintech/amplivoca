"use client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { Badge, Button, Card, EmptyState, PageHeader, Skeleton } from "@/components/ui";
import { ExtLink } from "@/components/features/ownership";
import { BRAND_LINK_LABEL, PLATFORM_LABEL } from "@/lib/format";

export default function OwnershipQueue() {
  const q = useQuery({ queryKey: ["ownership-queue"], queryFn: () => api<any>("/admin/ownership") });
  return (
    <div>
      <PageHeader title="Link checks" subtitle="Open each link, look for the code in the bio, a pinned post or the website, then record what you found." />
      {q.isLoading ? <Skeleton className="h-40" /> : q.data.items.length === 0 ? (
        <EmptyState title="Nothing to check" body="New requests appear here when owners tap “I've added it”." />
      ) : (
        <div className="space-y-3" data-testid="ownership-queue">{q.data.items.map((x: any) => <Row key={x.id} x={x} />)}</div>
      )}
    </div>
  );
}

function Row({ x }: { x: any }) {
  const qc = useQueryClient();
  const toast = useToast();
  const [note, setNote] = useState("");
  const m = useMutation({
    mutationFn: (found: boolean) => api(`/admin/ownership/${x.id}/decide`, { body: { target: x.target, found, note } }),
    onSuccess: (_d, found) => { toast("ok", found ? "Marked verified" : "Marked not found"); qc.invalidateQueries({ queryKey: ["ownership-queue"] }); },
    onError: (e) => toast("err", (e as ApiError).message),
  });
  const label = x.target === "social" ? PLATFORM_LABEL[x.kind] ?? x.kind : BRAND_LINK_LABEL[x.kind] ?? x.kind;
  return (
    <Card className="p-5" data-testid="ownership-row">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <div className="flex items-center gap-2"><span className="font-display text-[16px] font-semibold">{x.owner}</span><Badge tone={x.target === "social" ? "brand" : "coral"}>{x.target === "social" ? "Creator account" : "Brand link"}</Badge></div>
          <div className="mt-1 text-[13.5px] text-slate-700">{label} · {x.target === "social" ? x.label : ""} <ExtLink href={x.url}>Open link</ExtLink></div>
          <div className="mt-2 text-[13px] text-muted">Look for <code className="rounded bg-brand-50 px-1.5 py-0.5 font-mono font-bold text-brand-800" data-testid="queue-code">{x.code}</code></div>
        </div>
        <div className="flex w-full flex-col gap-2 sm:w-72">
          <input value={note} onChange={(e) => setNote(e.target.value)} placeholder="Note (required if not found)" aria-label="Note" className="h-9 rounded-xl border border-line px-3 text-[13.5px]" />
          <div className="flex gap-2"><Button size="sm" className="flex-1" onClick={() => m.mutate(true)} loading={m.isPending}>Code found</Button><Button size="sm" variant="secondary" className="flex-1" onClick={() => m.mutate(false)}>Not found</Button></div>
        </div>
      </div>
    </Card>
  );
}
