"use client";
import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Lightbulb, X } from "lucide-react";
import { api } from "@/lib/api";

type Guide = { title: string; lines: { good: string; why: string }[]; why: string };

export const CREATOR_GUIDE: Guide = {
  title: "Write keywords the way a brand would search for you",
  lines: [
    { good: "budget smartphone reviews", why: "specific beats “tech”" },
    { good: "Telugu coding tutorials for students", why: "add your audience and language" },
    { good: "millets, healthy snacks", why: "name the product types you cover" },
  ],
  why: "Brands search with these words, and our matching ranks you higher when your keywords match their brief.",
};

export const BRAND_GUIDE: Guide = {
  title: "Describe your product, audience and niche in your own words",
  lines: [
    { good: "millet snacks", why: "what you sell" },
    { good: "college students in Hyderabad", why: "who it is for" },
    { good: "Telugu, healthy eating", why: "language and theme creators should cover" },
  ],
  why: "We match these words against how creators describe themselves, so specific keywords bring better-fitting creators to the top.",
};

/** Free keyword chips: type a keyword, press Enter (or comma) to add. No fixed list. */
export function KeywordInput({ label, value, onChange, guide, max = 12, testid = "keywords" }: {
  label: string; value: string[]; onChange: (v: string[]) => void; guide: Guide; max?: number; testid?: string;
}) {
  const [draft, setDraft] = useState("");
  const meta = useQuery({ queryKey: ["meta"], queryFn: () => api<any>("/meta/categories") });
  const broad: Record<string, string> = meta.data?.broad_keywords ?? {};
  const tips = value.filter((k) => broad[k]).map((k) => ({ k, eg: broad[k] }));
  const pendingTip = broad[draft.trim().toLowerCase()];
  const add = (raw: string) => {
    const parts = raw.split(",").map((x) => x.trim().replace(/\s+/g, " ").toLowerCase()).filter((x) => x.length >= 2 && x.length <= 40);
    const next = [...value];
    for (const p of parts) if (!next.includes(p) && next.length < max) next.push(p);
    onChange(next);
    setDraft("");
  };
  const id = `kw-${testid}`;
  return (
    <div data-testid={testid}>
      <div className="rounded-2xl bg-brand-50 p-4 ring-1 ring-brand-100" data-testid={`${testid}-guide`}>
        <div className="flex items-center gap-2 text-[13.5px] font-semibold text-brand-800"><Lightbulb className="h-4 w-4" />{guide.title}</div>
        <ul className="mt-2 space-y-1 text-[13px] text-slate-700">
          {guide.lines.map((l) => <li key={l.good}><span className="rounded-md bg-white px-1.5 py-0.5 font-medium text-brand-800 ring-1 ring-brand-100">{l.good}</span> <span className="text-muted">— {l.why}</span></li>)}
        </ul>
        <p className="mt-2 text-[12.5px] text-slate-600"><span className="font-semibold">Why it matters:</span> {guide.why}</p>
      </div>
      <label htmlFor={id} className="mt-4 block text-[13px] font-medium text-slate-700">{label}</label>
      <div className="mt-1.5 flex flex-wrap items-center gap-2 rounded-xl border border-line bg-white p-2 focus-within:border-brand-400 focus-within:ring-4 focus-within:ring-brand-100">
        {value.map((k) => (
          <span key={k} className="flex items-center gap-1 rounded-full bg-brand-600 px-3 py-1 text-[13px] font-medium text-white">
            {k}
            <button type="button" aria-label={`Remove ${k}`} onClick={() => onChange(value.filter((x) => x !== k))} className="rounded-full p-0.5 hover:bg-white/20"><X className="h-3 w-3" /></button>
          </span>
        ))}
        <input id={id} value={draft} disabled={value.length >= max} onChange={(e) => (e.target.value.endsWith(",") ? add(e.target.value) : setDraft(e.target.value))}
          onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); add(draft); } else if (e.key === "Backspace" && !draft && value.length) onChange(value.slice(0, -1)); }}
          onBlur={() => draft.trim() && add(draft)}
          placeholder={value.length >= max ? `Maximum ${max} keywords` : "Type a keyword and press Enter"} className="min-w-[12rem] flex-1 bg-transparent px-1.5 py-1 text-[14px] outline-none" />
      </div>
      <div className="mt-1 text-[12px] text-muted">{value.length}/{max} keywords</div>
      {(pendingTip || tips.length > 0) && (
        <div className="mt-2 space-y-1 rounded-xl bg-amber-50 p-3 text-[12.5px] text-amber-900 ring-1 ring-amber-200" data-testid={`${testid}-tip`}>
          {pendingTip && <div>“{draft.trim().toLowerCase()}” is very broad. Try something more specific, like: {pendingTip}.</div>}
          {tips.map((t) => <div key={t.k}>“{t.k}” is very broad. Try something more specific, like: {t.eg}.</div>)}
        </div>
      )}
    </div>
  );
}
