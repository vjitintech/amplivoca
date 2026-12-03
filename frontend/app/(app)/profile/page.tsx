"use client";
import { KeywordInput, CREATOR_GUIDE } from "@/components/features/keyword-input";
import { PortfolioShare, RateGuide } from "@/components/features/portfolio";
import { ImageUpload } from "@/components/features/image-upload";
import { ExtLink, OwnershipBadge, VerifyOwnership } from "@/components/features/ownership";
import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Plus } from "lucide-react";
import { useSession, useToast } from "@/components/providers";
import { activeProfile, api, ApiError, getSession, setSession } from "@/lib/api";
import { Badge, Button, Card, EmptyState, Input, PageHeader, ProvenanceBadge, Select, Skeleton, Textarea, StatusBadge } from "@/components/ui";
import { ChipPicker, splitList } from "@/components/ui/chips";
import { compact, PLATFORM_LABEL } from "@/lib/format";

type Meta = { categories: string[]; platforms: string[]; formats: string[] };

export default function ProfilePage() {
  const { session } = useSession();
  const role = activeProfile(session)?.role;
  if (role === "creator") return <CreatorProfile />;
  if (role === "lead") return <LeadProfile />;
  if (role === "participant") return <ParticipantProfile />;
  return <EmptyState title="No profile for this role" body="Switch to a creator, lead or participant role to edit a profile." />;
}

function CreatorProfile() {
  const { session } = useSession();
  const qc = useQueryClient();
  const toast = useToast();
  const meta = useQuery({ queryKey: ["meta"], queryFn: () => api<Meta>("/meta/categories") });
  const me = useQuery({ queryKey: ["creator-me"], queryFn: () => api<any>("/creators/me") });
  const [f, setF] = useState({ bio: "", tags: [] as string[], languages: "", city: "", state: "", formats: [] as string[], rate_min: "", rate_max: "", engagement_rate: "", available: true });

  useEffect(() => {
    const d = me.data;
    if (d && d.exists !== false) {
      setF({ bio: d.bio, tags: d.tags, languages: d.languages.join(", "), city: d.city ?? "", state: d.state ?? "", formats: d.formats, rate_min: d.rate_min ? String(d.rate_min / 100) : "", rate_max: d.rate_max ? String(d.rate_max / 100) : "", engagement_rate: d.engagement_rate ? String(d.engagement_rate) : "", available: d.available });
    }
  }, [me.data]);

  const save = useMutation({
    mutationFn: () =>
      api("/creators/me", {
        method: "PUT",
        body: { bio: f.bio, tags: f.tags, languages: splitList(f.languages), city: f.city, state: f.state, formats: f.formats, available: f.available, rate_min: f.rate_min ? Math.round(Number(f.rate_min) * 100) : null, rate_max: f.rate_max ? Math.round(Number(f.rate_max) * 100) : null, engagement_rate: f.engagement_rate ? Number(f.engagement_rate) : null },
      }),
    onSuccess: () => { toast("ok", "Profile saved"); qc.invalidateQueries({ queryKey: ["creator-me"] }); },
    onError: (e) => toast("err", (e as ApiError).message),
  });


  if (me.isLoading || meta.isLoading) return <div className="space-y-4"><Skeleton className="h-10 w-64" /><Skeleton className="h-96" /></div>;
  const exists = me.data && me.data.exists !== false;

  return (
    <div>
      <PageHeader title="Creator profile" subtitle="Describe your influence in your own words. Brands see what's verified and what's self-declared." actions={exists ? <><StatusBadge status={me.data.verification_status} /><RequestReview /></> : undefined} />
      <div className="grid gap-6 lg:grid-cols-[1.35fr_1fr]">
        <Card className="space-y-6 p-6">
          <ImageUpload kind="avatar" name={session?.account.display_name ?? "You"} url={session?.account.avatar_url} label="Profile photo" hint="A clear photo of your face builds trust — brands see it on your card and profile." onDone={(url) => { const s = getSession(); if (s) setSession({ ...s, account: { ...s.account, avatar_url: url } }); }} />
          <div>
            <Textarea label="About you and your content" name="bio" rows={4} placeholder="e.g. I review budget smartphones and teach coding basics in Telugu for college students in Hyderabad." value={f.bio} onChange={(e) => setF({ ...f, bio: e.target.value })} />
          </div>
          <KeywordInput label="Your niche keywords" value={f.tags} onChange={(tags) => setF({ ...f, tags })} guide={CREATOR_GUIDE} testid="tag-picker" />
          <div>
            <div className="mb-2 text-[13px] font-medium text-slate-700">Content formats</div>
            <ChipPicker options={meta.data!.formats} value={f.formats} onChange={(formats) => setF({ ...f, formats })} />
          </div>
          <div className="grid gap-4 sm:grid-cols-3">
            <Input label="City" name="city" value={f.city} onChange={(e) => setF({ ...f, city: e.target.value })} />
            <Input label="State" name="state" value={f.state} onChange={(e) => setF({ ...f, state: e.target.value })} />
            <Input label="Languages" name="languages" placeholder="telugu, english" value={f.languages} onChange={(e) => setF({ ...f, languages: e.target.value })} />
          </div>
          <div className="grid gap-4 sm:grid-cols-3">
            <Input label="Rate from (₹)" name="rate_min" inputMode="numeric" value={f.rate_min} onChange={(e) => setF({ ...f, rate_min: e.target.value })} />
            <Input label="Rate up to (₹)" name="rate_max" inputMode="numeric" value={f.rate_max} onChange={(e) => setF({ ...f, rate_max: e.target.value })} />
            <Input label="Engagement rate (%)" name="engagement_rate" inputMode="decimal" value={f.engagement_rate} onChange={(e) => setF({ ...f, engagement_rate: e.target.value })} hint="Self-declared until verified" />
          </div>
          <label className="flex items-center gap-3 text-[14px]"><input type="checkbox" className="h-4 w-4 accent-brand-600" checked={f.available} onChange={(e) => setF({ ...f, available: e.target.checked })} /> Available for new collaborations</label>
          <div className="flex justify-end"><Button onClick={() => save.mutate()} loading={save.isPending}>Save profile</Button></div>
        </Card>
        <div className="space-y-6">
          <Socials exists={!!exists} socials={me.data?.socials ?? []} platforms={meta.data!.platforms} />
          {exists && <RateGuide self />}
          {exists && <PortfolioShare />}
        </div>
      </div>
    </div>
  );
}

