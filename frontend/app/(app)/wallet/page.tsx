"use client";
import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ArrowDownLeft, ArrowUpRight, Wallet as WalletIcon } from "lucide-react";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { Button, Card, cx, inr, Input, PageHeader, Skeleton } from "@/components/ui";

/** T37: prepaid wallet (simulated on the test server). */
export default function WalletPage() {
  const qc = useQueryClient();
  const toast = useToast();
  const q = useQuery({ queryKey: ["wallet"], queryFn: () => api<any>("/wallet") });
  const [amt, setAmt] = useState("10000");
  const [out, setOut] = useState("");
  const done = (msg: string) => ({ onSuccess: (v: any) => { qc.setQueryData(["wallet"], v); toast("ok", msg); }, onError: (e: unknown) => toast("err", (e as ApiError).message) });
  const top = useMutation({ mutationFn: () => api("/wallet/top-up", { body: { amount: Math.round(Number(amt) * 100), request_id: crypto.randomUUID() } }), ...done("Wallet topped up") });
  const wd = useMutation({ mutationFn: () => api("/wallet/withdraw", { body: { amount: Math.round(Number(out) * 100) } }), ...done("Withdrawal sent to your bank") });
  const claim = useMutation({ mutationFn: () => api("/wallet/claim-refunds", { body: {} }), ...done("Refunds moved to your wallet") });
  if (q.isLoading) return <Skeleton className="h-96" />;
  const w = q.data;
  return (
    <div className="space-y-6">
      <PageHeader title="Wallet" subtitle="Top up once, then fund creator milestones and campaign incentives instantly. Money still waits in a held account until you approve the work." />
      <div className="grid gap-4 lg:grid-cols-[1.1fr_1fr]">
        <Card className="bg-gradient-to-br from-brand-700 to-brand-500 p-6 text-white" data-testid="wallet-balance">
          <div className="flex items-center gap-2 text-[13px] opacity-90"><WalletIcon className="h-4 w-4" />Available balance</div>
          <div className="mt-2 font-display text-[36px] font-bold tabular">{inr(w.balance)}</div>
          {w.refunds_due > 0 && (
            <div className="mt-4 flex flex-wrap items-center justify-between gap-2 rounded-xl bg-white/15 px-3 py-2 text-[13px]" data-testid="refunds-due">
              <span>{inr(w.refunds_due)} in refunds is waiting</span>
              <Button size="sm" variant="secondary" onClick={() => claim.mutate()} loading={claim.isPending}>Move to wallet</Button>
            </div>
          )}
          {w.simulated && <p className="mt-4 text-[11.5px] opacity-80">Test server: top-ups and withdrawals are simulated — no real money moves.</p>}
        </Card>
        <Card className="space-y-4 p-6">
          <div className="flex items-end gap-2"><Input label="Top up (₹)" name="topup" inputMode="numeric" value={amt} onChange={(e) => setAmt(e.target.value)} /><Button onClick={() => top.mutate()} loading={top.isPending}>Add money</Button></div>
          <div className="flex flex-wrap gap-2">{[5000, 25000, 100000].map((v) => <button key={v} onClick={() => setAmt(String(v))} className="rounded-lg border border-line px-3 py-1 text-[12.5px] hover:border-brand-300">₹{v.toLocaleString("en-IN")}</button>)}</div>
          <div className="flex items-end gap-2 border-t border-line pt-4"><Input label="Withdraw to bank (₹)" name="withdraw" inputMode="numeric" value={out} onChange={(e) => setOut(e.target.value)} /><Button variant="secondary" onClick={() => wd.mutate()} loading={wd.isPending} disabled={!Number(out)}>Withdraw</Button></div>
        </Card>
      </div>
      <Card className="p-5">
        <h2 className="font-display text-[17px] font-semibold">History</h2>
        <ul className="mt-3 divide-y divide-line" data-testid="wallet-history">
          {w.history.map((h: any, i: number) => (
            <li key={i} className="flex items-center justify-between py-2.5 text-[13.5px]">
              <span className="flex items-center gap-2">{h.amount >= 0 ? <ArrowDownLeft className="h-4 w-4 text-emerald-600" /> : <ArrowUpRight className="h-4 w-4 text-slate-500" />}{h.label}<span className="text-[12px] text-muted">{new Date(h.at).toLocaleString("en-IN", { dateStyle: "medium", timeStyle: "short" })}</span></span>
              <span className={cx("font-semibold tabular", h.amount >= 0 ? "text-emerald-700" : "text-slate-700")}>{h.amount >= 0 ? "+" : "−"}{inr(Math.abs(h.amount))}</span>
            </li>
          ))}
          {w.history.length === 0 && <li className="py-3 text-[13px] text-muted">No wallet activity yet.</li>}
        </ul>
      </Card>
    </div>
  );
}
