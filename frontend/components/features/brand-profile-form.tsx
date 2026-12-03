"use client";
import { useEffect, useState } from "react";
import Link from "next/link";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { ExternalLink } from "lucide-react";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { Button, Card, Input, Textarea } from "@/components/ui";

/** Public-facing brand details. Editable any time; they don't change the legal verification. */
export function BrandProfileForm({ profileId, initial }: { profileId: string; initial: any }) {
  const qc = useQueryClient();
  const toast = useToast();
  const [f, setF] = useState({ about: "", website: "", city: "", founded_year: "", contact_email: "" });
  useEffect(() => {
    if (initial) setF({ about: initial.about ?? "", website: initial.website ?? "", city: initial.city ?? "", founded_year: initial.founded_year ? String(initial.founded_year) : "", contact_email: initial.contact_email ?? "" });
  }, [initial]);
  const save = useMutation({
    mutationFn: () => api("/organisations/mine/profile", { method: "PUT", body: { ...f, founded_year: f.founded_year ? Number(f.founded_year) : null } }),
    onSuccess: () => { toast("ok", "Brand profile saved"); qc.invalidateQueries({ queryKey: ["org"] }); },
    onError: (e) => toast("err", (e as ApiError).message),
  });
  return (
    <Card className="space-y-4 p-6" data-testid="brand-profile-form">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div><h2 className="font-display text-[18px] font-semibold">Brand profile</h2><p className="mt-1 text-[13.5px] text-muted">What creators see when they check you out. Be specific about what you make or offer.</p></div>
        <Link href={`/brands/${profileId}`} className="inline-flex items-center gap-1 text-[13.5px] font-semibold text-brand-700 hover:underline">View public profile <ExternalLink className="h-3.5 w-3.5" /></Link>
      </div>
      <Textarea label="About your products or services" name="about" rows={4} placeholder="e.g. We make baked millet snacks for students and office-goers, sold in 40 stores across Hyderabad and online." value={f.about} onChange={(e) => setF({ ...f, about: e.target.value })} />
      <div className="grid gap-4 sm:grid-cols-2">
        <Input label="Website" name="website" placeholder="https://" value={f.website} onChange={(e) => setF({ ...f, website: e.target.value })} />
        <Input label="Contact email" name="contact_email" placeholder="Any email you check — Gmail is fine" value={f.contact_email} onChange={(e) => setF({ ...f, contact_email: e.target.value })} />
        <Input label="City" name="brand_city" value={f.city} onChange={(e) => setF({ ...f, city: e.target.value })} />
        <Input label="Year founded" name="founded_year" inputMode="numeric" value={f.founded_year} onChange={(e) => setF({ ...f, founded_year: e.target.value })} />
      </div>
      <div className="flex justify-end"><Button onClick={() => save.mutate()} loading={save.isPending}>Save brand profile</Button></div>
    </Card>
  );
}
