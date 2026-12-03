"use client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { UsersRound } from "lucide-react";
import { useToast } from "@/components/providers";
import { api, ApiError, getSession, setSession } from "@/lib/api";
import { Button, Card } from "@/components/ui";

/** T43: invitations to join a brand's team, shown to the invited phone number. */
export function TeamInvites() {
  const qc = useQueryClient();
  const toast = useToast();
  const q = useQuery({ queryKey: ["team-invites"], queryFn: () => api<any>("/me/team-invites") });
  const answer = useMutation({
    mutationFn: ({ id, accept }: { id: string; accept: boolean }) => api<any>(`/team-invites/${id}/answer`, { body: { accept } }),
    onSuccess: (me, v) => {
      const s = getSession();
      if (s) setSession({ ...s, profiles: me.profiles });
      qc.invalidateQueries({ queryKey: ["team-invites"] });
      toast("ok", v.accept ? "Joined — switch to the brand from your profile menu" : "Invitation declined");
    },
    onError: (e) => toast("err", (e as ApiError).message),
  });
  const items = (q.data?.items ?? []) as any[];
  if (!items.length) return null;
  return (
    <div className="mb-6 space-y-3" data-testid="team-invites">
      {items.map((i) => (
        <Card key={i.id} className="flex flex-wrap items-center justify-between gap-3 border-brand-200 bg-brand-50/50 p-4">
          <div className="flex items-center gap-3"><UsersRound className="h-5 w-5 text-brand-600" /><div><div className="text-[14px] font-semibold">{i.brand} invited you to their team</div><div className="text-[12.5px] capitalize text-muted">Role: {i.role}</div></div></div>
          <div className="flex gap-2"><Button size="sm" variant="ghost" onClick={() => answer.mutate({ id: i.id, accept: false })}>Decline</Button><Button size="sm" onClick={() => answer.mutate({ id: i.id, accept: true })} loading={answer.isPending}>Join team</Button></div>
        </Card>
      ))}
    </div>
  );
}
