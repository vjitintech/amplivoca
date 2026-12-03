"use client";
import { ExternalLink, PlayCircle } from "lucide-react";
import { cx } from "@/components/ui";

export type StudyQ = { key: string; text: string; kind: "yes_no" | "scale5" | "scale10" | "choice" | "number" | "text"; options: string[]; required: boolean };
export type Study = { type: string; brand: string; watch_first: { url: string | null; note: string } | null; questions: StudyQ[] };

const pill = (on: boolean) => cx("rounded-lg border px-3 py-1.5 text-[13px] font-medium transition", on ? "border-brand-600 bg-brand-600 text-white" : "border-line bg-white text-slate-700 hover:border-brand-300");

/** T33/T34: renders a study's fixed questions. Participants never see which group they are in. */
export function StudyQuestions({ study, value, onChange }: { study: Study; value: Record<string, any>; onChange: (v: Record<string, any>) => void }) {
  const set = (k: string, v: any) => onChange({ ...value, [k]: v });
  return (
    <div className="space-y-4 rounded-xl border border-line bg-white p-4" data-testid="study-questions">
      {study.watch_first && !study.watch_first.url && (
        <div data-testid="watch-first" className="rounded-xl bg-brand-50 p-3 text-[13.5px] text-brand-900"><span className="font-semibold">Read first:</span> {study.watch_first.note}</div>
      )}
      {study.watch_first?.url && study.type === "packaging_ab" && (
        // eslint-disable-next-line @next/next/no-img-element
        <img src={study.watch_first.url} alt="Pack design" className="max-h-64 rounded-xl border border-line" data-testid="pack-image" />
      )}
      {study.watch_first?.url && (
        <a href={study.watch_first.url} target="_blank" rel="noopener noreferrer" data-testid="watch-first" className="flex items-center gap-3 rounded-xl bg-brand-50 p-3 text-[13.5px] text-brand-800 hover:bg-brand-100">
          <PlayCircle className="h-6 w-6 shrink-0" />
          <span className="flex-1"><span className="font-semibold">First:</span> {study.watch_first.note}</span>
          <ExternalLink className="h-4 w-4" />
        </a>
      )}
      {study.questions.map((q, i) => (
        <fieldset key={q.key} className="space-y-1.5">
          <legend className="text-[13.5px] font-medium text-slate-800">{i + 1}. {q.text}</legend>
          {q.kind === "yes_no" && (
            <div className="flex gap-2">{[["Yes", true], ["No", false]].map(([l, v]) => <button type="button" key={l as string} aria-label={`${q.key} ${l}`} className={pill(value[q.key] === v)} onClick={() => set(q.key, v)}>{l as string}</button>)}</div>
          )}
          {(q.kind === "scale5" || q.kind === "scale10") && (
            <div className="flex flex-wrap gap-1.5">{Array.from({ length: q.kind === "scale5" ? 5 : 11 }, (_, n) => (q.kind === "scale5" ? n + 1 : n)).map((n) => <button type="button" key={n} aria-label={`${q.key} ${n}`} className={cx(pill(value[q.key] === n), "w-10 px-0")} onClick={() => set(q.key, n)}>{n}</button>)}</div>
          )}
          {q.kind === "choice" && (
            <div className="flex flex-wrap gap-2">{q.options.map((o) => <button type="button" key={o} aria-label={`${q.key} ${o}`} className={pill(value[q.key] === o)} onClick={() => set(q.key, o)}>{o}</button>)}</div>
          )}
          {q.kind === "number" && (
            <input aria-label={q.key} inputMode="decimal" className="w-40 rounded-lg border border-line px-3 py-1.5 text-[14px]" value={value[q.key] ?? ""} onChange={(e) => set(q.key, e.target.value === "" ? null : Number(e.target.value))} />
          )}
          {q.kind === "text" && (
            <textarea aria-label={q.key} rows={2} className="w-full rounded-lg border border-line px-3 py-2 text-[14px]" value={value[q.key] ?? ""} onChange={(e) => set(q.key, e.target.value)} />
          )}
        </fieldset>
      ))}
    </div>
  );
}

export const studyComplete = (s: Study | null | undefined, v: Record<string, any>) => !s || s.questions.every((q) => !q.required || (v[q.key] !== undefined && v[q.key] !== null && v[q.key] !== ""));
