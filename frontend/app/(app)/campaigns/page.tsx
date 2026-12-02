"use client";
import Link from "next/link";
import { useQuery } from "@tanstack/react-query";
import { MapPin, Plus, Users } from "lucide-react";
import { useSession } from "@/components/providers";
import { activeProfile, api } from "@/lib/api";
import { Badge, Button, Card, EmptyState, inr, PageHeader, Skeleton, StatusBadge } from "@/components/ui";

const KIND_LABEL: Record<string, string> = { app_testing: "App testing", product_trial: "Product trial", research: "Customer research", sampling: "Product sampling", activation: "Local activation", mystery_shopping: "Mystery shopping" };

export default function Campaigns() {
  const { session } = useSession();
  const role = activeProfile(session)?.role;
  const q = useQuery({ queryKey: ["campaigns", role], queryFn: () => api<any>("/campaigns") });
  return (
    <div>
      <PageHeader
        title={role === "business" ? "Campaigns" : "Open campaigns"}
        subtitle={role === "business" ? "Recruit real people for testing, research and activations — and learn what they genuinely think." : "Apply to lead campaigns in the cities you cover."}
        actions={role === "business" ? <Link href="/campaigns/new"><Button><Plus className="h-4 w-4" /> New campaign</Button></Link> : undefined}
      />
      {q.isLoading ? <Skeleton className="h-48" /> : q.data.items.length === 0 ? <EmptyState icon={<Users />} title="No campaigns yet" body={role === "business" ? "Create a campaign to recruit leads and participants." : "New campaigns appear here when businesses publish them."} /> : (
        <div className="grid gap-4 md:grid-cols-2" data-testid="campaign-list">
          {q.data.items.map((c: any) => (
            <Link key={c.id} href={`/campaigns/${c.id}`}>
              <Card className="h-full p-5 transition hover:-translate-y-0.5 hover:shadow-[var(--shadow-lift)]">
                <div className="flex items-start justify-between gap-3"><Badge tone="coral">{KIND_LABEL[c.kind]}</Badge><div className="flex gap-1.5">{c.my_application && <StatusBadge status={c.my_application} />}<StatusBadge status={c.status} /></div></div>
                <h3 className="mt-3 font-display text-[17px] font-semibold">{c.title}</h3>
                <p className="mt-1 line-clamp-2 text-[13.5px] text-muted">{c.objective}</p>
                <div className="mt-4 flex flex-wrap items-center gap-x-4 gap-y-1 text-[13px] text-slate-600">
                  <span className="flex items-center gap-1 capitalize"><MapPin className="h-3.5 w-3.5" />{c.cities.join(", ")}</span>
                  <span className="tabular">{c.target_participants} participants</span>
                  <span className="tabular">{inr(c.incentive_per_participant)} each</span>
                  <span className="tabular">Lead fee {inr(c.lead_fee)}</span>
                </div>
              </Card>
            </Link>
          ))}
        </div>
      )}
    </div>
  );
}
