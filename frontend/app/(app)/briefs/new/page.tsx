"use client";
import { useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { Button, Card, Input, PageHeader, Select, Textarea } from "@/components/ui";
import { ChipPicker, splitList } from "@/components/ui/chips";
import { BRAND_GUIDE, KeywordInput } from "@/components/features/keyword-input";

export default function NewBrief() {
  const router = useRouter();
  const toast = useToast();
  const meta = useQuery({ queryKey: ["meta"], queryFn: () => api<any>("/meta/categories") });
  const [f, setF] = useState({ title: "", objective: "", keywords: [] as string[], platforms: ["instagram"] as string[], cities: "", formats: [] as string[], budget_min: "", budget_max: "", exclusions: "", visibility: "public" });
  const [fromFeedback, setFromFeedback] = useState<any>(null);
  useEffect(() => {
    const cid = new URLSearchParams(window.location.search).get("from_campaign");
    if (!cid) return;
    api<any>(`/growth/brief-draft?campaign=${cid}`).then((d) => { setFromFeedback(d); setF((x) => ({ ...x, title: d.title, objective: d.objective, keywords: d.keywords })); }).catch(() => {});
  }, []);
  const create = useMutation({
    mutationFn: () => api<any>("/briefs", { body: { ...f, cities: splitList(f.cities), budget_min: Math.round(Number(f.budget_min) * 100), budget_max: Math.round(Number(f.budget_max) * 100) } }),
    onSuccess: (b) => { toast("ok", "Brief published"); router.push(`/briefs/${b.id}`); },
    onError: (e) => toast("err", (e as ApiError).message),
  });
  return (
    <div>
      <PageHeader title="New brief" subtitle="Be specific — clear briefs get better matches and fewer disputes." />
      {fromFeedback && (
        <Card className="mb-4 max-w-3xl border-emerald-200 bg-emerald-50/60 p-4 text-[13px]" data-testid="from-feedback">
          <div className="font-semibold text-emerald-900">Drafted from {fromFeedback.responses} checked customer answers</div>
          <div className="mt-1 text-emerald-900">Liked: {fromFeedback.liked.map((t: any) => `${t.theme} (${t.mentions})`).join(", ") || "—"}</div>
          {fromFeedback.concerns.length > 0 && <div className="text-emerald-900">Concerns: {fromFeedback.concerns.map((t: any) => `${t.theme} (${t.mentions})`).join(", ")}</div>}
          <div className="mt-1 text-[12px] text-emerald-800">Edit anything below before publishing.</div>
        </Card>
      )}
      <Card className="max-w-3xl space-y-6 p-6">
        <Input label="Title" name="title" placeholder="Launch reels for our Telugu learning app" value={f.title} onChange={(e) => setF({ ...f, title: e.target.value })} />
        <Textarea label="Objective and product" name="objective" placeholder="What should happen, for whom, and why it matters." value={f.objective} onChange={(e) => setF({ ...f, objective: e.target.value })} />
        <KeywordInput label="Keywords" value={f.keywords} onChange={(keywords) => setF({ ...f, keywords })} guide={BRAND_GUIDE} max={10} testid="brief-keywords" />
        <div className="grid gap-4 sm:grid-cols-2">
          <Input label="Target cities" name="cities" placeholder="hyderabad, vijayawada (leave empty for any)" value={f.cities} onChange={(e) => setF({ ...f, cities: e.target.value })} />
        </div>
        <div><div className="mb-2 text-[13px] font-medium text-slate-700">Platforms</div><ChipPicker options={meta.data?.platforms?.filter((p: string) => p !== "other") ?? []} value={f.platforms} onChange={(platforms) => setF({ ...f, platforms })} testid="platform-picker" /></div>
        <div><div className="mb-2 text-[13px] font-medium text-slate-700">Formats</div><ChipPicker options={meta.data?.formats ?? []} value={f.formats} onChange={(formats) => setF({ ...f, formats })} testid="format-picker" /></div>
        <div className="grid gap-4 sm:grid-cols-2">
          <Input label="Budget from (₹)" name="budget_min" inputMode="numeric" value={f.budget_min} onChange={(e) => setF({ ...f, budget_min: e.target.value })} />
          <Input label="Budget up to (₹)" name="budget_max" inputMode="numeric" value={f.budget_max} onChange={(e) => setF({ ...f, budget_max: e.target.value })} />
        </div>
        <Input label="Exclusions" name="exclusions" placeholder="e.g. no competitor brands in the last 3 months" value={f.exclusions} onChange={(e) => setF({ ...f, exclusions: e.target.value })} />
        <Select label="Visibility" name="visibility" value={f.visibility} onChange={(e) => setF({ ...f, visibility: e.target.value })} options={[{ value: "public", label: "Public — creators can discover it" }, { value: "private", label: "Private — invite only" }]} />
        <div className="flex justify-end gap-2"><Button variant="secondary" onClick={() => router.back()}>Cancel</Button><Button onClick={() => create.mutate()} loading={create.isPending}>Publish brief</Button></div>
      </Card>
    </div>
  );
}
