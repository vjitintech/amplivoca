"use client";
import clsx from "clsx";
import { Loader2 } from "lucide-react";
import React from "react";

export const cx = clsx;

type BtnProps = React.ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: "primary" | "secondary" | "ghost" | "danger" | "coral";
  size?: "sm" | "md" | "lg";
  loading?: boolean;
};
export function Button({ variant = "primary", size = "md", loading, className, children, disabled, ...rest }: BtnProps) {
  return (
    <button
      {...rest}
      disabled={disabled || loading}
      className={cx(
        "inline-flex items-center justify-center gap-2 font-semibold rounded-xl transition-all duration-200 ease-[var(--ease-smooth)] select-none",
        "disabled:opacity-50 disabled:cursor-not-allowed active:scale-[0.98]",
        size === "sm" && "h-9 px-3.5 text-[13px]",
        size === "md" && "h-11 px-5 text-[14px]",
        size === "lg" && "h-13 px-7 text-[15px] py-3.5",
        variant === "primary" && "bg-brand-600 text-white shadow-[0_6px_20px_-6px_rgb(79_70_229/0.6)] hover:bg-brand-700 hover:-translate-y-px",
        variant === "coral" && "bg-coral-500 text-white shadow-[0_6px_20px_-6px_rgb(249_115_98/0.6)] hover:bg-coral-600 hover:-translate-y-px",
        variant === "secondary" && "bg-white text-ink border border-line hover:border-brand-300 hover:bg-brand-50",
        variant === "ghost" && "text-muted hover:text-ink hover:bg-slate-100",
        variant === "danger" && "bg-red-600 text-white hover:bg-red-700",
        className,
      )}
    >
      {loading && <Loader2 className="h-4 w-4 animate-spin" />}
      {children}
    </button>
  );
}

export function Card({ className, children, ...rest }: React.HTMLAttributes<HTMLDivElement>) {
  return (
    <div {...rest} className={cx("bg-white rounded-[var(--radius-card)] border border-line/80 shadow-[var(--shadow-soft)]", className)}>
      {children}
    </div>
  );
}

export function Badge({ tone = "slate", children, className }: { tone?: "slate" | "brand" | "green" | "amber" | "red" | "coral" | "sky"; children: React.ReactNode; className?: string }) {
  const tones: Record<string, string> = {
    slate: "bg-slate-100 text-slate-700 ring-slate-200",
    brand: "bg-brand-50 text-brand-700 ring-brand-200",
    green: "bg-emerald-50 text-emerald-700 ring-emerald-200",
    amber: "bg-amber-50 text-amber-700 ring-amber-200",
    red: "bg-red-50 text-red-700 ring-red-200",
    coral: "bg-orange-50 text-coral-600 ring-orange-200",
    sky: "bg-sky-50 text-sky-700 ring-sky-200",
  };
  return <span className={cx("inline-flex items-center gap-1 whitespace-nowrap rounded-full px-2.5 py-0.5 text-[12px] font-medium ring-1 ring-inset", tones[tone], className)}>{children}</span>;
}

const PROVENANCE: Record<string, { label: string; tone: "green" | "sky" | "slate" }> = {
  verified: { label: "Verified", tone: "green" },
  externally_checked: { label: "Externally checked", tone: "sky" },
  self_declared: { label: "Self-declared", tone: "slate" },
};
export function ProvenanceBadge({ value }: { value: string }) {
  const p = PROVENANCE[value] ?? PROVENANCE.self_declared;
  return <Badge tone={p.tone}>{p.label}</Badge>;
}

const STATUS_TONE: Record<string, "slate" | "brand" | "green" | "amber" | "red" | "coral" | "sky"> = {
  pending: "amber", needs_info: "amber", approved: "green", rejected: "red", suspended: "red",
  open: "brand", sent: "brand", accepted: "green", declined: "slate", negotiating: "brand", terms_agreed: "sky",
  funded: "sky", in_progress: "brand", submitted: "amber", released: "green", refunded: "slate", disputed: "red",
  completed: "green", cancelled: "slate", draft: "slate", published: "brand", lead_selected: "sky", live: "green",
  enrolled: "slate", consented: "sky", verified: "green", paid: "green", flagged: "red", applied: "brand", selected: "green",
  countered: "amber", superseded: "slate", resolved: "green", under_review: "amber", closed: "slate", recruiting: "sky",
};
export function StatusBadge({ status }: { status: string }) {
  return <Badge tone={STATUS_TONE[status] ?? "slate"}>{status.replace(/_/g, " ").replace(/^./, (c) => c.toUpperCase())}</Badge>;
}

export const Input = React.forwardRef<HTMLInputElement, React.InputHTMLAttributes<HTMLInputElement> & { label?: string; hint?: string }>(
  function Input({ label, hint, className, id, ...rest }, ref) {
    const iid = id ?? rest.name;
    return (
      <label className="block" htmlFor={iid}>
        {label && <span className="mb-1.5 block text-[13px] font-medium text-slate-700">{label}</span>}
        <input
          ref={ref}
          id={iid}
          {...rest}
          className={cx(
            "h-11 w-full rounded-xl border border-line bg-white px-3.5 text-[15px] text-ink placeholder:text-slate-400",
            "transition focus:border-brand-400 focus:ring-4 focus:ring-brand-100 outline-none",
            className,
          )}
        />
        {hint && <span className="mt-1 block text-[12.5px] text-muted">{hint}</span>}
      </label>
    );
  },
);

