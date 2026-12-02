"use client";
import { useQuery } from "@tanstack/react-query";
import { Scale } from "lucide-react";
import { api } from "@/lib/api";
import { Badge, Card, inr, PageHeader, Skeleton, Stat } from "@/components/ui";

export default function Ledger() {
  const q = useQuery({ queryKey: ["ledger"], queryFn: () => api<any>("/admin/ledger") });
  if (q.isLoading) return <Skeleton className="h-96" />;
  const l = q.data;
  return (
    <div>
      <PageHeader title="Ledger" subtitle="Double-entry record of every rupee. Balances are derived from entries, never edited." actions={<Badge tone={l.trial_balance.balanced ? "green" : "red"}><Scale className="h-3.5 w-3.5" />{l.trial_balance.balanced ? "Trial balance OK" : "Out of balance"}</Badge>} />
      <div className="grid gap-4 sm:grid-cols-3 lg:grid-cols-6" data-testid="ledger-totals">
        <Stat label="Collected via partner" value={inr(l.totals.partner_clearing)} />
        <Stat label="Held for milestones" value={inr(l.totals.held_in_escrow)} />
        <Stat label="Payable to providers" value={inr(l.totals.payable_to_providers)} />
        <Stat label="Refunds due" value={inr(l.totals.refunds_due)} />
        <Stat label="Platform fees" value={inr(l.totals.platform_fees)} />
        <Stat label="GST payable" value={inr(l.totals.gst_payable)} />
      </div>
      <Card className="mt-6 overflow-hidden">
        <table className="w-full text-[13.5px]">
          <thead className="bg-canvas text-left text-[12px] uppercase tracking-wider text-muted"><tr><th className="px-5 py-3">Account</th><th className="px-5 py-3">Type</th><th className="px-5 py-3 text-right">Debits</th><th className="px-5 py-3 text-right">Credits</th></tr></thead>
          <tbody className="divide-y divide-line">
            {l.accounts.slice(0, 40).map((a: any) => (
              <tr key={a.code}><td className="px-5 py-2.5 font-mono text-[12.5px]">{a.code.length > 46 ? a.code.slice(0, 46) + "…" : a.code}</td><td className="px-5 py-2.5 capitalize">{a.kind}</td><td className="px-5 py-2.5 text-right tabular">{inr(a.debit)}</td><td className="px-5 py-2.5 text-right tabular">{inr(a.credit)}</td></tr>
            ))}
          </tbody>
          <tfoot className="bg-canvas font-semibold"><tr><td className="px-5 py-3" colSpan={2}>Totals · {l.transactions} transactions</td><td className="px-5 py-3 text-right tabular">{inr(l.trial_balance.debits)}</td><td className="px-5 py-3 text-right tabular">{inr(l.trial_balance.credits)}</td></tr></tfoot>
        </table>
      </Card>
    </div>
  );
}
