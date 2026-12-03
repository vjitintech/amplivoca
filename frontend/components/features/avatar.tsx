"use client";
/* eslint-disable @next/next/no-img-element */
import { API_BASE } from "@/lib/api";
import { cx } from "@/components/ui";

export const mediaSrc = (url?: string | null) => (url ? `${API_BASE}${url}` : null);

/** Photo when uploaded, otherwise a branded initial. */
export function Avatar({ name, url, className, rounded = "rounded-2xl", testid }: { name: string; url?: string | null; className?: string; rounded?: string; testid?: string }) {
  const src = mediaSrc(url);
  if (src) return <img src={src} alt={name} data-testid={testid} className={cx("shrink-0 bg-white object-cover", rounded, className)} />;
  return <div data-testid={testid} className={cx("grid shrink-0 place-items-center bg-gradient-to-br from-brand-500 via-brand-400 to-coral-400 font-display font-bold text-white", rounded, className)}>{(name || "?").slice(0, 1).toUpperCase()}</div>;
}
