"use client";
import { use, useEffect, useState } from "react";
import Link from "next/link";
import { BadgeCheck, ExternalLink, MapPin, ShieldCheck, Star } from "lucide-react";
import { API_BASE } from "@/lib/api";
import { Logo } from "@/components/brand";
import { Avatar } from "@/components/features/avatar";
import { Badge, Card } from "@/components/ui";
import { compact, PLATFORM_LABEL } from "@/lib/format";

/** T39: public creator portfolio — no sign-in needed; only what the creator chose to share. */
export default function PublicPortfolio({ params }: { params: Promise<{ slug: string }> }) {
  const { slug } = use(params);
  const [d, setD] = useState<any>(undefined);
  useEffect(() => { fetch(`${API_BASE}/public/creators/${slug}`).then((r) => (r.ok ? r.json() : null)).then(setD).catch(() => setD(null)); }, [slug]);
  if (d === undefined) return <div className="p-10 text-center text-muted">Loading…</div>;
  if (d === null) return <div className="mx-auto max-w-md p-10 text-center"><Logo className="mx-auto" /><p className="mt-6 text-[15px]">This portfolio is not available.</p></div>;
  return (
    <div className="min-h-screen bg-canvas">
      <div className="mx-auto max-w-3xl px-5 py-8" data-testid="public-portfolio">
        <div className="mb-6 flex items-center justify-between"><Logo /><Link href="/" className="text-[13px] font-medium text-brand-700">What is Amplivoca?</Link></div>
        <Card className="overflow-hidden">
          <div className="h-24 bg-gradient-to-r from-brand-700 via-brand-500 to-coral-400" />
          <div className="-mt-10 px-6 pb-6">
            <Avatar name={d.display_name} url={d.avatar_url} className="h-20 w-20 border-4 border-white text-[30px] shadow-lg" rounded="rounded-3xl" />
            <h1 className="mt-3 flex items-center gap-2 font-display text-[26px] font-bold">{d.display_name}{d.verified && <BadgeCheck className="h-6 w-6 text-brand-600" aria-label="Verified" />}</h1>
            <div className="flex flex-wrap items-center gap-3 text-[13.5px] capitalize text-muted">{d.city && <span className="flex items-center gap-1"><MapPin className="h-4 w-4" />{d.city}{d.state && `, ${d.state}`}</span>}<span>{d.languages.join(" · ")}</span></div>
            <div className="mt-3 flex flex-wrap gap-2 text-[12.5px]">
              <span className="flex items-center gap-1 rounded-full bg-brand-50 px-2.5 py-1 font-semibold text-brand-700"><ShieldCheck className="h-3.5 w-3.5" />Trust {d.trust.score} · {d.trust.level}</span>
              {d.rating.count > 0 && <span className="flex items-center gap-1 rounded-full bg-amber-50 px-2.5 py-1 font-semibold text-amber-800"><Star className="h-3.5 w-3.5 fill-amber-400 text-amber-400" />{d.rating.average} ({d.rating.count})</span>}
              <span className="rounded-full bg-slate-100 px-2.5 py-1 font-semibold text-slate-700">{d.completed_deals} completed deal{d.completed_deals === 1 ? "" : "s"}</span>
            </div>
            <p className="mt-4 text-[15px] leading-7 text-slate-700">{d.bio}</p>
            <div className="mt-3 flex flex-wrap gap-2">{d.tags.map((t: string) => <Badge key={t} tone="brand">{t}</Badge>)}</div>
          </div>
        </Card>
        <Card className="mt-5 p-6">
          <h2 className="font-display text-[17px] font-semibold">Accounts</h2>
          <ul className="mt-3 space-y-2">
            {d.socials.map((s: any) => (
              <li key={s.url} className="flex items-center justify-between gap-2 text-[14px]">
                <a href={s.url} target="_blank" rel="noopener noreferrer" className="flex items-center gap-1 font-medium text-brand-700">{PLATFORM_LABEL[s.platform] ?? s.platform} · @{s.handle}<ExternalLink className="h-3.5 w-3.5" /></a>
                <span className="flex items-center gap-2"><span className="tabular">{compact(s.followers)}</span>{s.owner_verified && <Badge tone="green">Owner verified</Badge>}</span>
              </li>
            ))}
          </ul>
          <p className="mt-2 text-[11.5px] text-muted">Owner verified means the creator proved they control the account. Follower counts are self-declared.</p>
        </Card>
        {d.featured.length > 0 && (
          <Card className="mt-5 p-6" data-testid="featured-posts">
            <h2 className="font-display text-[17px] font-semibold">Featured sponsored work</h2>
            <ul className="mt-3 space-y-2">
              {d.featured.map((p: any) => <li key={p.url} className="flex flex-wrap items-center justify-between gap-2 text-[14px]"><a href={p.url} target="_blank" rel="noopener noreferrer" className="flex items-center gap-1 text-brand-700">With {p.brand}<ExternalLink className="h-3.5 w-3.5" /></a><span className="flex items-center gap-2 text-[12.5px] text-muted">{p.posted_on}{p.kept_up && <Badge tone="green">Stayed up as agreed</Badge>}</span></li>)}
            </ul>
          </Card>
        )}
        <p className="mt-6 text-center text-[12.5px] text-muted">Brands: hire {d.display_name.split(" ")[0]} safely on Amplivoca — payments are held until you approve the work.</p>
      </div>
    </div>
  );
}
