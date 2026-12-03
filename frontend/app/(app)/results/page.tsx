"use client";
import Link from "next/link";
import { useQuery } from "@tanstack/react-query";
import { Megaphone, Trophy, Users } from "lucide-react";
import { api } from "@/lib/api";
import { YouVsIndex } from "@/components/features/benchmarks";
import { Card, EmptyState, inr, PageHeader, Skeleton, StatusBadge } from "@/components/ui";

const money = (n?: number | null) => (n == null ? "—" : inr(n));

export default function Results() {
  const q = useQuery({ queryKey: ["results-overview"], queryFn: () => api<any>("/results/overview") });
  if (q.isLoading) return <Skeleton className="h-96" />;
  const { totals: t, amplify, pulse, best_creators: best } = q.data;
  const tiles: [string, string][] = [
    ["Creator spend", money(t.amplify_spend)],
    ["Clicks", String(t.clicks)],
    ["Orders", String(t.orders)],
    ["Revenue", money(t.revenue)],
    ["Cost per order", money(t.cost_per_order)],
    ["Customer responses", String(t.responses)],
    ["Cost per response", money(t.cost_per_response)],
    ["Average rating", t.average_rating == null ? "—" : `${t.average_rating} / 5`],
  ];
  return (
    <div>
      <PageHeader title="Results" subtitle="Creator reach and real customer feedback in one place — what each rupee brought back." />
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4" data-testid="result-totals">
        {tiles.map(([k, v]) => <Card key={k} className="p-4"><div className="text-[12.5px] text-muted">{k}</div><div className="mt-1 font-display text-[22px] font-bold tabular">{v}</div></Card>)}
      </div>
      {t.return_on_spend != null && <p className="mt-3 text-[13.5px] text-slate-700" data-testid="roas">Revenue from creator deals is <span className="font-semibold">{t.return_on_spend}×</span> what you paid creators.</p>}
      <div className="mt-6 grid gap-6 lg:grid-cols-[1.6fr_1fr]">
        <Card className="overflow-hidden" data-testid="amplify-results">
          <div className="flex items-center gap-2 border-b border-line px-5 py-4"><Megaphone className="h-5 w-5 text-brand-600" /><h2 className="font-display text-[17px] font-semibold">Creator deals · Amplify</h2></div>
          {amplify.length === 0 ? <div className="p-5"><EmptyState title="No creator deals yet" body="Results appear once a deal has a tracked link." /></div> : (
            <div className="overflow-x-auto"><table className="w-full text-[13.5px]"><thead className="bg-canvas text-left text-[12px] text-muted"><tr><th className="px-4 py-2.5">Creator</th><th className="px-4 py-2.5 text-right">Cost</th><th className="px-4 py-2.5 text-right">Clicks</th><th className="px-4 py-2.5 text-right">Orders</th><th className="px-4 py-2.5 text-right">Revenue</th><th className="px-4 py-2.5 text-right">Per order</th></tr></thead>
              <tbody>{amplify.map((d: any) => (
                <tr key={d.deal_id} className="border-t border-line"><td className="px-4 py-2.5"><Link href={`/deals/${d.deal_id}`} className="font-semibold hover:text-brand-700">{d.creator}</Link><div className="text-[12px] text-muted">{d.title}</div></td><td className="px-4 py-2.5 text-right tabular">{money(d.cost)}</td><td className="px-4 py-2.5 text-right tabular">{d.clicks}</td><td className="px-4 py-2.5 text-right tabular">{d.orders}</td><td className="px-4 py-2.5 text-right tabular">{money(d.revenue)}</td><td className="px-4 py-2.5 text-right tabular">{money(d.cost_per_order)}</td></tr>
              ))}</tbody></table></div>
          )}
        </Card>
        <Card className="h-fit p-5" data-testid="best-creators">
          <div className="flex items-center gap-2"><Trophy className="h-5 w-5 text-amber-500" /><h2 className="font-display text-[17px] font-semibold">Best-performing creators</h2></div>
          {best.length === 0 ? <p className="mt-3 text-[13.5px] text-muted">Appears once tracked links get clicks or sales.</p> : (
            <ol className="mt-3 space-y-2.5">{best.map((d: any, i: number) => (
              <li key={d.deal_id} className="flex items-center justify-between gap-3 rounded-xl bg-canvas p-3"><span className="flex items-center gap-2.5"><span className="grid h-7 w-7 place-items-center rounded-full bg-white font-display text-[13px] font-bold ring-1 ring-line">{i + 1}</span><Link href={`/creators/${d.creator_profile}`} className="font-semibold hover:text-brand-700">{d.creator}</Link></span><span className="text-right text-[12.5px] text-slate-600 tabular">{money(d.revenue)} · {d.orders} orders</span></li>
            ))}</ol>
          )}
        </Card>
      </div>
      <Card className="mt-6 overflow-hidden" data-testid="pulse-results">
        <div className="flex items-center gap-2 border-b border-line px-5 py-4"><Users className="h-5 w-5 text-coral-500" /><h2 className="font-display text-[17px] font-semibold">Customer campaigns · Pulse</h2></div>
        {pulse.length === 0 ? <div className="p-5"><EmptyState title="No customer campaigns yet" /></div> : (
          <div className="overflow-x-auto"><table className="w-full text-[13.5px]"><thead className="bg-canvas text-left text-[12px] text-muted"><tr><th className="px-4 py-2.5">Campaign</th><th className="px-4 py-2.5">Status</th><th className="px-4 py-2.5 text-right">Verified</th><th className="px-4 py-2.5 text-right">Responses</th><th className="px-4 py-2.5 text-right">Rating</th><th className="px-4 py-2.5 text-right">Per response</th></tr></thead>
            <tbody>{pulse.map((c: any) => (
              <tr key={c.campaign_id} className="border-t border-line"><td className="px-4 py-2.5"><Link href={`/campaigns/${c.campaign_id}`} className="font-semibold hover:text-brand-700">{c.title}</Link></td><td className="px-4 py-2.5"><StatusBadge status={c.status} /></td><td className="px-4 py-2.5 text-right tabular">{c.verified}/{c.target}</td><td className="px-4 py-2.5 text-right tabular">{c.responses}</td><td className="px-4 py-2.5 text-right tabular">{c.average_rating ?? "—"}</td><td className="px-4 py-2.5 text-right tabular">{money(c.cost_per_response)}</td></tr>
            ))}</tbody></table></div>
        )}
      </Card>
      <YouVsIndex />
    </div>
  );
}
