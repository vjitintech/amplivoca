"use client";
import Link from "next/link";
import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Download, FileText } from "lucide-react";
import { activeProfile, api, apiDownload } from "@/lib/api";
import { useSession, useToast } from "@/components/providers";
import { Badge, Button, Card, EmptyState, inr, PageHeader, Skeleton } from "@/components/ui";

/** T32: GST tax invoices (brands) or payout statements (creators/leads), plus a monthly money report. */
export default function Invoices() {
  const { session } = useSession();
  const toast = useToast();
  const payer = activeProfile(session)?.role === "business";
  const thisMonth = new Date().toISOString().slice(0, 7);
  const [from, setFrom] = useState("");
  const [to, setTo] = useState(thisMonth);
  const qs = `?${from ? `from=${from}&` : ""}to=${to}`;
  const list = useQuery({ queryKey: ["invoices"], queryFn: () => api<any>("/invoices") });
  const rep = useQuery({ queryKey: ["money-report", from, to], queryFn: () => api<any>(`/reports/money${qs}`) });
  const [busy, setBusy] = useState(false);
  const download = async () => {
    setBusy(true);
    try {
      await apiDownload(`/reports/money${qs}&format=csv`, "amplivoca-report.csv");
      toast("ok", "Report downloaded");
    } catch (e: any) {
      toast("err", e.message);
    } finally {
      setBusy(false);
    }
  };
  if (list.isLoading) return <Skeleton className="h-96" />;
  const items = list.data?.items ?? [];
  const r = rep.data;
  return (
    <div className="space-y-6">
      <PageHeader
        title={payer ? "Invoices & spend" : "Payouts & earnings"}
        subtitle={payer ? "A GST tax invoice for the platform fee is issued each time a payment is released. Creator and lead payments are shown alongside." : "A payout statement is issued each time money is released to you."}
      />
      <Card className="p-5" data-testid="money-report">
        <div className="flex flex-wrap items-end justify-between gap-3">
          <div>
            <h2 className="font-display text-[17px] font-bold">{payer ? "Spend report" : "Earnings report"}</h2>
            <p className="text-[12.5px] text-muted">Month by month. Leave “From” empty for this financial year (April onwards).</p>
          </div>
          <div className="flex flex-wrap items-end gap-2 text-[13px]">
            <label className="flex flex-col">From<input aria-label="From month" type="month" value={from} onChange={(e) => setFrom(e.target.value)} className="rounded-lg border border-line px-2 py-1.5" /></label>
            <label className="flex flex-col">To<input aria-label="To month" type="month" value={to} onChange={(e) => setTo(e.target.value)} className="rounded-lg border border-line px-2 py-1.5" /></label>
            <Button size="sm" variant="secondary" loading={busy} onClick={download}><Download className="h-4 w-4" />Download CSV</Button>
          </div>
        </div>
        {r && (
          <div className="mt-4 overflow-x-auto">
            <table className="w-full text-left text-[13px]" data-testid="report-table">
              <thead className="text-[12px] text-muted"><tr><th className="py-1.5">Month</th><th>{payer ? "Payments" : "Payouts"}</th><th>{payer ? "Paid to creators & leads" : "Earnings"}</th>{payer && <><th>Platform fee</th><th>GST</th><th>Total spend</th></>}</tr></thead>
              <tbody className="tabular">
                {r.months.map((m: any) => (
                  <tr key={m.month} className="border-t border-line"><td className="py-1.5">{m.month}</td><td>{m.count}</td><td>{inr(m.work_value)}</td>{payer && <><td>{inr(m.platform_fee)}</td><td>{inr(m.cgst_sgst + m.igst)}</td><td>{inr(m.total)}</td></>}</tr>
                ))}
                <tr className="border-t-2 border-line font-semibold" data-testid="report-total"><td className="py-1.5">Total</td><td>{r.totals.count}</td><td>{inr(r.totals.work_value)}</td>{payer && <><td>{inr(r.totals.platform_fee)}</td><td>{inr(r.totals.cgst_sgst + r.totals.igst)}</td><td>{inr(r.totals.total)}</td></>}</tr>
              </tbody>
            </table>
          </div>
        )}
      </Card>
      {items.length === 0 ? (
        <EmptyState icon={<FileText />} title="Nothing here yet" body={payer ? "Invoices appear when you release a payment to a creator or lead." : "Statements appear when a payment is released to you."} />
      ) : (
        <Card className="divide-y divide-line" data-testid="invoice-list">
          {items.map((i: any) => (
            <Link key={i.id} href={`/invoices/${i.id}`} className="flex flex-wrap items-center justify-between gap-2 px-5 py-3 hover:bg-canvas">
              <div className="min-w-0">
                <div className="flex items-center gap-2 font-mono text-[13px] font-semibold">{i.number}<Badge tone={i.kind === "tax_invoice" ? "brand" : "green"}>{i.kind === "tax_invoice" ? "Tax invoice" : "Payout statement"}</Badge></div>
                <div className="truncate text-[13px] text-muted">{i.description} · {new Date(i.issued_at).toLocaleDateString("en-IN", { dateStyle: "medium" })}</div>
              </div>
              <div className="font-display text-[16px] font-bold tabular">{inr(i.kind === "tax_invoice" ? i.total : i.work_value)}</div>
            </Link>
          ))}
        </Card>
      )}
    </div>
  );
}
