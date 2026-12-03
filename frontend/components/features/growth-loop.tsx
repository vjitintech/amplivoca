"use client";
import Link from "next/link";
import { useQuery } from "@tanstack/react-query";
import { ArrowRight, CheckCircle2, Circle, Repeat } from "lucide-react";
import { api } from "@/lib/api";
import { Card, cx } from "@/components/ui";

/** T38: the brand's growth loop — learn → brief → launch → measure → scale — with the next step highlighted. */
export function GrowthLoop({ compact = false }: { compact?: boolean }) {
  const q = useQuery({ queryKey: ["growth"], queryFn: () => api<any>("/growth") });
  if (!q.data) return null;
  const g = q.data;
  if (compact) {
    const n = g.next;
    return (
      <Card className="mb-6 flex flex-wrap items-center justify-between gap-3 p-4" data-testid="growth-mini">
        <div className="flex items-center gap-3">
          <Repeat className="h-5 w-5 text-brand-600" />
          <div>
            <div className="text-[13.5px] font-semibold">Your growth loop · {g.done} of {g.total} done</div>
            <div className="text-[12.5px] text-muted">{n ? `Next: ${n.title}` : "Loop complete — start the next round with a new study."}</div>
          </div>
        </div>
        <Link href="/growth" className="flex items-center gap-1 text-[13px] font-medium text-brand-700">Open guide<ArrowRight className="h-4 w-4" /></Link>
      </Card>
    );
  }
  return (
    <ol className="relative space-y-4" data-testid="growth-steps">
      {g.steps.map((s: any, i: number) => (
        <li key={s.key} data-testid={`growth-${s.key}`} data-state={s.state}>
          <Card className={cx("flex flex-wrap items-start gap-4 p-5", s.state === "next" && "ring-2 ring-brand-500")}>
            <div className="mt-0.5">{s.state === "done" ? <CheckCircle2 className="h-6 w-6 text-emerald-600" /> : <Circle className={cx("h-6 w-6", s.state === "next" ? "text-brand-600" : "text-slate-300")} />}</div>
            <div className="min-w-[220px] flex-1">
              <div className="text-[12px] font-semibold uppercase tracking-wider text-muted">Step {i + 1}{s.state === "next" && " · do this next"}</div>
              <h3 className="font-display text-[17px] font-semibold">{s.title}</h3>
              <p className="mt-0.5 text-[13.5px] text-slate-600">{s.why}</p>
              <p className="mt-1 text-[12.5px] text-muted">So far: {s.evidence}</p>
            </div>
            <Link href={s.action.href} className={cx("flex items-center gap-1 rounded-xl px-3.5 py-2 text-[13.5px] font-medium", s.state === "next" ? "bg-brand-600 text-white" : "border border-line text-slate-700 hover:border-brand-300")}>{s.action.label}<ArrowRight className="h-4 w-4" /></Link>
          </Card>
        </li>
      ))}
    </ol>
  );
}
