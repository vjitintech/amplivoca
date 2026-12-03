"use client";
import { useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import { useMutation } from "@tanstack/react-query";
import { AnimatePresence, motion } from "framer-motion";
import { Check } from "lucide-react";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { KIND_LABEL } from "@/lib/labels";
import { Button, Card, cx, Input, MoneyBreakdown, PageHeader, Select, Textarea } from "@/components/ui";
import { splitList } from "@/components/ui/chips";

const STEPS = ["Goal", "Task & evidence", "People & budget"];
const STUDY_OPTIONS = [
  { value: "", label: "None — open feedback only" },
  { value: "brand_lift", label: "Brand lift — did my creator content change how people see my brand?" },
  { value: "concept", label: "Concept test — would people want this new idea?" },
  { value: "packaging_ab", label: "Packaging A/B — which of two pack designs works better?" },
  { value: "taste", label: "Taste test — how does my food or drink taste?" },
  { value: "price", label: "Price check — what price range feels right? (Van Westendorp)" },
  { value: "nps", label: "Net Promoter Score — would customers recommend us?" },
];
const PROOF_OPTIONS = [
  { value: "", label: "Not needed" },
  { value: "receipt", label: "Purchase receipt (photo)" },
  { value: "photo", label: "Photo of the product in use" },
];
const STUDY_HELP: Record<string, string> = {
  concept: "Everyone reads your concept, then rates appeal, uniqueness, believability and purchase intent, and says what they like and what would stop them.",
  packaging_ab: "Participants are split at random: half see design A, half see design B. Both answer the same questions, so you can see which design wins and how sure you can be.",
  taste: "Participants try the product and rate liking and taste, say if sweetness, salt and texture are just right, and how likely they are to buy.",
  price: "Each person gives four prices: too cheap, a bargain, getting expensive and too expensive. We work out the acceptable price range and the optimal price.",
  nps: "Customers score 0–10 how likely they are to recommend you and say why. NPS = % promoters (9–10) minus % detractors (0–6).",
};
const today = () => new Date().toISOString().slice(0, 10);
const plus = (d: number) => new Date(Date.now() + d * 864e5).toISOString().slice(0, 10);

export default function NewCampaign() {
  const router = useRouter();
  const toast = useToast();
  const [step, setStep] = useState(0);
  const [f, setF] = useState({ title: "", objective: "", kind: "app_testing", cities: "", task_spec: "", evidence_spec: "", completion_rule: "", target_participants: "100", incentive: "200", lead_fee: "20000", lead_type_required: "", starts_on: today(), ends_on: plus(21) });
  const [budget, setBudget] = useState<any>(null);
  const [study, setStudy] = useState({ type: "", brand: "", exposure_url: "", exposure_note: "", stimulus: "", variant_a_url: "", variant_b_url: "" });
  const [proof, setProof] = useState("");
  useEffect(() => {
    const qp = new URLSearchParams(window.location.search);
    const t = qp.get("study");
    if (t) setStudy((s) => ({ ...s, type: t, exposure_url: qp.get("url") ?? "", brand: qp.get("brand") ?? "" }));
  }, []);
  const setS = (k: keyof typeof study) => (e: React.ChangeEvent<HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement>) => setStudy({ ...study, [k]: e.target.value });
  useEffect(() => {
    const t = setTimeout(() => {
      const qs = new URLSearchParams({ lead_fee: String(Math.round(Number(f.lead_fee || 0) * 100)), incentive: String(Math.round(Number(f.incentive || 0) * 100)), participants: f.target_participants || "1" });
      api<any>(`/campaigns/budget-preview?${qs}`).then(setBudget).catch(() => setBudget(null));
    }, 200);
    return () => clearTimeout(t);
  }, [f.lead_fee, f.incentive, f.target_participants]);
  const create = useMutation({
    mutationFn: async () => {
      const c = await api<any>("/campaigns", { body: { ...f, cities: splitList(f.cities), target_participants: Number(f.target_participants), incentive_per_participant: Math.round(Number(f.incentive) * 100), lead_fee: Math.round(Number(f.lead_fee) * 100), lead_type_required: f.lead_type_required || null, study: study.type ? study : null, proof_required: proof || null } });
      await api(`/campaigns/${c.id}/publish`, { body: {} });
      return c;
    },
    onSuccess: (c) => { toast("ok", "Campaign published — leads can now apply"); router.push(`/campaigns/${c.id}`); },
    onError: (e) => toast("err", (e as ApiError).message),
  });
  const set = (k: string) => (e: any) => setF({ ...f, [k]: e.target.value });
  return (
    <div>
      <PageHeader title="New campaign" subtitle="Every campaign states its task, evidence, completion rule and money lines before anyone starts." />
      <div className="grid gap-6 lg:grid-cols-[1.5fr_1fr]">
        <Card className="p-6">
          <ol className="mb-6 flex items-center gap-3">
            {STEPS.map((s, i) => (
              <li key={s} className="flex flex-1 items-center gap-2">
                <span className={cx("grid h-7 w-7 place-items-center rounded-full text-[12px] font-bold transition", i < step ? "bg-emerald-500 text-white" : i === step ? "bg-brand-600 text-white ring-4 ring-brand-100" : "bg-slate-100 text-slate-400")}>{i < step ? <Check className="h-3.5 w-3.5" /> : i + 1}</span>
                <span className={cx("text-[13px] font-medium", i <= step ? "text-ink" : "text-muted")}>{s}</span>
              </li>
            ))}
          </ol>
          <AnimatePresence mode="wait">
            <motion.div key={step} initial={{ opacity: 0, x: 14 }} animate={{ opacity: 1, x: 0 }} exit={{ opacity: 0, x: -14 }} transition={{ duration: 0.2 }} className="space-y-5">
              {step === 0 && (<>
                <Input label="Title" name="title" value={f.title} onChange={set("title")} placeholder="Usability test of our Telugu learning app" />
                <Textarea label="Objective" name="objective" value={f.objective} onChange={set("objective")} placeholder="What you want to learn or achieve, and for whom." />
                <div className="grid gap-4 sm:grid-cols-2"><Select label="Campaign type" name="kind" value={f.kind} onChange={set("kind")} options={Object.entries(KIND_LABEL).map(([value, label]) => ({ value, label }))} /><Input label="Cities" name="cities" value={f.cities} onChange={set("cities")} placeholder="hyderabad, warangal" /></div>
                <div className="grid gap-4 sm:grid-cols-2"><Input label="Starts on" name="starts_on" type="date" value={f.starts_on} onChange={set("starts_on")} /><Input label="Ends on" name="ends_on" type="date" value={f.ends_on} onChange={set("ends_on")} /></div>
              </>)}
              {step === 1 && (<>
                <Textarea label="Participant task" name="task_spec" value={f.task_spec} onChange={set("task_spec")} placeholder="Install the app, complete lesson 1, then answer a 6-question survey." />
                <Textarea label="Evidence of completion" name="evidence_spec" value={f.evidence_spec} onChange={set("evidence_spec")} placeholder="Screenshot of lesson-complete screen + survey answers." />
                <Textarea label="What counts as a completed participant" name="completion_rule" value={f.completion_rule} onChange={set("completion_rule")} placeholder="Installed, completed lesson 1 and submitted the survey — an install alone does not count." />
                <Select label="Research study (optional)" name="study_type" value={study.type} onChange={setS("type")} options={STUDY_OPTIONS} />
                {study.type === "brand_lift" && (
                  <div className="space-y-3 rounded-xl border border-brand-100 bg-brand-50/40 p-4" data-testid="study-setup">
                    <p className="text-[12.5px] text-slate-700">Participants are split at random into two equal groups. Only one group watches your creator post first; both answer the same 4 questions about your brand. The difference between the groups is the lift your content caused.</p>
                    <div className="grid gap-3 sm:grid-cols-2"><Input label="Brand or product name" name="study_brand" value={study.brand} onChange={setS("brand")} placeholder="Millet Bites" /><Input label="Link to the creator post or ad" name="study_url" value={study.exposure_url} onChange={setS("exposure_url")} placeholder="https://instagram.com/p/..." /></div>
                    <Input label="Instruction before watching (optional)" name="study_note" value={study.exposure_note} onChange={setS("exposure_note")} placeholder="Watch the full 30-second reel." />
                  </div>
                )}
                {study.type && study.type !== "brand_lift" && (
                  <div className="space-y-3 rounded-xl border border-brand-100 bg-brand-50/40 p-4" data-testid="study-setup">
                    <p className="text-[12.5px] text-slate-700">{STUDY_HELP[study.type]}</p>
                    <Input label="Brand or product name" name="study_brand" value={study.brand} onChange={setS("brand")} placeholder="Ragi Crunch Bar" />
                    {study.type === "concept" && <><Textarea label="Describe the concept" name="study_stimulus" value={study.stimulus} onChange={setS("stimulus")} placeholder="A ragi and jaggery energy bar for school kids. No refined sugar, ₹30 a bar, sold near schools." /><Input label="Concept image link (optional)" name="study_url" value={study.exposure_url} onChange={setS("exposure_url")} placeholder="https://..." /></>}
                    {study.type === "packaging_ab" && <div className="grid gap-3 sm:grid-cols-2"><Input label="Design A image link" name="study_a" value={study.variant_a_url} onChange={setS("variant_a_url")} placeholder="https://.../pack-a.png" /><Input label="Design B image link" name="study_b" value={study.variant_b_url} onChange={setS("variant_b_url")} placeholder="https://.../pack-b.png" /></div>}
                  </div>
                )}
                <Select label="Proof of use (optional)" name="proof_required" value={proof} onChange={(e) => setProof(e.target.value)} options={PROOF_OPTIONS} />
                <p className="rounded-xl bg-amber-50 p-3 text-[13px] text-amber-900">Incentives reward completing the task and honest feedback — never positive ratings or public reviews.</p>
              </>)}
              {step === 2 && (<>
                <div className="grid gap-4 sm:grid-cols-3"><Input label="Participants needed" name="target_participants" inputMode="numeric" value={f.target_participants} onChange={set("target_participants")} /><Input label="Incentive each (₹)" name="incentive" inputMode="numeric" value={f.incentive} onChange={set("incentive")} /><Input label="Lead fee (₹)" name="lead_fee" inputMode="numeric" value={f.lead_fee} onChange={set("lead_fee")} /></div>
                <Select label="Lead type" name="lead_type_required" value={f.lead_type_required} onChange={set("lead_type_required")} options={[{ value: "", label: "Any — individual, group or agency" }, { value: "individual", label: "Individual" }, { value: "group", label: "Group or community" }, { value: "agency", label: "Professional agency" }]} />
              </>)}
            </motion.div>
          </AnimatePresence>
          <div className="mt-8 flex justify-between">
            <Button variant="ghost" disabled={step === 0} onClick={() => setStep(step - 1)}>Back</Button>
            {step < 2 ? <Button onClick={() => setStep(step + 1)}>Continue</Button> : <Button onClick={() => create.mutate()} loading={create.isPending}>Publish campaign</Button>}
          </div>
        </Card>
        <div className="space-y-4">
          <Card className="p-6">
            <h2 className="font-display text-[17px] font-semibold">Budget breakdown</h2>
            <p className="mt-1 text-[13px] text-muted">Three separate money lines — shown to the lead before they apply.</p>
            <div className="mt-4">
              {budget ? <MoneyBreakdown rows={[{ label: "Lead compensation", value: budget.lead_compensation, hint: "Paid on approved milestones" }, { label: "Participant incentives", value: budget.participant_incentives, hint: `${f.target_participants} × ₹${f.incentive}, paid per verified completion` }, { label: "Platform service fee (10%)", value: budget.platform_fee }, { label: "GST on fee (18%)", value: budget.gst }]} total={{ label: "Total campaign budget", value: budget.total }} /> : <div className="skeleton h-56" />}
            </div>
          </Card>
        </div>
      </div>
    </div>
  );
}
