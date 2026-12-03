"use client";
import { useQuery } from "@tanstack/react-query";
import { TrendingUp } from "lucide-react";
import { api } from "@/lib/api";
import { Card, cx } from "@/components/ui";

const rs = (n: number) => `₹${Math.round(n).toLocaleString("en-IN")}`;
const NA = <span className="text-[12.5px] text-muted">Not enough data yet</span>;

export function Range({ v, money = true, unit = "" }: { v: any; money?: boolean; unit?: string }) {
  if (!v) return NA;
  const f = (x: number) => (money ? rs(x) : `${x}${unit}`);
  return <span className="tabular"><span className="font-display text-[17px] font-bold">{f(v.median)}</span> <span className="text-[12px] text-muted">median · {f(v.p25)}–{f(v.p75)} · n={v.n}</span></span>;
}

/** T42: a brand's own numbers against the index. */
export function YouVsIndex() {
  const q = useQuery({ queryKey: ["bench-mine"], queryFn: () => api<any>("/benchmarks/mine") });
  if (!q.data) return null;
  return (
    <Card className="mt-6 p-5" data-testid="you-vs-index">
      <h2 className="flex items-center gap-2 font-display text-[17px] font-semibold"><TrendingUp className="h-5 w-5 text-brand-600" />You vs the Amplivoca India Index</h2>
      <table className="mt-3 w-full text-left text-[13.5px]">
        <thead className="text-[12px] text-muted"><tr><th className="py-1">Metric</th><th>Yours</th><th>Index</th><th></th></tr></thead>
        <tbody>
          {q.data.rows.map((r: any) => (
            <tr key={r.metric} className="border-t border-line">
              <td className="py-2">{r.metric}</td>
              <td className="tabular">{r.yours == null ? "—" : r.metric.includes("lift") ? `${r.yours} pts` : rs(r.yours)}</td>
              <td><Range v={r.index} money={!r.metric.includes("lift")} unit=" pts" /></td>
              <td>{r.verdict && <span className={cx("rounded-full px-2 py-0.5 text-[11.5px] font-medium", r.verdict === "better than most" ? "bg-emerald-50 text-emerald-700" : r.verdict === "typical" ? "bg-slate-100 text-slate-700" : "bg-amber-50 text-amber-800")}>{r.verdict}</span>}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </Card>
  );
}
