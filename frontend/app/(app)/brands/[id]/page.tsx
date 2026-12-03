"use client";
import { TrustBadge } from "@/components/features/trust-badge";
import { use } from "react";
import Link from "next/link";
import { useQuery } from "@tanstack/react-query";
import { BadgeCheck, CalendarClock, Globe, MapPin, ShieldCheck, Star } from "lucide-react";
import { api } from "@/lib/api";
import { Badge, Card, Skeleton, StatusBadge } from "@/components/ui";
import { Avatar } from "@/components/features/avatar";
import { ExtLink, OwnershipBadge } from "@/components/features/ownership";
import { BRAND_LINK_LABEL } from "@/lib/format";

const KIND: Record<string, string> = { company: "Established company", startup: "Startup", small_business: "Small business / MSME", solo_professional: "Solo professional", ngo: "NGO / non-profit", agency: "Agency" };
const date = (d?: string | null) => (d ? new Date(d).toLocaleDateString("en-IN", { dateStyle: "medium" }) : "—");

export default function BrandView({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params);
  const q = useQuery({ queryKey: ["brand", id], queryFn: () => api<any>(`/brands/${id}`) });
  if (q.isLoading) return <Skeleton className="h-96" />;
  if (q.isError) return <Card className="p-8 text-center text-muted">This brand profile isn&apos;t available.</Card>;
  const b = q.data;
  const approved = b.verification_status === "approved";
  return (
    <div className="space-y-6">
      <Card className="overflow-hidden">
        <div className="h-24 bg-gradient-to-r from-slate-800 via-brand-700 to-brand-500" />
        <div className="-mt-10 flex flex-wrap items-start justify-between gap-4 px-6 pb-6">
          <div className="flex items-start gap-4">
            <Avatar name={b.name} url={b.logo_url} className="h-20 w-20 border-4 border-white p-1 text-[30px] shadow-lg" rounded="rounded-3xl" testid="brand-logo" />
            <div className="pt-11">
              <h1 className="flex items-center gap-2 font-display text-[26px] font-bold">{b.name}{approved && <BadgeCheck className="h-6 w-6 text-brand-600" aria-label="Verified brand" />}</h1>
              <div className="mt-0.5 flex flex-wrap items-center gap-3 text-[13.5px] text-muted">
                <Badge tone="brand">{KIND[b.brand_kind] ?? "Brand"}</Badge>
                {b.city && <span className="flex items-center gap-1 capitalize"><MapPin className="h-4 w-4" />{b.city}</span>}
                {b.founded_year && <span>Since {b.founded_year}</span>}
                {b.website && <ExtLink href={b.website}><Globe className="h-4 w-4" />{b.website.replace(/^https?:\/\//, "")}</ExtLink>}
              </div>
            </div>
          </div>
          <div className="flex items-center gap-3 pt-11">
            <TrustBadge trust={b.trust} />
            {b.rating.count > 0 && <span className="flex items-center gap-1 text-[14px] font-semibold"><Star className="h-4 w-4 fill-amber-400 text-amber-400" />{b.rating.average.toFixed(1)} <span className="font-normal text-muted">({b.rating.count})</span></span>}
            <StatusBadge status={b.verification_status} />
          </div>
        </div>
      </Card>
      <div className="grid gap-6 lg:grid-cols-[1.4fr_1fr]">
        <div className="space-y-6">
          <Card className="p-6">
            <h2 className="font-display text-[18px] font-semibold">About</h2>
            <p className="mt-2 whitespace-pre-line text-[15px] leading-7 text-slate-700">{b.about || "This brand hasn't added a description yet."}</p>
            <div className="mt-5 grid grid-cols-2 gap-4 rounded-2xl bg-canvas p-4 text-center">
              <div><div className="font-display text-[22px] font-bold tabular">{b.open_briefs}</div><div className="text-[12.5px] text-muted">Open briefs</div></div>
              <div><div className="font-display text-[22px] font-bold tabular">{b.completed_deals}</div><div className="text-[12.5px] text-muted">Completed deals</div></div>
            </div>
          </Card>
          <Card className="p-6">
            <h2 className="font-display text-[18px] font-semibold">Official website and pages</h2>
            <p className="mt-1 text-[13px] text-muted">Open these to check the brand yourself.</p>
            <ul className="mt-4 space-y-2.5" data-testid="brand-public-links">
              {b.links.length === 0 && <li className="text-[13.5px] text-muted">No links added yet.</li>}
              {b.links.map((l: any) => (
                <li key={l.id} className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-line p-3">
                  <div className="min-w-0"><div className="text-[12px] text-muted">{BRAND_LINK_LABEL[l.kind] ?? l.kind}</div><ExtLink href={l.url}>{l.url.replace(/^https?:\/\//, "")}</ExtLink></div>
                  <OwnershipBadge value={l.ownership} />
                </li>
              ))}
            </ul>
          </Card>
        </div>
        <Card className="h-fit p-6" data-testid="what-we-verified">
          <div className="flex items-center gap-2"><ShieldCheck className="h-5 w-5 text-emerald-600" /><h2 className="font-display text-[18px] font-semibold">What we verified</h2></div>
          <p className="mt-1 text-[13px] text-muted">Checked by the Amplivoca team from original documents. Documents and numbers stay private.</p>
          {b.verified_items.length === 0 ? (
            <p className="mt-4 rounded-xl bg-amber-50 p-3.5 text-[13.5px] text-amber-900">Verification is still in progress for this brand.</p>
          ) : (
            <ul className="mt-4 space-y-2.5">
              {b.verified_items.map((i: any) => (
                <li key={i.item} className="flex items-start justify-between gap-3 text-[14px]">
                  <span className="flex items-center gap-2"><BadgeCheck className="h-4.5 w-4.5 shrink-0 text-emerald-600" />{i.label}{i.item === "gst" && b.gstin_masked && <span className="font-mono text-[12px] text-muted">{b.gstin_masked}</span>}</span>
                  <span className="shrink-0 text-[12.5px] text-muted">{date(i.reviewed_at)}</span>
                </li>
              ))}
            </ul>
          )}
          {b.verified_at && (
            <div className="mt-5 flex gap-2.5 rounded-xl bg-canvas p-3.5 text-[13px] text-slate-700" data-testid="recheck-dates">
              <CalendarClock className="h-5 w-5 shrink-0 text-brand-600" />
              <span>Verified {date(b.verified_at)} · next check {date(b.next_check_on)}<span className="block text-[12px] text-muted">Every brand is re-checked every 4 months.</span></span>
            </div>
          )}
          <Link href="/#how-we-verify" className="mt-4 inline-block text-[13px] font-semibold text-brand-700 hover:underline">How we verify brands →</Link>
        </Card>
      </div>
    </div>
  );
}
