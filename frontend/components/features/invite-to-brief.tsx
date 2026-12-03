"use client";
import { useState } from "react";
import Link from "next/link";
import { useMutation, useQuery } from "@tanstack/react-query";
import { Send } from "lucide-react";
import { useSession, useToast } from "@/components/providers";
import { activeProfile, api, ApiError } from "@/lib/api";
import { Button } from "@/components/ui";

/** Lets a brand invite the creator it is viewing to one of its open briefs. */
export function InviteToBrief({ creatorProfile, creatorName }: { creatorProfile: string; creatorName: string }) {
  const { session } = useSession();
  const toast = useToast();
  const isBrand = activeProfile(session)?.role === "business";
  const [open, setOpen] = useState(false);
  const [brief, setBrief] = useState("");
  const [msg, setMsg] = useState("");
  const briefs = useQuery({ queryKey: ["briefs"], queryFn: () => api<any>("/briefs"), enabled: isBrand && open });
  const openBriefs = (briefs.data?.items ?? []).filter((b: any) => b.status === "open");
  const m = useMutation({
    mutationFn: () => api(`/briefs/${brief || openBriefs[0]?.id}/invitations`, { body: { creator_profile: creatorProfile, message: msg } }),
    onSuccess: () => { toast("ok", `Invitation sent to ${creatorName}`); setOpen(false); setMsg(""); },
    onError: (e) => toast("err", (e as ApiError).message),
  });
  if (!isBrand) return null;
  return (
    <div className="relative">
      <Button size="sm" onClick={() => setOpen(!open)} data-testid="invite-to-brief"><Send className="h-3.5 w-3.5" /> Invite to a brief</Button>
      {open && (
        <div className="fixed inset-x-4 bottom-4 z-40 rounded-2xl border border-line bg-white p-4 shadow-[var(--shadow-lift)] animate-rise sm:absolute sm:inset-x-auto sm:bottom-auto sm:right-0 sm:top-11 sm:z-20 sm:w-80">
          {briefs.isLoading ? <p className="text-[13px] text-muted">Loading your briefs…</p> : openBriefs.length === 0 ? (
            <p className="text-[13.5px] text-slate-700">You have no open briefs yet. <Link href="/briefs/new" className="font-semibold text-brand-700 underline">Create a brief</Link> first, then invite {creatorName}.</p>
          ) : (
            <>
              <label className="text-[13px] font-medium text-slate-700" htmlFor="itb-brief">Brief</label>
              <select id="itb-brief" value={brief || openBriefs[0].id} onChange={(e) => setBrief(e.target.value)} className="mt-1.5 h-10 w-full rounded-xl border border-line bg-white px-2.5 text-[14px]">
                {openBriefs.map((b: any) => <option key={b.id} value={b.id}>{b.title}</option>)}
              </select>
              <label className="mt-3 block text-[13px] font-medium text-slate-700" htmlFor="itb-msg">Message to {creatorName}</label>
              <textarea id="itb-msg" value={msg} onChange={(e) => setMsg(e.target.value)} rows={3} placeholder="Short intro — chat opens after they accept." className="mt-1.5 w-full rounded-xl border border-line p-2.5 text-[14px] outline-none focus:border-brand-400 focus:ring-4 focus:ring-brand-100" />
              <div className="mt-3 flex justify-end gap-2"><Button size="sm" variant="ghost" onClick={() => setOpen(false)}>Cancel</Button><Button size="sm" onClick={() => m.mutate()} loading={m.isPending}>Send invitation</Button></div>
            </>
          )}
        </div>
      )}
    </div>
  );
}
