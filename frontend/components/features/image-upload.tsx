"use client";
import { useRef, useState } from "react";
import { Camera } from "lucide-react";
import { useToast } from "@/components/providers";
import { API_BASE, getSession } from "@/lib/api";
import { Button } from "@/components/ui";
import { Avatar } from "./avatar";

/** Resizes in the browser (square crop for photos, fit-inside for logos) and uploads ~50 KB. */
export async function resize(file: File, mode: "cover" | "contain", size = 512): Promise<Blob> {
  const bmp = await createImageBitmap(file);
  const c = document.createElement("canvas");
  c.width = size;
  c.height = size;
  const g = c.getContext("2d")!;
  g.fillStyle = "#ffffff";
  g.fillRect(0, 0, size, size);
  const scale = mode === "cover" ? Math.max(size / bmp.width, size / bmp.height) : Math.min(size / bmp.width, size / bmp.height);
  const w = bmp.width * scale, h = bmp.height * scale;
  g.drawImage(bmp, (size - w) / 2, (size - h) / 2, w, h);
  return await new Promise((res, rej) => c.toBlob((b) => (b ? res(b) : rej(new Error("resize failed"))), "image/jpeg", 0.86));
}

export function ImageUpload({ kind, name, url, onDone, label, hint }: { kind: "avatar" | "logo"; name: string; url?: string | null; onDone: (url: string) => void; label: string; hint: string }) {
  const ref = useRef<HTMLInputElement>(null);
  const toast = useToast();
  const [busy, setBusy] = useState(false);
  async function pick(f?: File) {
    if (!f) return;
    if (!/^image\/(jpeg|png|webp)$/.test(f.type)) return toast("err", "Use a JPEG, PNG or WebP image.");
    if (f.size > 10 * 1024 * 1024) return toast("err", "That image is over 10 MB.");
    setBusy(true);
    try {
      const blob = await resize(f, kind === "avatar" ? "cover" : "contain");
      const s = getSession();
      const r = await fetch(`${API_BASE}/media/${kind}`, {
        method: "POST",
        headers: { "content-type": "image/jpeg", authorization: `Bearer ${s?.access_token}`, ...(s?.active_profile ? { "x-role-profile": s.active_profile } : {}) },
        body: blob,
      });
      const d = await r.json();
      if (!r.ok) throw new Error(d?.error?.message ?? "Upload failed");
      onDone(d.url);
      toast("ok", kind === "avatar" ? "Profile photo updated" : "Logo updated");
    } catch (e) {
      toast("err", (e as Error).message);
    } finally {
      setBusy(false);
      if (ref.current) ref.current.value = "";
    }
  }
  return (
    <div className="flex items-center gap-4" data-testid={`${kind}-upload`}>
      <Avatar name={name} url={url} className={kind === "avatar" ? "h-20 w-20 text-[28px]" : "h-20 w-20 p-1.5 text-[28px] ring-1 ring-line"} rounded={kind === "avatar" ? "rounded-full" : "rounded-2xl"} testid={`${kind}-preview`} />
      <div>
        <div className="text-[14px] font-semibold">{label}</div>
        <p className="mt-0.5 max-w-xs text-[12.5px] text-muted">{hint}</p>
        <input ref={ref} type="file" accept="image/jpeg,image/png,image/webp" className="sr-only" aria-label={label} onChange={(e) => pick(e.target.files?.[0])} />
        <Button type="button" size="sm" variant="secondary" className="mt-2" loading={busy} onClick={() => ref.current?.click()}><Camera className="h-4 w-4" /> {url ? "Change" : "Upload"}</Button>
      </div>
    </div>
  );
}
