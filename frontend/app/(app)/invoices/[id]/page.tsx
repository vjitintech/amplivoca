"use client";
import { use } from "react";
import { useQuery } from "@tanstack/react-query";
import { Printer } from "lucide-react";
import { api } from "@/lib/api";
import { Button, Card, inr, Skeleton } from "@/components/ui";

/** Printable GST tax invoice / payout statement. Use the browser's "Save as PDF" to keep a copy. */
export default function InvoiceView({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params);
  const q = useQuery({ queryKey: ["invoice", id], queryFn: () => api<any>(`/invoices/${id}`) });
  if (q.isLoading) return <Skeleton className="h-96" />;
  const v = q.data;
  const tax = v.kind === "tax_invoice";
  const row = (k: string, val: React.ReactNode, strong = false) => (
    <tr className={strong ? "border-t-2 border-ink font-bold" : "border-t border-line"}><td className="py-1.5">{k}</td><td className="text-right tabular">{val}</td></tr>
  );
  return (
    <div className="mx-auto max-w-3xl space-y-4">
      <div className="flex justify-end print:hidden"><Button variant="secondary" onClick={() => window.print()}><Printer className="h-4 w-4" />Print / save as PDF</Button></div>
      <Card className="p-8 print:border-0 print:shadow-none" data-testid="invoice">
        {v.specimen && <div className="mb-4 rounded-lg bg-amber-50 px-3 py-2 text-center text-[12.5px] font-semibold text-amber-800" data-testid="specimen">TEST SERVER — specimen only, not valid for tax. Real invoices carry Amplivoca&apos;s GSTIN.</div>}
        <div className="flex flex-wrap justify-between gap-4">
          <div>
            <h1 className="font-display text-[24px] font-bold">{tax ? "Tax Invoice" : "Payout Statement"}</h1>
            <div className="font-mono text-[14px]" data-testid="invoice-number">{v.number}</div>
            <div className="text-[13px] text-muted">Date: {new Date(v.issued_at).toLocaleDateString("en-IN", { dateStyle: "long" })}</div>
          </div>
          <div className="text-right text-[13px]">
            <div className="font-semibold">{v.supplier.name}</div>
            <div className="text-muted">{v.supplier.address}</div>
            <div>GSTIN: {v.supplier.gstin ?? "— (to be added)"}</div>
            <div className="text-muted">State: {v.supplier.state}</div>
          </div>
        </div>
        <div className="mt-6 rounded-xl bg-canvas p-4 text-[13px]">
          <div className="text-muted">{tax ? "Billed to" : "Paid to"}</div>
          <div className="font-semibold">{v.party_name}</div>
          {v.party_gstin && <div>GSTIN: {v.party_gstin}</div>}
          {tax && <div>Place of supply: {v.place_of_supply}</div>}
        </div>
        <table className="mt-6 w-full text-[13.5px]" data-testid="invoice-lines">
          <tbody>
            {tax ? (
              <>
                <tr className="text-[12px] text-muted"><td className="pb-1">{v.description} (SAC {v.sac})</td><td className="text-right">Amount</td></tr>
                {row("Platform service fee (taxable value)", inr(v.taxable))}
                {v.igst > 0 ? row("IGST @ 18%", inr(v.igst)) : <>{row("CGST @ 9%", inr(v.cgst))}{row("SGST @ 9%", inr(v.sgst))}</>}
                {row("Invoice total", inr(v.total), true)}
              </>
            ) : (
              <>
                {row(v.description, inr(v.work_value))}
                {row("Amount paid", inr(v.work_value), true)}
              </>
            )}
          </tbody>
        </table>
        <p className="mt-2 text-[12.5px] italic text-slate-600" data-testid="in-words">{v.total_in_words}</p>
        {tax && <p className="mt-4 text-[12px] text-muted">The payment of {inr(v.work_value)} to the creator or lead for this work is passed on in full and is not part of this invoice. Tax is not payable under reverse charge.</p>}
        {!tax && <p className="mt-4 text-[12px] text-muted">This statement records money released to you on Amplivoca. If you are GST-registered, issue your own invoice to the brand for this amount.</p>}
      </Card>
    </div>
  );
}
