"use client";
import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AnimatePresence, motion } from "framer-motion";
import { ClipboardCheck, Gift, Lock, MapPin, ShieldCheck, Star } from "lucide-react";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { deviceFingerprint } from "@/lib/device";
import { KIND_LABEL } from "@/lib/labels";
import { StudyQuestions, studyComplete } from "@/components/features/study-questions";
import { ProofUpload } from "@/components/features/proof";
import { Badge, Button, Card, cx, EmptyState, inr, PageHeader, Skeleton, StatusBadge, Textarea } from "@/components/ui";

export default function Tasks() {
  const q = useQuery({ queryKey: ["tasks"], queryFn: () => api<any>("/tasks") });
  return (
    <div>
      <PageHeader title="Tasks" subtitle="Try products, complete short tasks and share honest feedback. You're paid for completing — not for being positive." />
      {q.isLoading ? <Skeleton className="h-64" /> : q.data.items.length === 0 ? <EmptyState icon={<ClipboardCheck />} title="No tasks in your city right now" body="Check back soon — new campaigns open every week." /> : (
        <div className="space-y-5" data-testid="tasks">{q.data.items.map((t: any) => <TaskCard key={t.campaign_id} t={t} />)}</div>
      )}
    </div>
  );
}

function TaskCard({ t }: { t: any }) {
  const qc = useQueryClient();
  const toast = useToast();
  const [f, setF] = useState({ rating: 0, what_worked: "", what_to_improve: "", evidence: "" });
  const [answers, setAnswers] = useState<Record<string, any>>({});
  const p = t.participation;
  const refresh = () => qc.invalidateQueries({ queryKey: ["tasks"] });
  const err = (e: unknown) => toast("err", (e as ApiError).message);
  const join = useMutation({ mutationFn: () => api<any>(`/campaigns/${t.campaign_id}/participations`, { body: { device_fingerprint: deviceFingerprint() } }), onSuccess: (r) => { refresh(); toast(r.flag ? "err" : "ok", r.flag ? "Your entry needs a quick review before you continue." : "You're in! Review the consent to start."); }, onError: err });
  const consent = useMutation({ mutationFn: () => api(`/participations/${p.id}/consent`, { body: {} }), onSuccess: () => { refresh(); toast("ok", "Thanks — you can start the task"); }, onError: err });
  const withdraw = useMutation({ mutationFn: () => api(`/participations/${p.id}/withdraw`, { body: {} }), onSuccess: () => { refresh(); toast("ok", "You've withdrawn from this task"); }, onError: err });
  const submit = useMutation({ mutationFn: () => api<any>(`/participations/${p.id}/submit`, { body: t.study ? { ...f, study_answers: answers } : f }), onSuccess: () => { refresh(); toast("ok", "Submitted — you'll be paid once it's verified"); }, onError: err });
  const step = !p ? 0 : p.status === "enrolled" ? 1 : p.status === "consented" ? 2 : 3;
  return (
    <Card className="overflow-hidden">
      <div className="flex flex-wrap items-start justify-between gap-4 p-6">
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2"><Badge tone="coral">{KIND_LABEL[t.kind]}</Badge><span className="text-[12.5px] font-semibold uppercase tracking-wider text-muted">{t.from}</span></div>
          <h3 className="mt-2 font-display text-[19px] font-semibold">{t.title}</h3>
          <p className="mt-1 text-[14px] text-slate-600">{t.task_spec}</p>
          <div className="mt-3 flex flex-wrap gap-x-4 gap-y-1 text-[13px] text-muted"><span className="flex items-center gap-1 capitalize"><MapPin className="h-3.5 w-3.5" />{t.cities.join(", ")}</span><span>{t.spots_left} places left</span><span>Closes {new Date(t.ends_on).toLocaleDateString("en-IN", { day: "numeric", month: "short" })}</span></div>
        </div>
        <div className="rounded-2xl bg-gradient-to-br from-emerald-50 to-white px-5 py-3 text-right ring-1 ring-emerald-200">
          <div className="flex items-center justify-end gap-1 text-[12px] font-medium text-emerald-700"><Gift className="h-3.5 w-3.5" />You earn</div>
          <div className="font-display text-[24px] font-bold tabular text-emerald-700">{inr(t.incentive)}</div>
        </div>
      </div>
      <div className="border-t border-line bg-canvas/60 p-6">
        <AnimatePresence mode="wait">
          <motion.div key={step + (p?.status ?? "")} initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }} transition={{ duration: 0.2 }}>
            {step === 0 && <Button onClick={() => join.mutate()} loading={join.isPending} disabled={t.spots_left === 0}>Join this task</Button>}
            {step === 1 && p.status === "enrolled" && (
              <div className="space-y-4" data-testid="consent">
                <div className="flex items-center gap-2 font-semibold"><ShieldCheck className="h-5 w-5 text-brand-600" /> Before you start</div>
                <ul className="space-y-1.5 text-[14px] text-slate-700">
                  <li>• We collect your answers and the evidence described: <span className="font-medium">{t.evidence_spec}</span></li>
                  <li>• {t.from} sees your first name, last initial and answers — never your phone number.</li>
                  <li>• You&apos;re paid {inr(t.incentive)} for completing the task honestly. Negative feedback is just as valuable.</li>
                  <li>• You can withdraw before submitting.</li>
                </ul>
                <div className="flex gap-2"><Button onClick={() => consent.mutate()} loading={consent.isPending}>I agree — start task</Button><Button variant="ghost" onClick={() => withdraw.mutate()}>Withdraw</Button></div>
              </div>
            )}
            {p?.status === "flagged" && step < 3 && <div className="flex items-center gap-2 text-[14px] text-amber-800"><Lock className="h-4 w-4" />Your entry is being reviewed by the campaign lead.</div>}
            {step === 2 && (
              <div className="space-y-4" data-testid="feedback-form">
                {t.study && <StudyQuestions study={t.study} value={answers} onChange={setAnswers} />}
                {t.proof_required && <ProofUpload pid={p.id} kind={t.proof_required} has={p.has_proof} onDone={refresh} />}
                <div>
                  <div className="mb-1.5 text-[13px] font-medium text-slate-700">Overall experience</div>
                  <div className="flex gap-1">{[1, 2, 3, 4, 5].map((n) => <button key={n} aria-label={`Rate ${n}`} onClick={() => setF({ ...f, rating: n })}><Star className={cx("h-8 w-8 transition", n <= f.rating ? "fill-amber-400 text-amber-400" : "text-slate-300")} /></button>)}</div>
                </div>
                <Textarea label="What worked well?" name="what_worked" rows={2} value={f.what_worked} onChange={(e) => setF({ ...f, what_worked: e.target.value })} />
                <Textarea label="What should be improved?" name="what_to_improve" rows={2} value={f.what_to_improve} onChange={(e) => setF({ ...f, what_to_improve: e.target.value })} />
                <Textarea label="Evidence" name="evidence" rows={2} value={f.evidence} onChange={(e) => setF({ ...f, evidence: e.target.value })} placeholder={t.evidence_spec} />
                <div className="flex gap-2"><Button onClick={() => submit.mutate()} loading={submit.isPending} disabled={!f.rating || !studyComplete(t.study, answers) || (t.proof_required && !p.has_proof)}>Submit feedback</Button><Button variant="ghost" onClick={() => withdraw.mutate()}>Withdraw</Button></div>
              </div>
            )}
            {step === 3 && p.status !== "flagged" && (
              <div className="flex items-center justify-between text-[14px]"><span>{p.status === "paid" ? `Verified — ${inr(t.incentive)} paid to you.` : p.status === "rejected" ? "This submission was not accepted." : p.status === "withdrawn" ? "You withdrew from this task." : "Submitted. Waiting for verification."}</span><StatusBadge status={p.status} /></div>
            )}
          </motion.div>
        </AnimatePresence>
      </div>
    </Card>
  );
}
