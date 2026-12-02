"use client";
import { use } from "react";
import { useQuery } from "@tanstack/react-query";
import { api } from "@/lib/api";
import { Badge, Card, inr, PageHeader, Skeleton, StatusBadge } from "@/components/ui";
import { BriefMatches } from "@/components/features/brief-matches";
import { InviteButton } from "@/components/features/invite-button";

export default function BriefDetail({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params);
  const q = useQuery({ queryKey: ["brief", id], queryFn: () => api<any>(`/briefs/${id}`) });
  if (q.isLoading) return <Skeleton className="h-96" />;
  const b = q.data;
  return (
    <div>
      <PageHeader title={b.title} subtitle={b.objective} actions={<StatusBadge status={b.status} />} />
      <Card className="mb-8 grid gap-4 p-5 sm:grid-cols-4" data-testid="brief-summary">
        <div><div className="text-[12.5px] text-muted">Category</div><div className="mt-1 font-semibold capitalize">{b.category}</div></div>
        <div><div className="text-[12.5px] text-muted">Platforms</div><div className="mt-1 flex flex-wrap gap-1">{b.platforms.map((p: string) => <Badge key={p} className="capitalize">{p}</Badge>)}</div></div>
        <div><div className="text-[12.5px] text-muted">Cities</div><div className="mt-1 font-semibold capitalize">{b.cities.length ? b.cities.join(", ") : "Any"}</div></div>
        <div><div className="text-[12.5px] text-muted">Budget</div><div className="mt-1 font-semibold tabular">{inr(b.budget_min)} – {inr(b.budget_max)}</div><div className="mt-1 text-[12px] text-muted" data-testid="invite-count">{b.invitations.sent} invited · {b.invitations.accepted} accepted</div></div>
      </Card>
      <BriefMatches briefId={id} action={(m) => <InviteButton briefId={id} match={m} />} />
    </div>
  );
}
