"use client";
import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { FileSignature, Trash2 } from "lucide-react";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { Badge, Button, Card, Input, PageHeader, Skeleton, Textarea } from "@/components/ui";

const EMPTY = { name: "", deliverables: "", usage_rights: "", review_days: "5", revisions: "1", exclusivity_days: "0" };

/** T40: reusable contract templates (plus Amplivoca starters) used when locking terms in a Deal Room. */
export default function Templates() {
  const qc = useQueryClient();
  const toast = useToast();
  const q = useQuery({ queryKey: ["templates"], queryFn: () => api<any>("/contract-templates") });
  const [f, setF] = useState(EMPTY);
  const err = (e: unknown) => toast("err", (e as ApiError).message);
  const create = useMutation({ mutationFn: () => api("/contract-templates", { body: { ...f, review_days: Number(f.review_days), revisions: Number(f.revisions), exclusivity_days: Number(f.exclusivity_days) } }), onSuccess: () => { setF(EMPTY); qc.invalidateQueries({ queryKey: ["templates"] }); toast("ok", "Template saved"); }, onError: err });
  const del = useMutation({ mutationFn: (id: string) => api(`/contract-templates/${id}`, { method: "DELETE" }), onSuccess: () => qc.invalidateQueries({ queryKey: ["templates"] }), onError: err });
  if (q.isLoading) return <Skeleton className="h-96" />;
  return (
    <div>
      <PageHeader title="Contract templates" subtitle="Save the terms you use often — deliverables, usage rights, revisions and exclusivity — and apply them in one tap when you accept an offer." />
      <div className="grid gap-6 lg:grid-cols-[1fr_1fr]">
        <div className="space-y-3" data-testid="template-list">
          {q.data.items.map((t: any) => (
            <Card key={t.id} className="p-4">
              <div className="flex items-center justify-between gap-2"><span className="flex items-center gap-2 font-semibold"><FileSignature className="h-4 w-4 text-brand-600" />{t.name}</span>{t.starter ? <Badge tone="brand">Starter</Badge> : <Button size="sm" variant="ghost" aria-label={`Delete ${t.name}`} onClick={() => del.mutate(t.id)}><Trash2 className="h-4 w-4" /></Button>}</div>
              <p className="mt-1.5 whitespace-pre-line text-[13px] text-slate-700">{t.deliverables_text}</p>
              {t.usage_rights && <p className="mt-1 text-[12.5px] text-muted">Usage: {t.usage_rights}</p>}
              <p className="mt-1 text-[12px] text-muted">Review window {t.review_days} days</p>
            </Card>
          ))}
        </div>
        <Card className="h-fit space-y-3 p-5" data-testid="template-form">
          <h2 className="font-display text-[17px] font-semibold">New template</h2>
          <Input label="Template name" name="tpl_name" value={f.name} onChange={(e) => setF({ ...f, name: e.target.value })} placeholder="Diwali reel + stories" />
          <Textarea label="Deliverables and acceptance checklist" name="tpl_deliverables" rows={4} value={f.deliverables} onChange={(e) => setF({ ...f, deliverables: e.target.value })} />
          <Input label="Usage rights" name="tpl_usage" value={f.usage_rights} onChange={(e) => setF({ ...f, usage_rights: e.target.value })} placeholder="Reshare on brand pages for 3 months" />
          <div className="grid grid-cols-3 gap-3">
            <Input label="Review days" name="tpl_review" inputMode="numeric" value={f.review_days} onChange={(e) => setF({ ...f, review_days: e.target.value })} />
            <Input label="Revisions" name="tpl_revisions" inputMode="numeric" value={f.revisions} onChange={(e) => setF({ ...f, revisions: e.target.value })} />
            <Input label="Exclusivity days" name="tpl_excl" inputMode="numeric" value={f.exclusivity_days} onChange={(e) => setF({ ...f, exclusivity_days: e.target.value })} />
          </div>
          <div className="flex justify-end"><Button onClick={() => create.mutate()} loading={create.isPending}>Save template</Button></div>
        </Card>
      </div>
    </div>
  );
}
