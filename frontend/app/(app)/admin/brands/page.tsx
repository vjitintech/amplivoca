"use client";
import { useState } from "react";
import Link from "next/link";
import { useQuery } from "@tanstack/react-query";
import { api } from "@/lib/api";
import { Badge, Card, cx, EmptyState, PageHeader, Skeleton } from "@/components/ui";

const STAGES: { key: string; label: string; tone: "slate" | "brand" | "green" | "amber" | "red" | "coral" | "sky" }[] = [
  { key: "submitted", label: "Submitted", tone: "sky" },
  { key: "under_review", label: "Under review", tone: "brand" },
  { key: "needs_info", label: "Needs info", tone: "amber" },
  { key: "approved", label: "Approved", tone: "green" },
  { key: "recheck_due", label: "Re-check due", tone: "coral" },
  { key: "rejected", label: "Rejected", tone: "red" },
];

export default function BrandBoard() {
  const [stage, setStage] = useState("submitted");
  const q = useQuery({ queryKey: ["brand-board"], queryFn: () => api<any>("/admin/brands") });
  const items = (q.data?.items ?? []).filter((x: any) => x.stage === stage);
  return (
    <div>
      <PageHeader title="Brand verification" subtitle="Every brand goes through a document checklist and is re-checked every 4 months." />
      <div className="mb-5 flex flex-wrap gap-2" data-testid="stage-tabs">
        {STAGES.map((s) => (
          <button key={s.key} onClick={() => setStage(s.key)} className={cx("rounded-xl px-3.5 py-2 text-[13.5px] font-medium ring-1 transition", stage === s.key ? "bg-brand-600 text-white ring-brand-600" : "bg-white text-slate-700 ring-line hover:ring-brand-300")}>
            {s.label} <span className="ml-1 tabular opacity-80">{q.data?.counts?.[s.key] ?? 0}</span>
          </button>
        ))}
      </div>
      {q.isLoading ? <Skeleton className="h-40" /> : items.length === 0 ? <EmptyState title="No brands in this stage" /> : (
        <div className="space-y-3">
          {items.map((x: any) => (
            <Link key={x.org_id} href={`/admin/brands/${x.org_id}`} data-testid="brand-row">
              <Card className="flex flex-wrap items-center justify-between gap-3 p-4 transition hover:shadow-[var(--shadow-lift)]">
                <div>
                  <div className="font-display text-[16px] font-semibold">{x.name}</div>
                  <div className="mt-0.5 text-[12.5px] capitalize text-muted">{x.entity_type} · submitted {new Date(x.submitted_at).toLocaleDateString("en-IN", { dateStyle: "medium" })}{x.next_check_on && ` · next check ${new Date(x.next_check_on).toLocaleDateString("en-IN", { dateStyle: "medium" })}`}</div>
                </div>
                <div className="flex items-center gap-3">
                  <div className="w-32"><div className="h-2 rounded-full bg-canvas"><div className="h-2 rounded-full bg-brand-500" style={{ width: `${(100 * x.checked) / Math.max(1, x.total)}%` }} /></div><div className="mt-1 text-right text-[12px] text-muted tabular">{x.checked}/{x.total} checked</div></div>
                  <Badge tone={STAGES.find((s) => s.key === x.stage)?.tone ?? "slate"}>{STAGES.find((s) => s.key === x.stage)?.label}</Badge>
                </div>
              </Card>
            </Link>
          ))}
        </div>
      )}
    </div>
  );
}