export function Textarea({ label, className, id, ...rest }: React.TextareaHTMLAttributes<HTMLTextAreaElement> & { label?: string }) {
  const iid = id ?? rest.name;
  return (
    <label className="block" htmlFor={iid}>
      {label && <span className="mb-1.5 block text-[13px] font-medium text-slate-700">{label}</span>}
      <textarea
        id={iid}
        {...rest}
        className={cx("min-h-24 w-full rounded-xl border border-line bg-white px-3.5 py-2.5 text-[15px] outline-none transition focus:border-brand-400 focus:ring-4 focus:ring-brand-100", className)}
      />
    </label>
  );
}

export function Select({ label, options, className, id, ...rest }: React.SelectHTMLAttributes<HTMLSelectElement> & { label?: string; options: { value: string; label: string }[] }) {
  const iid = id ?? rest.name;
  return (
    <label className="block" htmlFor={iid}>
      {label && <span className="mb-1.5 block text-[13px] font-medium text-slate-700">{label}</span>}
      <select id={iid} {...rest} className={cx("h-11 w-full rounded-xl border border-line bg-white px-3 text-[15px] outline-none focus:border-brand-400 focus:ring-4 focus:ring-brand-100", className)}>
        {options.map((o) => (
          <option key={o.value} value={o.value}>{o.label}</option>
        ))}
      </select>
    </label>
  );
}

export function Stat({ label, value, hint, icon }: { label: string; value: React.ReactNode; hint?: string; icon?: React.ReactNode }) {
  return (
    <Card className="p-5">
      <div className="flex items-center justify-between text-[13px] font-medium text-muted">
        {label}
        {icon && <span className="text-brand-500">{icon}</span>}
      </div>
      <div className="mt-2 truncate font-display text-[22px] font-bold leading-8 tabular text-ink sm:text-[28px] sm:leading-9">{value}</div>
      {hint && <div className="mt-1 text-[12.5px] text-muted">{hint}</div>}
    </Card>
  );
}

export function Skeleton({ className }: { className?: string }) {
  return <div className={cx("skeleton", className)} />;
}

export function EmptyState({ icon, title, body, action }: { icon?: React.ReactNode; title: string; body?: string; action?: React.ReactNode }) {
  return (
    <div className="flex flex-col items-center justify-center rounded-[var(--radius-card)] border border-dashed border-line bg-white/60 px-6 py-14 text-center">
      {icon && <div className="mb-3 grid h-12 w-12 place-items-center rounded-2xl bg-brand-50 text-brand-600">{icon}</div>}
      <div className="font-display text-[17px] font-semibold">{title}</div>
      {body && <p className="mt-1 max-w-sm text-[14px] text-muted">{body}</p>}
      {action && <div className="mt-5">{action}</div>}
    </div>
  );
}

export function PageHeader({ title, subtitle, actions }: { title: string; subtitle?: string; actions?: React.ReactNode }) {
  return (
    <div className="mb-8 flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
      <div>
        <h1 className="font-display text-[30px] font-bold leading-10 text-ink">{title}</h1>
        {subtitle && <p className="mt-1 text-[15px] text-muted">{subtitle}</p>}
      </div>
      {actions && <div className="flex gap-2">{actions}</div>}
    </div>
  );
}

export function inr(paise: number | null | undefined) {
  if (paise == null) return "—";
  return new Intl.NumberFormat("en-IN", { style: "currency", currency: "INR", maximumFractionDigits: paise % 100 === 0 ? 0 : 2 }).format(paise / 100);
}

export function MoneyBreakdown({ rows, total }: { rows: { label: string; value: number; hint?: string }[]; total: { label: string; value: number } }) {
  return (
    <div className="rounded-2xl border border-line bg-gradient-to-b from-white to-slate-50 p-5" data-testid="money-breakdown">
      <div className="space-y-3">
        {rows.map((r) => (
          <div key={r.label} className="flex items-start justify-between gap-4">
            <div>
              <div className="text-[14px] font-medium text-slate-700">{r.label}</div>
              {r.hint && <div className="text-[12px] text-muted">{r.hint}</div>}
            </div>
            <div className="tabular text-[15px] font-semibold">{inr(r.value)}</div>
          </div>
        ))}
      </div>
      <div className="mt-4 flex items-center justify-between border-t border-dashed border-line pt-4">
        <div className="font-display text-[15px] font-semibold">{total.label}</div>
        <div className="tabular font-display text-[22px] font-bold text-brand-700">{inr(total.value)}</div>
      </div>
    </div>
  );
}

export function ScoreRing({ score, size = 56 }: { score: number; size?: number }) {
  const r = (size - 8) / 2;
  const c = 2 * Math.PI * r;
  const pct = Math.max(0, Math.min(100, score));
  const color = pct >= 75 ? "#16a34a" : pct >= 50 ? "#4f46e5" : "#d97706";
  return (
    <div className="relative" style={{ width: size, height: size }} aria-label={`Match score ${pct}`}>
      <svg width={size} height={size} className="-rotate-90">
        <circle cx={size / 2} cy={size / 2} r={r} stroke="#eef2f7" strokeWidth="6" fill="none" />
        <circle cx={size / 2} cy={size / 2} r={r} stroke={color} strokeWidth="6" fill="none" strokeLinecap="round" strokeDasharray={c} strokeDashoffset={c - (c * pct) / 100} style={{ transition: "stroke-dashoffset 700ms var(--ease-smooth)" }} />
      </svg>
      <div className="absolute inset-0 grid place-items-center font-display text-[15px] font-bold tabular">{pct}</div>
    </div>
  );
}
