"use client";
import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Trash2, UserPlus } from "lucide-react";
import { useToast } from "@/components/providers";
import { api, ApiError } from "@/lib/api";
import { Badge, Button, Card, Input, PageHeader, Select, Skeleton } from "@/components/ui";

const ROLE_OPTS = [{ value: "manager", label: "Manager" }, { value: "admin", label: "Admin" }, { value: "viewer", label: "Viewer" }];

/** T43: brand team and agency access. */
export default function Team() {
  const qc = useQueryClient();
  const toast = useToast();
  const q = useQuery({ queryKey: ["team"], queryFn: () => api<any>("/team") });
  const [f, setF] = useState({ phone: "", role: "manager" });
  const done = (msg: string) => ({ onSuccess: (v: any) => { qc.setQueryData(["team"], { ...v, you: q.data?.you }); toast("ok", msg); }, onError: (e: unknown) => toast("err", (e as ApiError).message) });
  const invite = useMutation({ mutationFn: () => api("/team/invites", { body: f }), ...done("Invitation sent — they accept after signing in with that number") });
  const setRole = useMutation({ mutationFn: ({ id, role }: { id: string; role: string }) => api(`/team/members/${id}`, { method: "PUT", body: { role } }), ...done("Role updated") });
  const remove = useMutation({ mutationFn: (id: string) => api(`/team/members/${id}`, { method: "DELETE" }), ...done("Removed from the team") });
  if (q.isLoading) return <Skeleton className="h-96" />;
  const t = q.data;
  const canManage = t.you === "owner" || t.you === "admin";
  return (
    <div>
      <PageHeader title="Team" subtitle="Invite colleagues or your agency by phone. Everyone signs in with their own number; every action is recorded against the person who did it." />
      <div className="grid gap-6 lg:grid-cols-[1.3fr_1fr]">
        <Card className="p-5" data-testid="team-members">
          <ul className="divide-y divide-line">
            <li className="flex items-center justify-between py-3 text-[14px]"><span><span className="font-semibold">{t.owner.name}</span> <span className="text-muted">{t.owner.phone}</span></span><Badge tone="brand">Owner</Badge></li>
            {t.members.map((m: any) => (
              <li key={m.id} className="flex flex-wrap items-center justify-between gap-2 py-3 text-[14px]" data-testid="team-member">
                <span><span className="font-semibold">{m.name ?? "Invited"}</span> <span className="text-muted">{m.phone}</span>{m.status === "invited" && <Badge tone="amber" className="ml-2">Waiting to accept</Badge>}</span>
                {canManage ? (
                  <span className="flex items-center gap-2">
                    <select aria-label={`Role for ${m.phone}`} value={m.role} onChange={(e) => setRole.mutate({ id: m.id, role: e.target.value })} className="h-9 rounded-lg border border-line px-2 text-[13px]">{ROLE_OPTS.map((o) => <option key={o.value} value={o.value}>{o.label}</option>)}</select>
                    <Button size="sm" variant="ghost" aria-label={`Remove ${m.phone}`} onClick={() => remove.mutate(m.id)}><Trash2 className="h-4 w-4" /></Button>
                  </span>
                ) : <Badge className="capitalize">{m.role}</Badge>}
              </li>
            ))}
          </ul>
        </Card>
        <div className="space-y-4">
          {canManage ? (
            <Card className="space-y-3 p-5" data-testid="team-invite-form">
              <h2 className="flex items-center gap-2 font-display text-[16px] font-semibold"><UserPlus className="h-4 w-4 text-brand-600" />Invite a teammate or agency</h2>
              <Input label="Mobile number" name="team_phone" placeholder="98765 43210" value={f.phone} onChange={(e) => setF({ ...f, phone: e.target.value })} />
              <Select label="Role" name="team_role" value={f.role} onChange={(e) => setF({ ...f, role: e.target.value })} options={ROLE_OPTS} />
              <div className="flex justify-end"><Button onClick={() => invite.mutate()} loading={invite.isPending} disabled={f.phone.replace(/\D/g, "").length < 10}>Send invite</Button></div>
            </Card>
          ) : <Card className="p-5 text-[13.5px]">You are a <span className="font-semibold">{t.you}</span> on this team. Only the owner or an admin can change the team.</Card>}
          <Card className="space-y-2 p-5 text-[13px]">
            {Object.entries(t.roles).map(([k, v]) => <p key={k}><span className="font-semibold capitalize">{k}:</span> {v as string}</p>)}
            <p className="text-muted">Agencies: one person can join many brands and switch between them from the profile menu.</p>
          </Card>
        </div>
      </div>
    </div>
  );
}
