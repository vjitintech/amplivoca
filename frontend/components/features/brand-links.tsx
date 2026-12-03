"use client";
import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Plus, Trash2 } from "lucide-react";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { Button, Card, Input, Select } from "@/components/ui";
import { BRAND_LINK_LABEL } from "@/lib/format";
import { ExtLink, OwnershipBadge, VerifyOwnership } from "./ownership";

/** Website and official social pages; each can be ownership-verified with a code. */
export function BrandLinks() {
  const qc = useQueryClient();
  const toast = useToast();
  const q = useQuery({ queryKey: ["brand-links"], queryFn: () => api<any>("/organisations/mine/links") });
  const [f, setF] = useState({ kind: "website", url: "" });
  const add = useMutation({
    mutationFn: () => api("/organisations/mine/links", { body: f }),
    onSuccess: () => { toast("ok", "Link added"); setF({ kind: "website", url: "" }); qc.invalidateQueries({ queryKey: ["brand-links"] }); },
    onError: (e) => toast("err", (e as ApiError).message),
  });
  const del = useMutation({ mutationFn: (id: string) => api(`/organisations/mine/links/${id}`, { method: "DELETE" }), onSuccess: () => qc.invalidateQueries({ queryKey: ["brand-links"] }) });
  const items = q.data?.items ?? [];
  return (
    <Card className="p-6" data-testid="brand-links">
      <h2 className="font-display text-[18px] font-semibold">Official website and pages</h2>
      <p className="mt-1 text-[13.5px] text-muted">Creators check these to see you are genuine. Verify each one by placing a short code on it.</p>
      <ul className="mt-4 space-y-3">
        {items.length === 0 && <li className="rounded-xl bg-canvas p-4 text-[13.5px] text-muted">No links yet — start with your website and LinkedIn page.</li>}
        {items.map((l: any) => (
          <li key={l.id} className="rounded-xl border border-line p-3.5">
            <div className="flex items-start justify-between gap-3">
              <div className="min-w-0"><div className="text-[12.5px] text-muted">{BRAND_LINK_LABEL[l.kind] ?? l.kind}</div><ExtLink href={l.url} className="inline-flex max-w-full items-center gap-1 truncate text-[14px] font-semibold hover:text-brand-700">{l.url.replace(/^https?:\/\//, "")}</ExtLink></div>
              <div className="flex items-center gap-1.5"><OwnershipBadge value={l.ownership} />{l.ownership !== "verified" && <button aria-label="Remove link" onClick={() => del.mutate(l.id)} className="rounded-lg p-1.5 text-muted hover:bg-red-50 hover:text-red-600"><Trash2 className="h-4 w-4" /></button>}</div>
            </div>
            <VerifyOwnership base="/organisations/mine/links" id={l.id} ownership={l.ownership} code={l.code} invalidate={["brand-links"]} />
          </li>
        ))}
      </ul>
      <div className="mt-5 grid gap-3 border-t border-line pt-5 sm:grid-cols-[12rem_1fr_auto] sm:items-end">
        <Select label="Link type" name="link_kind" value={f.kind} onChange={(e) => setF({ ...f, kind: e.target.value })} options={Object.entries(BRAND_LINK_LABEL).map(([value, label]) => ({ value, label }))} />
        <Input label="Link" name="link_url" placeholder="https://" value={f.url} onChange={(e) => setF({ ...f, url: e.target.value })} />
        <Button variant="secondary" onClick={() => add.mutate()} loading={add.isPending} disabled={!f.url}><Plus className="h-4 w-4" /> Add link</Button>
      </div>
    </Card>
  );
}
