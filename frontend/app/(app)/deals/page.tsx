"use client";
import Link from "next/link";
import { useQuery } from "@tanstack/react-query";
import { Handshake, MessageSquare } from "lucide-react";
import { api } from "@/lib/api";
import { Badge, Card, EmptyState, inr, PageHeader, Skeleton, StatusBadge } from "@/components/ui";

export default function Deals() {
  const q = useQuery({ queryKey: ["deals"], queryFn: () => api<any>("/deals/mine") });
  return (
    <div>
      <PageHeader title="Deal Room" subtitle="Every agreement, milestone, payment and dispute in one place." />
      {q.isLoading ? <Skeleton className="h-48" /> : q.data.items.length === 0 ? <EmptyState icon={<Handshake />} title="No deals yet" body="Deals open when a creator accepts an invitation or a lead is selected." /> : (
        <div className="space-y-3" data-testid="deal-list">
          {q.data.items.map((d: any) => (
            <Link key={d.id} href={`/deals/${d.id}`} className="block">
              <Card className="flex flex-wrap items-center gap-4 p-5 transition hover:-translate-y-0.5 hover:shadow-[var(--shadow-lift)]">
                <span className="grid h-11 w-11 place-items-center rounded-2xl bg-brand-50 text-brand-600"><Handshake className="h-5 w-5" /></span>
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2"><span className="font-display text-[16px] font-semibold">{d.title}</span><Badge tone={d.division === "a" ? "brand" : "coral"}>{d.division === "a" ? "Amplify · Creator deal" : "Pulse · Campaign"}</Badge></div>
                  <div className="mt-0.5 text-[13px] text-muted">with {d.counterparty}</div>
                  {d.last_message && <div className="mt-1 flex items-center gap-1.5 truncate text-[13px] text-slate-600"><MessageSquare className="h-3.5 w-3.5" />{d.last_message.body}</div>}
                </div>
                <div className="text-right"><div className="font-display text-[16px] font-bold tabular">{d.value ? inr(d.value) : d.offer_value ? <span title="Open offer">{inr(d.offer_value)}<span className="ml-1 text-[11px] font-medium text-muted">offer</span></span> : "—"}</div><StatusBadge status={d.status} /></div>
              </Card>
            </Link>
          ))}
        </div>
      )}
    </div>
  );
}
