"use client";
import { Card, inr, StatusBadge } from "@/components/ui";

// T08: read-only milestone list. Funding, evidence, approval and disputes arrive in T09–T10.
export function Milestones({ d }: { d: any }) {
  if (!d.milestones.length) return null;
  return (
    <Card className="p-5" data-testid="milestones">
      <h2 className="font-display text-[17px] font-semibold">Milestones</h2>
      <ul className="mt-3 space-y-2.5">
        {d.milestones.map((m: any) => (
          <li key={m.id} className="flex items-center justify-between rounded-xl border border-line p-3.5">
            <div><div className="text-[14px] font-semibold">{m.title}</div><div className="text-[12.5px] text-muted tabular">{inr(m.amount)}</div></div>
            <StatusBadge status={m.status} />
          </li>
        ))}
      </ul>
    </Card>
  );
}