function Socials({ exists, socials, platforms }: { exists: boolean; socials: any[]; platforms: string[] }) {
  const qc = useQueryClient();
  const toast = useToast();
  const [s, setS] = useState({ platform: "instagram", handle: "", url: "", followers: "" });
  const add = useMutation({
    mutationFn: () => api("/creators/me/socials", { body: { ...s, followers: Number(s.followers) } }),
    onSuccess: () => { toast("ok", "Social account added"); setS({ platform: "instagram", handle: "", url: "", followers: "" }); qc.invalidateQueries({ queryKey: ["creator-me"] }); },
    onError: (e) => toast("err", (e as ApiError).message),
  });
  return (
    <Card className="h-fit p-6">
      <h2 className="font-display text-[18px] font-semibold">Social accounts</h2>
      <p className="mt-1 text-[13.5px] text-muted">Follower counts are kept per platform — never added together. Verify each account so brands can trust it&apos;s really you.</p>
      <ul className="mt-4 space-y-3" data-testid="socials">
        {socials.length === 0 && <li className="rounded-xl bg-canvas p-4 text-[13.5px] text-muted">No accounts yet.</li>}
        {socials.map((x) => (
          <li key={x.id} className="rounded-xl border border-line p-3.5">
            <div className="flex items-start justify-between gap-3">
              <div className="min-w-0">
                <div className="text-[14px] font-semibold"><ExtLink href={x.url} className="inline-flex items-center gap-1 hover:text-brand-700">{PLATFORM_LABEL[x.platform] ?? x.platform} · @{x.handle}</ExtLink></div>
                <div className="mt-0.5 flex items-center gap-2 text-[12.5px] text-muted"><span className="tabular">{compact(x.followers)} followers</span><Badge tone="brand" className="capitalize">{x.band}</Badge><ProvenanceBadge value={x.provenance} /></div>
              </div>
              <OwnershipBadge value={x.ownership} />
            </div>
            <VerifyOwnership base="/creators/me/socials" id={x.id} ownership={x.ownership} code={x.verify_code} invalidate={["creator-me"]} />
          </li>
        ))}
      </ul>
      <div className="mt-5 space-y-3 border-t border-line pt-5">
        <Select label="Platform" name="platform" value={s.platform} onChange={(e) => setS({ ...s, platform: e.target.value })} options={platforms.map((p) => ({ value: p, label: PLATFORM_LABEL[p] }))} />
        <div className="grid grid-cols-2 gap-3">
          <Input label="Handle" name="handle" placeholder="@yourname" value={s.handle} onChange={(e) => setS({ ...s, handle: e.target.value })} />
          <Input label="Followers" name="followers" inputMode="numeric" value={s.followers} onChange={(e) => setS({ ...s, followers: e.target.value })} />
        </div>
        <Input label="Profile URL" name="url" placeholder="https://" value={s.url} onChange={(e) => setS({ ...s, url: e.target.value })} />
        <Button variant="secondary" className="w-full" onClick={() => add.mutate()} loading={add.isPending} disabled={!exists || !s.handle || !s.url || !s.followers}><Plus className="h-4 w-4" /> Add account</Button>
        {!exists && <p className="text-[12.5px] text-muted">Save your profile first.</p>}
      </div>
    </Card>
  );
}

