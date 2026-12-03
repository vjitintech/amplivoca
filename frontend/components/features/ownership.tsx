"use client";
import { useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { BadgeCheck, Clock, Copy, ExternalLink, ShieldQuestion, XCircle } from "lucide-react";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { Badge, Button } from "@/components/ui";

export function OwnershipBadge({ value }: { value?: string }) {
  if (value === "verified") return <Badge tone="green"><BadgeCheck className="mr-1 inline h-3.5 w-3.5" />Handle verified</Badge>;
  if (value === "pending_review") return <Badge tone="amber"><Clock className="mr-1 inline h-3.5 w-3.5" />Check in review</Badge>;
  if (value === "failed") return <Badge tone="red"><XCircle className="mr-1 inline h-3.5 w-3.5" />Code not found</Badge>;
  return <Badge><ShieldQuestion className="mr-1 inline h-3.5 w-3.5" />Not verified</Badge>;
}

export function ExtLink({ href, children, className }: { href: string; children: React.ReactNode; className?: string }) {
  return <a href={href} target="_blank" rel="noopener noreferrer nofollow" className={className ?? "inline-flex items-center gap-1 font-semibold text-brand-700 hover:underline"}>{children}<ExternalLink className="h-3.5 w-3.5" /></a>;
}

/** Issue a code → owner places it in bio/pinned post/website → "I've added it" → admin confirms. */
export function VerifyOwnership({ base, id, ownership, code, invalidate }: { base: string; id: string; ownership?: string; code?: string | null; invalidate: string[] }) {
  const qc = useQueryClient();
  const toast = useToast();
  const [info, setInfo] = useState<{ code: string; instructions: string } | null>(null);
  const refresh = () => invalidate.forEach((k) => qc.invalidateQueries({ queryKey: [k] }));
  const issue = useMutation({ mutationFn: () => api<any>(`${base}/${id}/verify-code`, { body: {} }), onSuccess: (d) => { setInfo(d); refresh(); }, onError: (e) => toast("err", (e as ApiError).message) });
  const ready = useMutation({ mutationFn: () => api<any>(`${base}/${id}/verify-ready`, { body: {} }), onSuccess: () => { toast("ok", "Thanks — our team will check the link shortly"); setInfo(null); refresh(); }, onError: (e) => toast("err", (e as ApiError).message) });
  if (ownership === "verified" || ownership === "pending_review") return null;
  const shown = info?.code ?? (ownership === "code_issued" ? code : null);
  return (
    <div className="mt-2.5" data-testid={`verify-${id}`}>
      {!shown ? (
        <Button size="sm" variant="secondary" onClick={() => issue.mutate()} loading={issue.isPending}>{ownership === "failed" ? "Try again with a new code" : "Verify ownership"}</Button>
      ) : (
        <div className="rounded-xl bg-brand-50 p-3 ring-1 ring-brand-100">
          <div className="flex items-center gap-2">
            <code className="rounded-lg bg-white px-2 py-1 font-mono text-[14px] font-bold tracking-wider text-brand-800 ring-1 ring-brand-100" data-testid="verify-code">{shown}</code>
            <button type="button" aria-label="Copy code" onClick={() => { navigator.clipboard?.writeText(shown); toast("ok", "Code copied"); }} className="rounded-lg p-1.5 text-brand-700 hover:bg-white"><Copy className="h-4 w-4" /></button>
          </div>
          <p className="mt-2 text-[12.5px] leading-5 text-slate-700">{info?.instructions ?? "Add this code to your bio or pin a post with it, then tap \"I've added it\"."}</p>
          <Button size="sm" className="mt-2" onClick={() => ready.mutate()} loading={ready.isPending}>I&apos;ve added it</Button>
        </div>
      )}
    </div>
  );
}
