"use client";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useEffect, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Bell, CheckCheck } from "lucide-react";
import { api } from "@/lib/api";
import { cx } from "@/components/ui";

export function ago(iso: string) {
  const s = (Date.now() - new Date(iso).getTime()) / 1000;
  if (s < 60) return "just now";
  if (s < 3600) return `${Math.floor(s / 60)} min ago`;
  if (s < 86400) return `${Math.floor(s / 3600)} h ago`;
  return new Date(iso).toLocaleDateString("en-IN", { day: "numeric", month: "short" });
}

/** T36: bell with unread count; checks every 30 seconds and whenever the tab regains focus. */
export function NotificationBell({ profileId, align = "left" }: { profileId?: string; align?: "left" | "right" }) {
  const qc = useQueryClient();
  const router = useRouter();
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const count = useQuery({ queryKey: ["notif-count", profileId], queryFn: () => api<{ unread: number }>("/notifications/unread"), enabled: !!profileId, refetchInterval: 30_000, refetchOnWindowFocus: true });
  const list = useQuery({ queryKey: ["notifs", profileId], queryFn: () => api<any>("/notifications"), enabled: open && !!profileId });
  const refresh = () => { qc.invalidateQueries({ queryKey: ["notif-count"] }); qc.invalidateQueries({ queryKey: ["notifs"] }); };
  const readAll = useMutation({ mutationFn: () => api("/notifications/read-all", { body: {} }), onSuccess: refresh });
  useEffect(() => {
    const close = (e: MouseEvent) => { if (box.current && !box.current.contains(e.target as Node)) setOpen(false); };
    document.addEventListener("mousedown", close);
    return () => document.removeEventListener("mousedown", close);
  }, []);
  const unread = count.data?.unread ?? 0;
  const go = async (n: any) => {
    setOpen(false);
    if (!n.read) await api(`/notifications/${n.id}/read`, { body: {} }).catch(() => {});
    refresh();
    if (n.link) router.push(n.link);
  };
  return (
    <div className="relative" ref={box}>
      <button aria-label={`Notifications${unread ? ` (${unread} unread)` : ""}`} data-testid="notif-bell" onClick={() => setOpen((o) => !o)} className="relative grid h-9 w-9 place-items-center rounded-xl text-slate-600 hover:bg-canvas">
        <Bell className="h-[19px] w-[19px]" />
        {unread > 0 && <span data-testid="notif-count" className="absolute -right-0.5 -top-0.5 grid h-[18px] min-w-[18px] place-items-center rounded-full bg-coral-500 px-1 text-[10.5px] font-bold text-white">{unread > 99 ? "99+" : unread}</span>}
      </button>
      {open && (
        <div data-testid="notif-panel" className={cx("absolute z-40 mt-2 w-[min(360px,90vw)] rounded-2xl border border-line bg-white shadow-[var(--shadow-lift)] animate-rise", align === "left" ? "left-0" : "right-0")}>
          <div className="flex items-center justify-between border-b border-line px-4 py-2.5">
            <span className="font-display text-[15px] font-semibold">Notifications</span>
            {unread > 0 && <button onClick={() => readAll.mutate()} className="flex items-center gap-1 text-[12.5px] font-medium text-brand-700"><CheckCheck className="h-4 w-4" />Mark all read</button>}
          </div>
          <ul className="max-h-[60vh] overflow-y-auto">
            {(list.data?.items ?? []).slice(0, 15).map((n: any) => (
              <li key={n.id}>
                <button onClick={() => go(n)} className={cx("flex w-full gap-3 px-4 py-3 text-left hover:bg-canvas", !n.read && "bg-brand-50/50")} data-testid="notif-item">
                  <span className={cx("mt-1.5 h-2 w-2 shrink-0 rounded-full", n.read ? "bg-transparent" : "bg-brand-600")} />
                  <span className="min-w-0">
                    <span className="block text-[13.5px] font-medium text-ink">{n.title}</span>
                    {n.body && <span className="line-clamp-2 block text-[12.5px] text-muted">{n.body}</span>}
                    <span className="block text-[11.5px] text-muted">{ago(n.created_at)}</span>
                  </span>
                </button>
              </li>
            ))}
            {list.data && list.data.items.length === 0 && <li className="px-4 py-6 text-center text-[13px] text-muted">You&apos;re all caught up.</li>}
          </ul>
          <Link href="/notifications" onClick={() => setOpen(false)} className="block border-t border-line px-4 py-2.5 text-center text-[13px] font-medium text-brand-700 hover:bg-canvas">See all</Link>
        </div>
      )}
    </div>
  );
}
