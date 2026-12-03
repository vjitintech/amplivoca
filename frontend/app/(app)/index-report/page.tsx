"use client";
import { useQuery } from "@tanstack/react-query";
import { api } from "@/lib/api";
import { Range } from "@/components/features/benchmarks";
import { Card, PageHeader, Skeleton } from "@/components/ui";

const KIND: Record<string, string> = { app_testing: "App testing", product_trial: "Product trial", research: "Research", sampling: "Sampling", activation: "Activation", mystery_shopping: "Mystery shopping" };

/** T42: Amplivoca India Index — anonymised benchmarks for creators, results, customers and trust. */
export default function IndexReport() {
  const q = useQuery({ queryKey: ["bench"], queryFn: () => api<any>("/benchmarks") });
  if (q.isLoading) return <Skeleton className="h-96" />;
  const d = q.data;
  const pct = (x: number | null) => (x == null ? <span className="text-[12.5px] text-muted">Not enough data yet</span> : <span className="font-display text-[17px] font-bold tabular">{x}%</span>);
  return (
    <div data-testid="india-index">
      <PageHeader title={d.title} subtitle="What creator deals and customer studies really cost and deliver in India — from real activity on Amplivoca, anonymised." />
      <div className="grid gap-5 lg:grid-cols-2">
        <Card className="p-5">
          <h2 className="font-display text-[17px] font-semibold">Creator deal value by audience size</h2>
          <ul className="mt-3 space-y-2" data-testid="index-bands">{d.creators.deal_value_by_band.map((b: any) => <li key={b.band} className="flex items-center justify-between gap-2 text-[13.5px]"><span className="capitalize">{b.band}</span><Range v={b.deal_value} /></li>)}</ul>
          <div className="mt-3 flex justify-between border-t border-line pt-3 text-[13.5px]"><span>Days from agreed terms to first payment</span><Range v={d.creators.days_to_first_payment} money={false} unit=" d" /></div>
        </Card>
        <Card className="p-5">
          <h2 className="font-display text-[17px] font-semibold">Results from creator content</h2>
          <div className="mt-3 space-y-2 text-[13.5px]">
            <div className="flex justify-between gap-2"><span>Cost per order</span><Range v={d.results.cost_per_order} /></div>
            <div className="flex justify-between gap-2"><span>Cost per real click</span><Range v={d.results.cost_per_click} /></div>
            <div className="flex justify-between gap-2"><span>Awareness lift from content</span><Range v={d.customers.awareness_lift_pts} money={false} unit=" pts" /></div>
          </div>
        </Card>
        <Card className="p-5">
          <h2 className="font-display text-[17px] font-semibold">Real-customer studies (Pulse)</h2>
          <div className="mt-3 flex justify-between gap-2 text-[13.5px]"><span>Cost per verified customer</span><Range v={d.customers.cost_per_verified_customer} /></div>
          <ul className="mt-2 space-y-1.5">{d.customers.by_campaign_type.map((k: any) => <li key={k.kind} className="flex justify-between gap-2 text-[13px]"><span className="text-slate-600">{KIND[k.kind] ?? k.kind}</span><Range v={k.cost_per_verified} /></li>)}</ul>
        </Card>
        <Card className="p-5">
          <h2 className="font-display text-[17px] font-semibold">Trust and compliance</h2>
          <div className="mt-3 space-y-2 text-[13.5px]">
            <div className="flex justify-between gap-2"><span>Ad label right in the first draft</span>{pct(d.trust.ad_label_right_first_time_pct)}</div>
            <div className="flex justify-between gap-2"><span>Sponsored posts kept up for the agreed days</span>{pct(d.trust.posts_kept_up_pct)}</div>
          </div>
        </Card>
      </div>
      <p className="mt-5 max-w-3xl text-[12.5px] text-muted">{d.method}</p>
    </div>
  );
}
