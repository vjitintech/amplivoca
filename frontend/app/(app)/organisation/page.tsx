"use client";
import { useEffect, useState } from "react";
import { ImageUpload } from "@/components/features/image-upload";
import { BrandLinks } from "@/components/features/brand-links";
import { BrandProfileForm } from "@/components/features/brand-profile-form";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AlertTriangle, Building2, CheckCircle2, Clock, Lock } from "lucide-react";
import { useToast, useSession } from "@/components/providers";
import { api, ApiError, activeProfile } from "@/lib/api";
import { Button, Card, Input, PageHeader, Select, Skeleton, StatusBadge } from "@/components/ui";

const TYPES = [
  { value: "company", label: "Private / public limited company" },
  { value: "llp", label: "Limited liability partnership (LLP)" },
  { value: "proprietorship", label: "Sole proprietorship" },
  { value: "partnership", label: "Partnership firm" },
  { value: "ngo", label: "NGO / trust / society" },
  { value: "foreign", label: "Foreign entity" },
];

const KINDS = [
  { value: "company", label: "Established company" },
  { value: "startup", label: "Startup" },
  { value: "small_business", label: "Small business / MSME" },
  { value: "solo_professional", label: "Solo professional or individual" },
  { value: "ngo", label: "NGO / non-profit" },
  { value: "agency", label: "Agency" },
];

