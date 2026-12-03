"use client";
import Link from "next/link";
import { TeamInvites } from "@/components/features/team-invites";
import { GrowthLoop } from "@/components/features/growth-loop";
import { useQuery } from "@tanstack/react-query";
import { motion } from "framer-motion";
import { ArrowRight, BellRing, CheckCircle2, Circle, PartyPopper } from "lucide-react";
import { useSession } from "@/components/providers";
import { activeProfile, api } from "@/lib/api";
import { Card, cx, inr, PageHeader, Skeleton, Stat, StatusBadge } from "@/components/ui";

export default function Dashboard() {
  const { session } = useSession();
  const p = activeProfile(session);
  const q = useQuery({ queryKey: ["dashboard", p?.id], queryFn: () => api<any>("/dashboard"), enabled: !!p });
  const hour = new Date().getHours();
  const greet = hour < 12 ? "Good morning" : hour < 17 ? "Good afternoon" : "Good evening";
  const setup = q.data?.setup ?? [];
  const doneCount = setup.filter((s: any) => s.done).length;
  return (
    <div>
      <PageHeader title={`${greet}, ${session?.account.display_name.split(" ")[0]}`} subtitle={q.data?.actions?.length ? "Here is what needs your attention today." : "You're all caught up."} actions={p ? <StatusBadge status={p.verification_status} /> : undefined} />
      <TeamInvites />
      {!p ? null : q.isLoading ? (
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">{[0, 1, 2, 3].map((i) => <Skeleton key={i} className="h-28" />)}</div>
      ) : (
        <>
          {p.role === "business" && <GrowthLoop compact />}
          <div className={cx("grid grid-cols-2 gap-3 sm:gap-4", q.data.stats.length === 4 ? "lg:grid-cols-4" : "lg:grid-cols-3")} data-testid="stats">
            {q.data.stats.map((s: any, i: number) => (
              <motion.div key={s.label} initial={{ opacity: 0, y: 10 }} animate={{ opacity: 1, y: 0 }} transition={{ delay: i * 0.05, duration: 0.35 }}>
                <Stat label={s.label} value={s.kind === "money" ? inr(s.value) : s.value} />
              </motion.div>
            ))}
          </div>
          <div className="mt-6 grid gap-6 lg:grid-cols-[1.4fr_1fr]">
            <Card className="p-6" data-testid="actions">
              <h2 className="flex items-center gap-2 font-display text-[18px] font-semibold"><BellRing className="h-5 w-5 text-brand-600" />Next actions</h2>
              {q.data.actions.length === 0 ? (
                <div className="mt-6 flex flex-col items-center py-6 text-center text-muted"><PartyPopper className="h-8 w-8 text-brand-400" /><p className="mt-2 text-[14px]">Nothing waiting on you right now.</p></div>
              ) : (
                <ul className="mt-3 divide-y divide-line">
                  {q.data.actions.map((a: any) => (
                    <li key={a.label}><Link href={a.href} className="group flex items-center gap-3 py-3.5 text-[14.5px]"><span className="grid h-7 min-w-7 place-items-center rounded-full bg-brand-600 px-2 text-[12px] font-bold text-white tabular">{a.count}</span><span className="flex-1">{a.label.replace(/^\d+ /, "")}</span><ArrowRight className="h-4 w-4 text-muted transition group-hover:translate-x-0.5 group-hover:text-brand-600" /></Link></li>
                  ))}
                </ul>
              )}
            </Card>
            {setup.length > 0 && (
              <Card className="p-6" data-testid="setup">
                <div className="flex items-center justify-between"><h2 className="font-display text-[18px] font-semibold">Get set up</h2><span className="text-[13px] font-medium text-muted tabular">{doneCount}/{setup.length}</span></div>
                <div className="mt-3 h-1.5 overflow-hidden rounded-full bg-slate-100"><motion.div initial={{ width: 0 }} animate={{ width: `${(doneCount / setup.length) * 100}%` }} transition={{ duration: 0.6 }} className="h-full rounded-full bg-gradient-to-r from-brand-600 to-emerald-500" /></div>
                <ul className="mt-3 divide-y divide-line">
                  {setup.map((s: any) => (
                    <li key={s.label}><Link href={s.href} className="group flex items-center gap-3 py-3 text-[14.5px]">{s.done ? <CheckCircle2 className="h-5 w-5 text-emerald-600" /> : <Circle className="h-5 w-5 text-slate-300" />}<span className={cx("flex-1", s.done && "text-muted line-through")}>{s.label}</span>{!s.done && <ArrowRight className="h-4 w-4 text-muted group-hover:text-brand-600" />}</Link></li>
                  ))}
                </ul>
              </Card>
            )}
          </div>
        </>
      )}
    </div>
  );
}
