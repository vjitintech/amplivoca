"use client";
import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { BarChart3, Copy, Link2 } from "lucide-react";
import { useToast } from "@/components/providers";
import { API_BASE, api, ApiError } from "@/lib/api";
import { Button, Card, inr, Input } from "@/components/ui";
import { QrPlacements } from "./qr-placements";

/** T25: tracked link + promo code per deal, clicks, recorded sales and cost per result. */
export function ResultsCard({ dealId, isBrand }: { dealId: string; isBrand: boolean }) {
  const qc = useQueryClient();
  const toast = useToast();
  const q = useQuery({ queryKey: ["results", dealId], queryFn: () => api<any>(`/deals/${dealId}/results`) });
  const [setup, setSetup] = useState({ destination_url: "", promo_code: "" });
  const [sale, setSale] = useState({ orders: "", revenue: "" });
  const done = () => qc.invalidateQueries({ queryKey: ["results", dealId] });
  const mk = useMutation({ mutationFn: () => api(`/deals/${dealId}/tracking`, { body: { destination_url: setup.destination_url, promo_code: setup.promo_code || undefined } }), onSuccess: () => { toast("ok", "Tracked link and promo code ready"); done(); }, onError: (e) => toast("err", (e as ApiError).message) });
  const rec = useMutation({ mutationFn: () => api(`/deals/${dealId}/sales`, { body: { orders: Number(sale.orders || 0), revenue: Math.round(Number(sale.revenue || 0) * 100) } }), onSuccess: () => { toast("ok", "Sales recorded"); setSale({ orders: "", revenue: "" }); done(); }, onError: (e) => toast("err", (e as ApiError).message) });
  if (q.isLoading) return null;
  const r = q.data;
  const link = r.tracking ? `${API_BASE}${r.tracking.path}` : "";
  const copy = (t: string) => { navigator.clipboard?.writeText(t); toast("ok", "Copied"); };
  return (
    <Card className="p-5" data-testid="results">
      <div className="flex items-center gap-2"><BarChart3 className="h-5 w-5 text-brand-600" /><h3 className="font-display text-[17px] font-semibold">Results</h3></div>
      {!r.tracking ? (
        isBrand ? (
          <div className="mt-3 space-y-3">
            <p className="text-[13px] text-muted">Give this creator a tracked link and a promo code, so you can see clicks and sales from their content.</p>
            <Input label="Where should the link go?" name="destination_url" placeholder="https://yourbrand.com/product" value={setup.destination_url} onChange={(e) => setSetup({ ...setup, destination_url: e.target.value })} />
            <Input label="Promo code (optional)" name="promo_code" placeholder="Leave empty to create one, e.g. KIRAN-7Q4" value={setup.promo_code} onChange={(e) => setSetup({ ...setup, promo_code: e.target.value })} />
            <Button size="sm" onClick={() => mk.mutate()} loading={mk.isPending} disabled={!setup.destination_url}><Link2 className="h-4 w-4" /> Create tracked link</Button>
          </div>
        ) : <p className="mt-3 text-[13px] text-muted">The brand hasn&apos;t set up a tracked link yet.</p>
      ) : (
        <>
          <div className="mt-3 space-y-2 rounded-xl bg-canvas p-3 text-[13px]">
            <div className="flex items-center justify-between gap-2"><span className="min-w-0 truncate"><span className="text-muted">Link: </span><span className="font-mono" data-testid="tracked-link">{link}</span></span><button aria-label="Copy link" onClick={() => copy(link)} className="rounded-lg p-1.5 hover:bg-white"><Copy className="h-4 w-4" /></button></div>
            <div className="flex items-center justify-between gap-2"><span><span className="text-muted">Promo code: </span><span className="font-mono font-bold" data-testid="promo-code">{r.tracking.promo_code}</span></span><button aria-label="Copy promo code" onClick={() => copy(r.tracking.promo_code)} className="rounded-lg p-1.5 hover:bg-white"><Copy className="h-4 w-4" /></button></div>
            {!isBrand && <p className="text-[12px] text-muted">Put this link in your bio or caption and mention the code, so your results are counted.</p>}
          </div>
          <dl className="mt-4 grid grid-cols-3 gap-3 text-center" data-testid="results-stats">
            {[["Real clicks", r.clicks], ["Orders", r.orders], ["Revenue", inr(r.revenue)]].map(([k, v]) => <div key={k as string} className="rounded-xl border border-line p-2.5"><dt className="text-[12px] text-muted">{k}</dt><dd className="font-display text-[18px] font-bold tabular">{v as any}</dd></div>)}
          </dl>
          {r.filtered_clicks > 0 && <p className="mt-1 text-[12px] text-muted" data-testid="filtered-clicks">{r.filtered_clicks} bot, link-preview or repeat visits were not counted.</p>}
          {r.cost ? (
            <p className="mt-3 text-[12.5px] text-slate-600" data-testid="unit-costs">
              Cost per click {r.cost_per_click != null ? inr(r.cost_per_click) : "—"} · cost per order {r.cost_per_order != null ? inr(r.cost_per_order) : "—"}{r.return_on_spend != null && ` · revenue is ${r.return_on_spend}× the fee`}
            </p>
          ) : null}
          {isBrand && (
            <div className="mt-4 grid grid-cols-[1fr_1fr_auto] items-end gap-2 border-t border-line pt-4">
              <Input label="Orders with this code" name="orders" inputMode="numeric" value={sale.orders} onChange={(e) => setSale({ ...sale, orders: e.target.value })} />
              <Input label="Revenue (₹)" name="revenue" inputMode="numeric" value={sale.revenue} onChange={(e) => setSale({ ...sale, revenue: e.target.value })} />
              <Button size="sm" variant="secondary" onClick={() => rec.mutate()} loading={rec.isPending} disabled={!sale.orders && !sale.revenue}>Record</Button>
            </div>
          )}
          <QrPlacements dealId={dealId} isBrand={isBrand} placements={r.placements ?? []} />
        </>
      )}
    </Card>
  );
}
