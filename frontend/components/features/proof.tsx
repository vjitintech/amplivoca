"use client";
import { useEffect, useRef, useState } from "react";
import { Camera, CheckCircle2, Receipt } from "lucide-react";
import { useToast } from "@/components/providers";
import { activeProfile, API_BASE, getSession } from "@/lib/api";
import { Button } from "@/components/ui";
import { resize } from "./image-upload";

function authHeaders(): Record<string, string> {
  const s = getSession();
  const h: Record<string, string> = {};
  if (s) {
    h.authorization = `Bearer ${s.access_token}`;
    const p = activeProfile(s);
    if (p) h["x-role-profile"] = p.id;
  }
  return h;
}

/** T34: participant adds a receipt or a photo of the product in use (resized in the browser, kept private). */
export function ProofUpload({ pid, kind, has, onDone }: { pid: string; kind: "receipt" | "photo"; has: boolean; onDone: () => void }) {
  const ref = useRef<HTMLInputElement>(null);
  const toast = useToast();
  const [busy, setBusy] = useState(false);
  async function pick(f?: File) {
    if (!f) return;
    if (!/^image\/(jpeg|png|webp)$/.test(f.type)) return toast("err", "Use a JPEG, PNG or WebP image.");
    setBusy(true);
    try {
      const blob = await resize(f, "contain", 1024);
      const r = await fetch(`${API_BASE}/participations/${pid}/proof`, { method: "POST", headers: authHeaders(), body: blob });
      const d = await r.json();
      if (!r.ok) throw new Error(d?.error?.message ?? "Upload failed");
      toast(d.reused ? "err" : "ok", d.reused ? "This image was already used by someone else — the lead will review it." : "Proof added");
      onDone();
    } catch (e: any) {
      toast("err", e.message);
    } finally {
      setBusy(false);
    }
  }
  const label = kind === "receipt" ? "purchase receipt" : "photo of the product in use";
  return (
    <div className="flex flex-wrap items-center gap-3 rounded-xl border border-dashed border-line bg-white p-3" data-testid="proof-upload">
      {kind === "receipt" ? <Receipt className="h-5 w-5 text-brand-600" /> : <Camera className="h-5 w-5 text-brand-600" />}
      <div className="flex-1 text-[13.5px]">
        <div className="font-medium">Proof of use: add a {label}</div>
        <div className="text-[12px] text-muted">Only you, the campaign lead and the brand can see it. Cover any card numbers.</div>
      </div>
      {has && <span className="flex items-center gap-1 text-[13px] font-medium text-emerald-700" data-testid="proof-added"><CheckCircle2 className="h-4 w-4" />Added</span>}
      <input ref={ref} type="file" accept="image/jpeg,image/png,image/webp" className="hidden" aria-label="Proof image" onChange={(e) => pick(e.target.files?.[0])} />
      <Button size="sm" variant="secondary" loading={busy} onClick={() => ref.current?.click()}>{has ? "Replace" : "Upload"}</Button>
    </div>
  );
}

/** Private proof image, fetched with the signed-in session. */
export function ProofImage({ pid }: { pid: string }) {
  const [url, setUrl] = useState<string | null>(null);
  useEffect(() => {
    let u: string | null = null;
    fetch(`${API_BASE}/participations/${pid}/proof`, { headers: authHeaders() })
      .then((r) => (r.ok ? r.blob() : null))
      .then((b) => { if (b) { u = URL.createObjectURL(b); setUrl(u); } })
      .catch(() => {});
    return () => { if (u) URL.revokeObjectURL(u); };
  }, [pid]);
  if (!url) return null;
  // eslint-disable-next-line @next/next/no-img-element
  return <a href={url} target="_blank" rel="noopener noreferrer"><img src={url} alt="Proof of use" data-testid="proof-image" className="h-20 w-20 rounded-lg border border-line object-cover" /></a>;
}
