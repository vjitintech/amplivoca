"use client";
import Link from "next/link";
import { BadgeCheck, MapPin } from "lucide-react";
import { Badge, Card, inr, ProvenanceBadge } from "@/components/ui";
import { compact, PLATFORM_LABEL } from "@/lib/format";

export function CreatorCard({ c, footer, aside }: { c: any; footer?: React.ReactNode; aside?: React.ReactNode }) {
  const top = (c.socials ?? [])[0];
  return (
    <Card className="group flex h-full flex-col p-5 transition-all duration-300 hover:-translate-y-0.5 hover:shadow-[var(--shadow-lift)]" data-testid="creator-card">
      <div className="flex items-start gap-3.5">
        <div className="grid h-12 w-12 shrink-0 place-items-center rounded-2xl bg-gradient-to-br from-brand-500 via-brand-400 to-coral-400 font-display text-[18px] font-bold text-white">{c.display_name.slice(0, 1)}</div>
        <div className="min-w-0 flex-1">
          <Link href={`/creators/${c.profile_id}`} className="flex items-center gap-1.5 font-display text-[16.5px] font-semibold hover:text-brand-700">
            <span className="truncate">{c.display_name}</span>
            {c.verification_status === "approved" && <BadgeCheck className="h-4.5 w-4.5 shrink-0 text-brand-600" aria-label="Verified creator" />}
          </Link>
          {c.city && <div className="mt-0.5 flex items-center gap-1 text-[12.5px] capitalize text-muted"><MapPin className="h-3.5 w-3.5" />{c.city}</div>}
        </div>
        {aside}
      </div>
      <p className="mt-3 line-clamp-2 text-[13.5px] text-slate-600">{c.bio}</p>
      <div className="mt-3 flex flex-wrap gap-1.5">
        {c.tags.slice(0, 4).map((t: string) => <Badge key={t} tone="brand" className="capitalize">{t}</Badge>)}
      </div>
      <div className="mt-4 flex-1" />
      <div className="grid grid-cols-3 gap-2 rounded-xl bg-canvas p-3 text-center">
        <div><div className="font-display text-[15px] font-bold tabular">{top ? compact(top.followers) : "—"}</div><div className="text-[11.5px] text-muted">{top ? PLATFORM_LABEL[top.platform] : "Followers"}</div></div>
        <div><div className="font-display text-[15px] font-bold tabular">{c.engagement_rate != null ? `${c.engagement_rate}%` : "—"}</div><div className="text-[11.5px] text-muted">Engagement</div></div>
        <div><div className="font-display text-[15px] font-bold tabular">{c.rate_min ? inr(c.rate_min).replace(/\.00$/, "") : "—"}</div><div className="text-[11.5px] text-muted">From</div></div>
      </div>
      {top && <div className="mt-3 flex items-center justify-between text-[12px] text-muted"><span>Data source</span><ProvenanceBadge value={top.provenance} /></div>}
      {footer && <div className="mt-4">{footer}</div>}
    </Card>
  );
}
