"use client";
import { Avatar } from "@/components/features/avatar";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { motion } from "framer-motion";
import { ArrowRight, Check, Inbox, X } from "lucide-react";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { Badge, Button, Card, EmptyState, inr, PageHeader, Skeleton, StatusBadge } from "@/components/ui";

export default function Invitations() {
  const qc = useQueryClient();
  const toast = useToast();
  const router = useRouter();
  const q = useQuery({ queryKey: ["invitations"], queryFn: () => api<any>("/invitations/mine") });
  const respond = useMutation({
    mutationFn: ({ id, accept }: { id: string; accept: boolean }) => api<any>(`/invitations/${id}/respond`, { body: { accept } }),
    onSuccess: (r) => {
      qc.invalidateQueries({ queryKey: ["invitations"] });
      if (r.deal_id) { toast("ok", "Accepted — your Deal Room is open"); router.push(`/deals/${r.deal_id}`); } else toast("ok", "Invitation declined");
    },
    onError: (e) => toast("err", (e as ApiError).message),
  });
  return (
    <div>
      <PageHeader title="Invitations" subtitle="Brands that want to work with you. Chat opens only after you accept." />
      {q.isLoading ? <Skeleton className="h-48" /> : q.data.items.length === 0 ? <EmptyState icon={<Inbox />} title="No invitations yet" body="Complete your profile and request verification to appear higher in matches." /> : (
        <div className="space-y-4" data-testid="invitations">
          {q.data.items.map((i: any, idx: number) => (
            <motion.div key={i.id} initial={{ opacity: 0, y: 10 }} animate={{ opacity: 1, y: 0 }} transition={{ delay: idx * 0.05 }}>
              <Card className="p-6">
                <div className="flex flex-wrap items-start justify-between gap-4">
                  <div className="min-w-0 flex-1">
                    <Link href={`/brands/${i.from_profile}`} className="flex items-center gap-2 text-[12.5px] font-semibold uppercase tracking-wider text-brand-700 hover:underline" data-testid="invite-from"><Avatar name={i.from} url={i.from_logo} className="h-6 w-6 text-[11px]" rounded="rounded-lg" />{i.from}<span className="normal-case tracking-normal text-muted">· view brand</span></Link>
                    <h3 className="mt-1 font-display text-[19px] font-semibold">{i.brief.title}</h3>
                    <p className="mt-1 text-[14px] text-slate-600">{i.brief.objective}</p>
                    <div className="mt-3 flex flex-wrap items-center gap-2">{(i.brief.keywords?.length ? i.brief.keywords.slice(0, 4) : [i.brief.category]).map((k: string) => <Badge key={k} tone="brand">{k}</Badge>)}{i.brief.platforms.map((p: string) => <Badge key={p} className="capitalize">{p}</Badge>)}<span className="text-[13px] font-medium tabular text-slate-700">{inr(i.brief.budget_min)} – {inr(i.brief.budget_max)}</span></div>
                    {i.message && <blockquote className="mt-4 rounded-xl border-l-4 border-brand-300 bg-canvas px-4 py-2.5 text-[14px] italic text-slate-700">&ldquo;{i.message}&rdquo;</blockquote>}
                  </div>
                  <div className="flex flex-col items-end gap-3">
                    <StatusBadge status={i.status} />
                    {i.status === "sent" && (
                      <div className="flex gap-2">
                        <Button size="sm" variant="secondary" onClick={() => respond.mutate({ id: i.id, accept: false })}><X className="h-4 w-4" /> Decline</Button>
                        <Button size="sm" onClick={() => respond.mutate({ id: i.id, accept: true })}><Check className="h-4 w-4" /> Accept</Button>
                      </div>
                    )}
                    {i.deal_id && <Link href={`/deals/${i.deal_id}`} className="flex items-center gap-1 text-[13.5px] font-semibold text-brand-700 hover:underline">Open Deal Room <ArrowRight className="h-4 w-4" /></Link>}
                  </div>
                </div>
              </Card>
            </motion.div>
          ))}
        </div>
      )}
    </div>
  );
}
