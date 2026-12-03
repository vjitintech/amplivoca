"use client";
import { useRouter } from "next/navigation";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Bell } from "lucide-react";
import { api } from "@/lib/api";
import { ago } from "@/components/features/notification-bell";
import { Button, Card, cx, EmptyState, PageHeader, Skeleton } from "@/components/ui";

export default function Notifications() {
  const qc = useQueryClient();
  const router = useRouter();
  const q = useQuery({ queryKey: ["notifs-all"], queryFn: () => api<any>("/notifications") });
  const refresh = () => { qc.invalidateQueries({ queryKey: ["notifs-all"] }); qc.invalidateQueries({ queryKey: ["notif-count"] }); };
  const readAll = useMutation({ mutationFn: () => api("/notifications/read-all", { body: {} }), onSuccess: refresh });
  if (q.isLoading) return <Skeleton className="h-96" />;
  const items = q.data.items as any[];
  return (
    <div>
      <PageHeader title="Notifications" subtitle="Offers, payments, drafts, checks and results — everything that needs you, in one place." actions={q.data.unread > 0 ? <Button size="sm" variant="secondary" onClick={() => readAll.mutate()}>Mark all read</Button> : undefined} />
      {items.length === 0 ? <EmptyState icon={<Bell />} title="Nothing yet" body="You'll see invitations, offers, payments and reviews here." /> : (
        <Card className="divide-y divide-line" data-testid="notif-list">
          {items.map((n) => (
            <button key={n.id} onClick={async () => { if (!n.read) await api(`/notifications/${n.id}/read`, { body: {} }); refresh(); if (n.link) router.push(n.link); }} className={cx("flex w-full gap-3 px-5 py-3.5 text-left hover:bg-canvas", !n.read && "bg-brand-50/40")}>
              <span className={cx("mt-1.5 h-2 w-2 shrink-0 rounded-full", n.read ? "bg-slate-200" : "bg-brand-600")} />
              <span className="min-w-0 flex-1"><span className="block text-[14px] font-medium">{n.title}</span>{n.body && <span className="block text-[13px] text-muted">{n.body}</span>}</span>
              <span className="shrink-0 text-[12px] text-muted">{ago(n.created_at)}</span>
            </button>
          ))}
        </Card>
      )}
    </div>
  );
}
