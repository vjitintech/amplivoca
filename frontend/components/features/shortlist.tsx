"use client";
import { useEffect, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Bookmark, BookmarkCheck, Plus } from "lucide-react";
import { useSession, useToast } from "@/components/providers";
import { activeProfile, api, ApiError } from "@/lib/api";
import { Button } from "@/components/ui";

/** T40: save a creator to one or more named shortlists. */
export function SaveToShortlist({ creatorProfile }: { creatorProfile: string }) {
  const { session } = useSession();
  const isBrand = activeProfile(session)?.role === "business";
  const qc = useQueryClient();
  const toast = useToast();
  const [open, setOpen] = useState(false);
  const [name, setName] = useState("");
  const box = useRef<HTMLDivElement>(null);
  const lists = useQuery({ queryKey: ["shortlists"], queryFn: () => api<any>("/shortlists"), enabled: isBrand });
  useEffect(() => {
    const close = (e: MouseEvent) => { if (box.current && !box.current.contains(e.target as Node)) setOpen(false); };
    document.addEventListener("mousedown", close);
    return () => document.removeEventListener("mousedown", close);
  }, []);
  const refresh = () => qc.invalidateQueries({ queryKey: ["shortlists"] });
  const err = (e: unknown) => toast("err", (e as ApiError).message);
  const toggle = useMutation({
    mutationFn: ({ id, on }: { id: string; on: boolean }) => (on ? api(`/shortlists/${id}/items`, { body: { creator_profile: creatorProfile } }) : api(`/shortlists/${id}/items/${creatorProfile}`, { method: "DELETE" })),
    onSuccess: (_d, v) => { refresh(); toast("ok", v.on ? "Saved to shortlist" : "Removed from shortlist"); },
    onError: err,
  });
  const create = useMutation({
    mutationFn: async () => { const l = await api<any>("/shortlists", { body: { name } }); await api(`/shortlists/${l.id}/items`, { body: { creator_profile: creatorProfile } }); },
    onSuccess: () => { setName(""); refresh(); toast("ok", "Shortlist created"); },
    onError: err,
  });
  if (!isBrand) return null;
  const items = (lists.data?.items ?? []) as any[];
  const saved = items.some((l) => l.members.includes(creatorProfile));
  return (
    <div className="relative" ref={box}>
      <Button size="sm" variant="secondary" onClick={() => setOpen(!open)} data-testid="save-shortlist">{saved ? <BookmarkCheck className="h-4 w-4 text-brand-600" /> : <Bookmark className="h-4 w-4" />}{saved ? "Saved" : "Save"}</Button>
      {open && (
        <div className="absolute right-0 z-30 mt-2 w-72 rounded-2xl border border-line bg-white p-3 shadow-[var(--shadow-lift)] animate-rise" data-testid="shortlist-panel">
          <div className="text-[13px] font-semibold">Save to shortlist</div>
          <ul className="mt-2 max-h-48 space-y-1 overflow-y-auto">
            {items.map((l) => {
              const on = l.members.includes(creatorProfile);
              return <li key={l.id}><label className="flex items-center gap-2 rounded-lg px-1 py-1 text-[13.5px] hover:bg-canvas"><input type="checkbox" aria-label={`Shortlist ${l.name}`} checked={on} onChange={() => toggle.mutate({ id: l.id, on: !on })} />{l.name}<span className="ml-auto text-[12px] text-muted">{l.count}</span></label></li>;
            })}
            {items.length === 0 && <li className="text-[12.5px] text-muted">No shortlists yet.</li>}
          </ul>
          <div className="mt-2 flex gap-1.5 border-t border-line pt-2"><input aria-label="New shortlist name" value={name} onChange={(e) => setName(e.target.value)} placeholder="New list, e.g. Diwali food creators" className="h-8 flex-1 rounded-lg border border-line px-2 text-[13px]" /><Button size="sm" onClick={() => create.mutate()} disabled={name.trim().length < 2} loading={create.isPending}><Plus className="h-4 w-4" /></Button></div>
        </div>
      )}
    </div>
  );
}