export default function OrganisationPage() {
  const qc = useQueryClient();
  const toast = useToast();
  const { session } = useSession();
  const q = useQuery({ queryKey: ["org"], queryFn: () => api<any>("/organisations/mine") });
  const [f, setF] = useState({ legal_name: "", entity_type: "company", cin: "", pan: "", gstin: "", udyam: "", dpiit: "", brand_kind: "company" });
  useEffect(() => {
    const o = q.data?.organisation;
    if (o) setF({ legal_name: o.legal_name, entity_type: o.entity_type, cin: o.cin ?? "", pan: o.pan ?? "", gstin: o.gstin ?? "", udyam: o.udyam ?? "", dpiit: o.dpiit ?? "", brand_kind: o.brand_kind ?? "company" });
  }, [q.data]);
  const save = useMutation({
    mutationFn: () => api("/organisations", { body: Object.fromEntries(Object.entries(f).map(([k, v]) => [k, v || null])) }),
    onSuccess: () => { toast("ok", "Submitted for verification"); qc.invalidateQueries({ queryKey: ["org"] }); },
    onError: (e) => toast("err", (e as ApiError).message),
  });
  if (q.isLoading) return <Skeleton className="h-96" />;
  const v = q.data?.verification;
  const status = q.data?.profile_status as string;
  return (
    <div>
      <PageHeader title="Organisation" subtitle="Verified businesses can publish briefs and campaigns. We only ask for what is needed for your entity type." />
      <div className="grid gap-6 lg:grid-cols-[1.4fr_1fr]">
        <Card className="space-y-5 p-6">
          {q.data?.organisation && <ImageUpload kind="logo" name={q.data.organisation.legal_name} url={q.data.organisation.logo_url} label="Official logo" hint="Use your official logo — creators see it next to your briefs and on your brand profile." onDone={() => q.refetch()} />}
          <Input label="Legal name" name="legal_name" value={f.legal_name} onChange={(e) => setF({ ...f, legal_name: e.target.value })} />
          <Select label="What best describes you" name="brand_kind" value={f.brand_kind} onChange={(e) => setF({ ...f, brand_kind: e.target.value })} options={KINDS} />
          <Select label="Legal entity type" name="entity_type" value={f.entity_type} onChange={(e) => setF({ ...f, entity_type: e.target.value })} options={TYPES} />
          <div className="grid gap-4 sm:grid-cols-2">
            {f.entity_type === "company" && <Input label="CIN" name="cin" placeholder="U72900TG2020PTC123456" value={f.cin} onChange={(e) => setF({ ...f, cin: e.target.value })} />}
            {f.entity_type !== "foreign" && <Input label="PAN" name="pan" placeholder="ABCDE1234F" value={f.pan} onChange={(e) => setF({ ...f, pan: e.target.value })} />}
            {f.entity_type !== "foreign" && <Input label="GSTIN (optional)" name="gstin" placeholder="36ABCDE1234F1Z5" value={f.gstin} onChange={(e) => setF({ ...f, gstin: e.target.value })} />}
            {f.entity_type !== "foreign" && <Input label="Udyam number (optional)" name="udyam" value={f.udyam} onChange={(e) => setF({ ...f, udyam: e.target.value })} />}
            {f.entity_type !== "foreign" && <Input label="DPIIT recognition (if claimed)" name="dpiit" value={f.dpiit} onChange={(e) => setF({ ...f, dpiit: e.target.value })} />}
          </div>
          <div className="flex items-center justify-between gap-4 rounded-xl bg-canvas p-3.5 text-[13px] text-muted">
            <span className="flex items-center gap-2"><Lock className="h-4 w-4" /> Documents are visible only to the review team and deleted after the retention period.</span>
          </div>
          <div className="flex justify-end"><Button onClick={() => save.mutate()} loading={save.isPending} disabled={status === "approved"}>{q.data?.organisation ? "Update and resubmit" : "Submit for verification"}</Button></div>
        </Card>
        <Card className="h-fit p-6" data-testid="verification-status">
          <div className="flex items-center justify-between">
            <h2 className="font-display text-[18px] font-semibold">Verification</h2>
            <StatusBadge status={status} />
          </div>
          <div className="mt-5 space-y-4 text-[14px]">
            {!v && <p className="flex gap-2.5 text-muted"><Building2 className="h-5 w-5 shrink-0 text-brand-500" /> Submit your organisation details to start verification.</p>}
            {v?.status === "pending" && <p className="flex gap-2.5"><Clock className="h-5 w-5 shrink-0 text-amber-600" /> In review. Most reviews finish within one working day.</p>}
            {v?.status === "approved" && <p className="flex gap-2.5"><CheckCircle2 className="h-5 w-5 shrink-0 text-emerald-600" /> Verified. You can publish briefs and campaigns.</p>}
            {v?.status === "approved" && q.data?.brand_profile?.next_check_on && (
              <div className={`rounded-xl p-3.5 text-[13.5px] ${q.data.brand_profile.recheck === "overdue" ? "bg-red-50 text-red-900" : q.data.brand_profile.recheck === "due_soon" ? "bg-amber-50 text-amber-900" : "bg-canvas text-slate-700"}`} data-testid="recheck-info">
                Verified on {new Date(q.data.brand_profile.verified_at).toLocaleDateString("en-IN", { dateStyle: "medium" })} · next check {new Date(q.data.brand_profile.next_check_on).toLocaleDateString("en-IN", { dateStyle: "medium" })}.
                <span className="mt-1 block text-[12.5px] opacity-80">We re-check every brand every 4 months. {q.data.brand_profile.recheck === "overdue" ? "New briefs are paused until the re-check is done." : "Keep your documents current to avoid a pause."}</span>
              </div>
            )}
            {(v?.status === "needs_info" || v?.status === "rejected") && (
              <div className="rounded-xl border border-amber-200 bg-amber-50 p-3.5 text-amber-900">
                <div className="flex items-center gap-2 font-semibold"><AlertTriangle className="h-4 w-4" /> {v.status === "rejected" ? "Not approved" : "More information needed"}</div>
                <p className="mt-1">{v.reason}</p>
                <p className="mt-2 text-[12.5px]">Update the details and resubmit.</p>
              </div>
            )}
          </div>
        </Card>
      </div>
      {q.data?.organisation && <div className="mt-6 grid gap-6 lg:grid-cols-2"><BrandProfileForm profileId={activeProfile(session)?.id ?? ""} initial={q.data.brand_profile} /><BrandLinks /></div>}
    </div>
  );
}
