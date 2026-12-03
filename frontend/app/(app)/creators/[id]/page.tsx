"use client";
import { TrustBadge } from "@/components/features/trust-badge";
import { SaveToShortlist } from "@/components/features/shortlist";
import { RateGuide } from "@/components/features/portfolio";
import { use } from "react";
import { Avatar } from "@/components/features/avatar";
import { ExtLink, OwnershipBadge } from "@/components/features/ownership";
import { useQuery } from "@tanstack/react-query";
import { BadgeCheck, MapPin, Star } from "lucide-react";
import { api } from "@/lib/api";
import { Badge, Card, inr, ProvenanceBadge, Skeleton, StatusBadge } from "@/components/ui";
import { compact, PLATFORM_LABEL } from "@/lib/format";
import { InviteToBrief } from "@/components/features/invite-to-brief";

export default function CreatorView({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params);
  const q = useQuery({ queryKey: ["creator", id], queryFn: () => api<any>(`/creators/${id}`) });
  const rep = useQuery({ queryKey: ["rep", id], queryFn: () => api<any>(`/profiles/${id}/reputation`) });
  if (q.isLoading) return <Skeleton className="h-96" />;
  const c = q.data;
  return (
    <div className="space-y-6">
      <Card className="overflow-hidden">
        <div className="h-28 bg-gradient-to-r from-brand-700 via-brand-500 to-coral-400" />
        <div className="-mt-10 flex flex-wrap items-end justify-between gap-4 px-6 pb-6">
          <div className="flex items-start gap-4">
            <Avatar name={c.display_name} url={c.avatar_url} className="h-20 w-20 border-4 border-white text-[30px] shadow-lg" rounded="rounded-3xl" testid="profile-avatar" />
            <div className="pt-11">
              <h1 className="flex items-center gap-2 font-display text-[26px] font-bold">{c.display_name}{c.verification_status === "approved" && <BadgeCheck className="h-6 w-6 text-brand-600" />}</h1>
              <div className="flex items-center gap-3 text-[13.5px] capitalize text-muted">{c.city && <span className="flex items-center gap-1"><MapPin className="h-4 w-4" />{c.city}{c.state && `, ${c.state}`}</span>}<span>{c.languages.join(" · ")}</span></div>
            </div>
          </div>
          <div className="flex items-center gap-3">
            <TrustBadge trust={c.trust} />
            {c.rating.count > 0 && <span className="flex items-center gap-1 text-[14px] font-semibold"><Star className="h-4 w-4 fill-amber-400 text-amber-400" />{c.rating.average.toFixed(1)} <span className="font-normal text-muted">({c.rating.count})</span></span>}
            <StatusBadge status={c.verification_status} />
            <SaveToShortlist creatorProfile={c.profile_id ?? id} />
            <InviteToBrief creatorProfile={c.profile_id ?? id} creatorName={c.display_name} />
          </div>
        </div>
      </Card>
      <div className="grid gap-6 lg:grid-cols-[1.5fr_1fr]">
        <Card className="p-6">
          <h2 className="font-display text-[18px] font-semibold">About</h2>
          <p className="mt-2 text-[15px] leading-7 text-slate-700">{c.bio}</p>
          <div className="mt-4 flex flex-wrap gap-2">{c.tags.map((t: string) => <Badge key={t} tone="brand">{t}</Badge>)}</div>
          <h3 className="mt-6 text-[13px] font-semibold uppercase tracking-wider text-muted">Formats</h3>
          <div className="mt-2 flex flex-wrap gap-2">{c.formats.map((t: string) => <Badge key={t} className="capitalize">{t.replace("_", " ")}</Badge>)}</div>
          <div className="mt-6 grid grid-cols-2 gap-4 rounded-2xl bg-canvas p-4">
            <div><div className="text-[12.5px] text-muted">Indicative rate</div><div className="font-display text-[18px] font-bold tabular">{c.rate_min ? `${inr(c.rate_min)} – ${inr(c.rate_max)}` : "On request"}</div></div>
            <div><div className="text-[12.5px] text-muted">Engagement (self-declared)</div><div className="font-display text-[18px] font-bold tabular">{c.engagement_rate != null ? `${c.engagement_rate}%` : "—"}</div></div>
          </div>
        </Card>
        <div className="space-y-6">
        <RateGuide profileId={id} />
        {rep.data && (
          <Card className="p-6" data-testid="reputation">
            <h2 className="font-display text-[18px] font-semibold">Track record</h2>
            <div className="mt-4 grid grid-cols-3 gap-3 text-center">
              <div className="rounded-xl bg-canvas p-3"><div className="font-display text-[20px] font-bold tabular">{rep.data.rating.average ?? "—"}</div><div className="text-[11.5px] text-muted">Avg rating ({rep.data.rating.count})</div></div>
              <div className="rounded-xl bg-canvas p-3"><div className="font-display text-[20px] font-bold tabular">{rep.data.deals.completed}</div><div className="text-[11.5px] text-muted">Completed deals</div></div>
              <div className="rounded-xl bg-canvas p-3"><div className="font-display text-[20px] font-bold tabular">{rep.data.completion_rate != null ? `${rep.data.completion_rate}%` : "—"}</div><div className="text-[11.5px] text-muted">Completion rate</div></div>
            </div>
            {rep.data.recent.map((r: any, i: number) => <blockquote key={i} className="mt-3 rounded-xl border-l-4 border-amber-300 bg-amber-50/40 px-3 py-2 text-[13.5px] text-slate-700">&ldquo;{r.comment}&rdquo; <span className="text-muted">— {r.score}/5</span></blockquote>)}
          </Card>
        )}
        <Card className="h-fit p-6">
          <h2 className="font-display text-[18px] font-semibold">Platforms</h2>
          <ul className="mt-4 space-y-3">
            {c.socials.map((s: any) => (
              <li key={s.id} className="rounded-xl border border-line p-3.5">
                <div className="flex flex-wrap items-center justify-between gap-2"><ExtLink href={s.url} className="inline-flex items-center gap-1 text-[14px] font-semibold hover:text-brand-700">{PLATFORM_LABEL[s.platform] ?? s.platform} · @{s.handle}</ExtLink><span className="flex gap-1.5"><OwnershipBadge value={s.ownership} /><ProvenanceBadge value={s.provenance} /></span></div>
                <div className="mt-1 text-[12.5px] text-muted"><span className="tabular">{compact(s.followers)}</span> followers · <span className="capitalize">{s.band}</span> · checked {new Date(s.checked_at).toLocaleDateString("en-IN", { dateStyle: "medium" })}</div>
              </li>
            ))}
          </ul>
        </Card>
        </div>
      </div>
    </div>
  );
}
