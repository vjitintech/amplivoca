"use client";
import Link from "next/link";
import { ArrowRight, CheckCircle2, Circle } from "lucide-react";
import { useSession } from "@/components/providers";
import { activeProfile } from "@/lib/api";
import { Card, PageHeader, StatusBadge } from "@/components/ui";

const STEPS: Record<string, { label: string; href: string }[]> = {
  business: [
    { label: "Register your organisation for verification", href: "/organisation" },
    { label: "Publish your first brief", href: "/briefs/new" },
    { label: "Create a campaign", href: "/campaigns/new" },
  ],
  creator: [
    { label: "Complete your creator profile", href: "/profile" },
    { label: "Add your social accounts", href: "/profile" },
    { label: "Respond to invitations", href: "/invitations" },
  ],
  lead: [
    { label: "Describe your coverage and capacity", href: "/profile" },
    { label: "Apply to an open campaign", href: "/campaigns" },
  ],
  participant: [
    { label: "Add your city, languages and devices", href: "/profile" },
    { label: "Join an available task", href: "/tasks" },
  ],
  admin: [{ label: "Review pending verifications", href: "/admin" }],
};

export default function Dashboard() {
  const { session } = useSession();
  const p = activeProfile(session);
  const hour = new Date().getHours();
  const greet = hour < 12 ? "Good morning" : hour < 17 ? "Good afternoon" : "Good evening";
  return (
    <div>
      <PageHeader title={`${greet}, ${session?.account.display_name.split(" ")[0]}`} subtitle="Here is what needs your attention today." />
      <div className="grid gap-6 lg:grid-cols-[1.4fr_1fr]">
        <Card className="p-6">
          <div className="flex items-center justify-between">
            <h2 className="font-display text-[18px] font-semibold">Get set up</h2>
            {p && <StatusBadge status={p.verification_status} />}
          </div>
          <ul className="mt-4 divide-y divide-line">
            {(STEPS[p?.role ?? ""] ?? []).map((s, i) => (
              <li key={s.label}>
                <Link href={s.href} className="group flex items-center gap-3 py-3.5 text-[14.5px]">
                  {i === 0 ? <CheckCircle2 className="h-5 w-5 text-brand-600" /> : <Circle className="h-5 w-5 text-slate-300" />}
                  <span className="flex-1">{s.label}</span>
                  <ArrowRight className="h-4 w-4 text-muted transition group-hover:translate-x-0.5 group-hover:text-brand-600" />
                </Link>
              </li>
            ))}
          </ul>
        </Card>
        <Card className="p-6" data-testid="roles-card">
          <h2 className="font-display text-[18px] font-semibold">Your roles</h2>
          <ul className="mt-4 space-y-3">
            {session?.profiles.map((r) => (
              <li key={r.id} className="flex items-center justify-between text-[14.5px]">
                <span className="capitalize">{r.role}</span>
                <StatusBadge status={r.verification_status} />
              </li>
            ))}
          </ul>
          <Link href="/onboarding" className="mt-5 inline-block text-[13.5px] font-semibold text-brand-700 hover:underline">+ Add another role</Link>
        </Card>
      </div>
    </div>
  );
}
