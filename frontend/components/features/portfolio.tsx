"use client";
import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Copy, Globe, IndianRupee } from "lucide-react";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { Badge, Button, Card, cx, inr } from "@/components/ui";

const FMT = (f: string) => f.replace("_", " ");

/** T39: indicative rate ranges for a creator, and where their own rate sits. */
export function RateGuide({ profileId, self = false }: { profileId?: string; self?: boolean }) {
  const q = useQuery({ queryKey: ["rates", profileId ?? "me"], queryFn: () => api<any>(`/rates/suggest${profileId ? `?profile=${profileId}` : ""}`) });
  const r = q.data;
  if (!r || !r.band) return null;
  const pos: Record<string, string> = { below: "below the usual range — you may be under-charging", within: "within the usual range", above: "above the usual range — explain what makes your content worth it" };
  return (
    <Card className="p-5" data-testid="rate-guide">
      <h3 className="flex items-center gap-2 font-display text-[16px] font-semibold"><IndianRupee className="h-4 w-4 text-brand-600" />{self ? "Rate guide for you" : "Typical rates for this creator size"}</h3>
      <p className="mt-0.5 text-[12.5px] text-muted"><span className="capitalize">{r.band}</span> creator · {r.followers.toLocaleString("en-IN")} followers on {r.platform}{r.engagement_rate != null && ` · ${r.engagement_rate}% engagement`}</p>
      <ul className="mt-3 space-y-1.5 text-[13.5px]">
        {r.ranges.map((x: any) => <li key={x.format} className="flex justify-between"><span className="capitalize text-slate-700">Per {FMT(x.format)}</span><span className="font-semibold tabular">{inr(x.low)} – {inr(x.high)}</span></li>)}
      </ul>
      {self && r.your_rate && <p className={cx("mt-3 rounded-lg px-3 py-2 text-[12.5px]", r.your_rate.position === "within" ? "bg-emerald-50 text-emerald-900" : "bg-amber-50 text-amber-900")} data-testid="rate-position">Your rate ({inr(r.your_rate.midpoint)} midpoint) is {pos[r.your_rate.position]}.</p>}
      {r.on_platform.median_deal != null && <p className="mt-2 text-[12.5px] text-slate-700">On Amplivoca, completed deals with {r.band} creators have a median of <span className="font-semibold">{inr(r.on_platform.median_deal)}</span> ({r.on_platform.completed_deals} deals).</p>}
      <p className="mt-2 text-[11.5px] text-muted">{r.note}</p>
    </Card>
  );
}

/** T39: creator turns on a public portfolio link and picks which live posts to show. */
export function PortfolioShare() {
  const qc = useQueryClient();
  const toast = useToast();
  const q = useQuery({ queryKey: ["my-posts"], queryFn: () => api<any>("/creators/me/posts") });
  const [slug, setSlug] = useState("");
  useEffect(() => { if (q.data?.share.slug) setSlug(q.data.share.slug); }, [q.data?.share.slug]);
  const err = (e: unknown) => toast("err", (e as ApiError).message);
  const share = useMutation({ mutationFn: (enabled: boolean) => api<any>("/creators/me/share", { method: "PUT", body: { enabled, slug: slug || null } }), onSuccess: (r) => { qc.invalidateQueries({ queryKey: ["my-posts"] }); toast("ok", r.enabled ? "Your portfolio link is live" : "Portfolio link turned off"); }, onError: err });
  const feature = useMutation({ mutationFn: (ids: string[]) => api("/creators/me/featured", { method: "PUT", body: { post_ids: ids } }), onSuccess: () => qc.invalidateQueries({ queryKey: ["my-posts"] }), onError: err });
  if (!q.data) return null;
  const d = q.data;
  const url = d.share.path ? `${window.location.origin}${d.share.path}` : null;
  const featured = d.items.filter((p: any) => p.featured).map((p: any) => p.id);
  return (
    <Card className="p-5" data-testid="portfolio-share">
      <h3 className="flex items-center gap-2 font-display text-[16px] font-semibold"><Globe className="h-4 w-4 text-brand-600" />Public portfolio</h3>
      <p className="mt-0.5 text-[12.5px] text-muted">A page you can put in your bio or send to brands: verified accounts, trust score, ratings and your best sponsored posts. No phone or email is shown.</p>
      <div className="mt-3 flex items-center gap-1 text-[13px]"><span className="text-muted">amplivoca…/p/</span><input aria-label="Portfolio link name" value={slug} onChange={(e) => setSlug(e.target.value.toLowerCase())} placeholder="your-name" className="h-8 flex-1 rounded-lg border border-line px-2" /></div>
      <div className="mt-3 flex flex-wrap items-center gap-2">
        {d.share.enabled ? <><Badge tone="green">Live</Badge><Button size="sm" variant="ghost" onClick={() => share.mutate(false)}>Turn off</Button>{url && <Button size="sm" variant="secondary" onClick={() => { navigator.clipboard?.writeText(url); toast("ok", "Link copied"); }}><Copy className="h-4 w-4" />Copy link</Button>}</> : <Button size="sm" onClick={() => share.mutate(true)} loading={share.isPending}>Turn on my portfolio link</Button>}
        {d.share.enabled && url && <a href={d.share.path} target="_blank" rel="noreferrer" className="text-[13px] font-medium text-brand-700" data-testid="portfolio-link">Open</a>}
      </div>
      {d.items.length > 0 && (
        <div className="mt-4">
          <div className="text-[12.5px] font-semibold text-slate-700">Feature up to 6 posts</div>
          <ul className="mt-1.5 space-y-1">
            {d.items.map((p: any) => (
              <li key={p.id} className="flex items-center gap-2 text-[13px]">
                <input type="checkbox" aria-label={`Feature ${p.url}`} disabled={p.status === "taken_down"} checked={p.featured} onChange={(e) => feature.mutate(e.target.checked ? [...featured, p.id] : featured.filter((x: string) => x !== p.id))} />
                <span className="truncate">{p.brand} · {p.posted_on}</span>{p.status === "kept_up" && <Badge tone="green">Stayed up</Badge>}
              </li>
            ))}
          </ul>
        </div>
      )}
    </Card>
  );
}
