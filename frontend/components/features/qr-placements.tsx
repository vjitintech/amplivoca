"use client";
import { useEffect, useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import QRCode from "qrcode";
import { Download, QrCode } from "lucide-react";
import { useToast } from "@/components/providers";
import { API_BASE, api, ApiError } from "@/lib/api";
import { Button } from "@/components/ui";

function Qr({ url, label }: { url: string; label: string }) {
  const [src, setSrc] = useState("");
  useEffect(() => { QRCode.toDataURL(url, { width: 512, margin: 2, errorCorrectionLevel: "M" }).then(setSrc).catch(() => setSrc("")); }, [url]);
  if (!src) return null;
  return (
    <div className="flex flex-col items-center gap-1">
      {/* eslint-disable-next-line @next/next/no-img-element */}
      <img src={src} alt={`QR code for ${label}`} className="h-24 w-24 rounded-lg border border-line bg-white" data-testid="qr-image" />
      <a href={src} download={`amplivoca-qr-${label.toLowerCase().replace(/[^a-z0-9]+/g, "-")}.png`} className="flex items-center gap-1 text-[12px] font-medium text-brand-700"><Download className="h-3.5 w-3.5" />PNG</a>
    </div>
  );
}

/** T41: offline QR codes — one per placement (poster, counter, pack, event) — each with its own scan count. */
export function QrPlacements({ dealId, isBrand, placements }: { dealId: string; isBrand: boolean; placements: any[] }) {
  const qc = useQueryClient();
  const toast = useToast();
  const [label, setLabel] = useState("");
  const add = useMutation({
    mutationFn: () => api(`/deals/${dealId}/placements`, { body: { label } }),
    onSuccess: (v: any) => { qc.setQueryData(["results", dealId], v); setLabel(""); toast("ok", "QR code ready to print"); },
    onError: (e) => toast("err", (e as ApiError).message),
  });
  return (
    <div className="mt-5 border-t border-line pt-4" data-testid="qr-placements">
      <div className="flex items-center gap-2 text-[14px] font-semibold"><QrCode className="h-4 w-4 text-brand-600" />Offline QR codes</div>
      <p className="mt-0.5 text-[12.5px] text-muted">Print one QR per place — store counter, poster, pack insert, event stall — to see which offline spot brings people in. Scans open the same page, tagged as QR in your own analytics.</p>
      <ul className="mt-3 grid gap-3 sm:grid-cols-2">
        {placements.map((p) => (
          <li key={p.id} className="flex items-center gap-3 rounded-xl border border-line p-3" data-testid="qr-placement">
            <Qr url={`${API_BASE}${p.path}`} label={p.label} />
            <div className="min-w-0 flex-1">
              <div className="truncate text-[13.5px] font-semibold">{p.label}</div>
              <div className="font-display text-[20px] font-bold tabular">{p.scans}<span className="ml-1 text-[12px] font-normal text-muted">scans</span></div>
              {p.filtered > 0 && <div className="text-[11.5px] text-muted">{p.filtered} repeat/bot not counted</div>}
            </div>
          </li>
        ))}
      </ul>
      {isBrand && (
        <div className="mt-3 flex gap-2">
          <input aria-label="QR placement name" value={label} onChange={(e) => setLabel(e.target.value)} placeholder="e.g. Store counter, Ameerpet" className="h-9 flex-1 rounded-xl border border-line px-3 text-[13.5px]" />
          <Button size="sm" variant="secondary" onClick={() => add.mutate()} loading={add.isPending} disabled={label.trim().length < 2}>Add QR code</Button>
        </div>
      )}
    </div>
  );
}
