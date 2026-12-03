"use client";
import { useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Send } from "lucide-react";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { Button, StatusBadge } from "@/components/ui";

export function InviteButton({ briefId, match }: { briefId: string; match: any }) {
  const qc = useQueryClient();
  const toast = useToast();
  const [open, setOpen] = useState(false);
  const [msg, setMsg] = useState("");
  const m = useMutation({
    mutationFn: () => api(`/briefs/${briefId}/invitations`, { body: { creator_profile: match.creator.profile_id, message: msg } }),
    onSuccess: () => { toast("ok", `Invitation sent to ${match.creator.display_name}`); setOpen(false); qc.invalidateQueries({ queryKey: ["matches", briefId] }); qc.invalidateQueries({ queryKey: ["brief", briefId] }); },
    onError: (e) => toast("err", (e as ApiError).message),
  });
  if (match.invitation) return <StatusBadge status={match.invitation} />;
  return (
    <div className="relative">
      <Button size="sm" onClick={() => setOpen(!open)}><Send className="h-3.5 w-3.5" /> Invite</Button>
      {open && (
        <div className="fixed inset-x-4 bottom-4 z-40 rounded-2xl sm:absolute sm:inset-x-auto sm:bottom-auto sm:right-0 sm:top-11 sm:z-20 sm:w-80 border border-line bg-white p-4 shadow-[var(--shadow-lift)] animate-rise">
          <label className="text-[13px] font-medium text-slate-700" htmlFor={`m-${match.creator.profile_id}`}>Message to {match.creator.display_name}</label>
          <textarea id={`m-${match.creator.profile_id}`} value={msg} onChange={(e) => setMsg(e.target.value)} rows={3} placeholder="Short intro — chat opens after they accept." className="mt-1.5 w-full rounded-xl border border-line p-2.5 text-[14px] outline-none focus:border-brand-400 focus:ring-4 focus:ring-brand-100" />
          <div className="mt-3 flex justify-end gap-2"><Button size="sm" variant="ghost" onClick={() => setOpen(false)}>Cancel</Button><Button size="sm" onClick={() => m.mutate()} loading={m.isPending}>Send invitation</Button></div>
        </div>
      )}
    </div>
  );
}