function LeadProfile() {
  const toast = useToast();
  const qc = useQueryClient();
  const me = useQuery({ queryKey: ["lead-me"], queryFn: () => api<any>("/leads/me") });
  const [f, setF] = useState({ lead_type: "individual", coverage: "", capacity: "50", experience: "" });
  useEffect(() => {
    if (me.data?.exists) setF({ lead_type: me.data.lead_type, coverage: me.data.coverage.join(", "), capacity: String(me.data.capacity), experience: me.data.experience });
  }, [me.data]);
  const save = useMutation({
    mutationFn: () => api("/leads/me", { method: "PUT", body: { ...f, coverage: splitList(f.coverage), capacity: Number(f.capacity) } }),
    onSuccess: () => { toast("ok", "Lead profile saved"); qc.invalidateQueries({ queryKey: ["lead-me"] }); },
    onError: (e) => toast("err", (e as ApiError).message),
  });
  return (
    <div>
      <PageHeader title="Lead profile" subtitle="Tell campaign owners who you are, where you operate and how many people you can recruit." actions={me.data?.exists ? <RequestReview /> : undefined} />
      <Card className="max-w-2xl space-y-5 p-6">
        <Select label="Lead type" name="lead_type" value={f.lead_type} onChange={(e) => setF({ ...f, lead_type: e.target.value })} options={[{ value: "individual", label: "Individual" }, { value: "group", label: "Group or community" }, { value: "agency", label: "Professional agency" }]} />
        <Input label="Cities you can cover" name="coverage" placeholder="hyderabad, vijayawada" value={f.coverage} onChange={(e) => setF({ ...f, coverage: e.target.value })} />
        <Input label="Participants you can recruit per campaign" name="capacity" inputMode="numeric" value={f.capacity} onChange={(e) => setF({ ...f, capacity: e.target.value })} />
        <Textarea label="Relevant experience" name="experience" value={f.experience} onChange={(e) => setF({ ...f, experience: e.target.value })} />
        <div className="flex justify-end"><Button onClick={() => save.mutate()} loading={save.isPending}>Save lead profile</Button></div>
      </Card>
    </div>
  );
}

function ParticipantProfile() {
  const toast = useToast();
  const qc = useQueryClient();
  const me = useQuery({ queryKey: ["part-me"], queryFn: () => api<any>("/participants/me") });
  const [f, setF] = useState({ city: "", languages: "", devices: "" });
  useEffect(() => {
    if (me.data?.exists) setF({ city: me.data.city, languages: me.data.languages.join(", "), devices: me.data.devices.join(", ") });
  }, [me.data]);
  const save = useMutation({
    mutationFn: () => api("/participants/me", { method: "PUT", body: { city: f.city, languages: splitList(f.languages), devices: splitList(f.devices), is_adult: true } }),
    onSuccess: () => { toast("ok", "Details saved"); qc.invalidateQueries({ queryKey: ["part-me"] }); },
    onError: (e) => toast("err", (e as ApiError).message),
  });
  return (
    <div>
      <PageHeader title="My details" subtitle="Used only to match you with suitable tasks. Your phone number is never shown to businesses." />
      <Card className="max-w-2xl space-y-5 p-6">
        <Input label="City" name="city" value={f.city} onChange={(e) => setF({ ...f, city: e.target.value })} />
        <Input label="Languages" name="languages" placeholder="telugu, hindi, english" value={f.languages} onChange={(e) => setF({ ...f, languages: e.target.value })} />
        <Input label="Devices" name="devices" placeholder="android, iphone, laptop" value={f.devices} onChange={(e) => setF({ ...f, devices: e.target.value })} />
        <div className="flex justify-end"><Button onClick={() => save.mutate()} loading={save.isPending}>Save details</Button></div>
      </Card>
    </div>
  );
}

function RequestReview() {
  const toast = useToast();
  const m = useMutation({
    mutationFn: () => api("/verification/request", { body: {} }),
    onSuccess: () => toast("ok", "Verification requested — we'll review your profile shortly."),
    onError: (e) => toast("err", (e as ApiError).message),
  });
  return <Button size="sm" variant="secondary" onClick={() => m.mutate()} loading={m.isPending}>Request verification</Button>;
}
