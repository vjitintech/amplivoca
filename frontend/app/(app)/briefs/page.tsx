"use client";
import Link from "next/link";
import { useQuery } from "@tanstack/react-query";
import { Megaphone, Plus } from "lucide-react";
import { api } from "@/lib/api";
import { Badge, Button, Card, EmptyState, inr, PageHeader, Skeleton, StatusBadge } from "@/components/ui";

export default function Briefs() {
  const q = useQuery({ queryKey: ["briefs"], queryFn: () => api<any>("/briefs") });
  return (
    <div>
      <PageHeader title="Briefs" subtitle="Describe what you need. We'll rank creators and explain why each one fits." actions={<Link href="/briefs/new"><Button><Plus className="h-4 w-4" /> New brief</Button></Link>} />
      {q.isLoading ? <Skeleton className="h-48" /> : q.data.items.length === 0 ? (
        <EmptyState icon={<Megaphone />} title="No briefs yet" body="Publish a brief to see ranked creator matches." action={<Link href="/briefs/new"><Button>Create a brief</Button></Link>} />
      ) : (
        <div className="grid gap-4 md:grid-cols-2">
          {q.data.items.map((b: any) => (
            <Link key={b.id} href={`/briefs/${b.id}`}>
              <Card className="h-full p-5 transition hover:-translate-y-0.5 hover:shadow-[var(--shadow-lift)]">
                <div className="flex items-start justify-between gap-3"><h3 className="font-display text-[17px] font-semibold">{b.title}</h3><StatusBadge status={b.status} /></div>
                <p className="mt-1 line-clamp-2 text-[13.5px] text-muted">{b.objective}</p>
                <div className="mt-3 flex flex-wrap gap-1.5">{(b.keywords?.length ? b.keywords.slice(0, 4) : [b.category]).map((k: string) => <Badge key={k} tone="brand">{k}</Badge>)}{b.platforms.map((p: string) => <Badge key={p} className="capitalize">{p}</Badge>)}{b.visibility === "private" && <Badge tone="amber">Private</Badge>}</div>
                <div className="mt-4 text-[13px] text-slate-600 tabular">{inr(b.budget_min)} – {inr(b.budget_max)}</div>
              </Card>
            </Link>
          ))}
        </div>
      )}
    </div>
  );
}
