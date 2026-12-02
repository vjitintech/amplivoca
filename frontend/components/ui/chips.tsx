"use client";
import { cx } from "@/components/ui";

export function ChipPicker({ options, value, onChange, testid }: { options: string[]; value: string[]; onChange: (v: string[]) => void; testid?: string }) {
  return (
    <div className="flex flex-wrap gap-2" data-testid={testid}>
      {options.map((o) => {
        const on = value.includes(o);
        return (
          <button
            type="button"
            key={o}
            onClick={() => onChange(on ? value.filter((x) => x !== o) : [...value, o])}
            className={cx(
              "rounded-full border px-3 py-1.5 text-[13px] font-medium capitalize transition-all duration-150",
              on ? "border-brand-500 bg-brand-600 text-white shadow-sm" : "border-line bg-white text-slate-600 hover:border-brand-300 hover:text-ink",
            )}
          >
            {o.replace(/_/g, " ")}
          </button>
        );
      })}
    </div>
  );
}

export function splitList(s: string) {
  return s.split(",").map((x) => x.trim()).filter(Boolean);
}
