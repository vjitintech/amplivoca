"use client";
import Link from "next/link";
import { Avatar } from "@/components/features/avatar";
import { usePathname, useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import { BadgeCheck, BarChart3, Briefcase, ChevronDown, Handshake, Inbox, LayoutDashboard, LogOut, Megaphone, Receipt, Users2, TrendingUp, Bookmark, FileSignature, Repeat, Wallet as WalletIcon, Search, Shield, Sparkles, UserCircle2, Users, ClipboardList } from "lucide-react";
import { Logo } from "@/components/brand";
import { NotificationBell } from "@/components/features/notification-bell";
import { useSession } from "@/components/providers";
import { activeProfile, api, getSession, Session, setSession } from "@/lib/api";
import { cx, StatusBadge } from "@/components/ui";

const ROLE_LABEL: Record<string, string> = { business: "Brand", creator: "Creator", lead: "Campaign lead", participant: "Participant", admin: "Admin" };

const NAV: Record<string, { href: string; label: string; icon: React.ReactNode }[]> = {
  business: [
    { href: "/dashboard", label: "Overview", icon: <LayoutDashboard /> },
    { href: "/growth", label: "Growth loop", icon: <Repeat /> },
    { href: "/creators", label: "Find creators", icon: <Search /> },
    { href: "/shortlists", label: "Shortlists", icon: <Bookmark /> },
    { href: "/briefs", label: "Briefs", icon: <Megaphone /> },
    { href: "/campaigns", label: "Campaigns", icon: <Users /> },
    { href: "/deals", label: "Deal Room", icon: <Handshake /> },
    { href: "/results", label: "Results", icon: <BarChart3 /> },
    { href: "/index-report", label: "India Index", icon: <TrendingUp /> },
    { href: "/wallet", label: "Wallet", icon: <WalletIcon /> },
    { href: "/invoices", label: "Invoices", icon: <Receipt /> },
    { href: "/templates", label: "Templates", icon: <FileSignature /> },
    { href: "/organisation", label: "Organisation", icon: <Briefcase /> },
    { href: "/team", label: "Team", icon: <Users2 /> },
  ],
  creator: [
    { href: "/dashboard", label: "Overview", icon: <LayoutDashboard /> },
    { href: "/profile", label: "My profile", icon: <UserCircle2 /> },
    { href: "/invitations", label: "Invitations", icon: <Inbox /> },
    { href: "/deals", label: "Deal Room", icon: <Handshake /> },
    { href: "/invoices", label: "Payouts", icon: <Receipt /> },
    { href: "/index-report", label: "India Index", icon: <TrendingUp /> },
  ],
  lead: [
    { href: "/dashboard", label: "Overview", icon: <LayoutDashboard /> },
    { href: "/profile", label: "Lead profile", icon: <UserCircle2 /> },
    { href: "/campaigns", label: "Open campaigns", icon: <Megaphone /> },
    { href: "/deals", label: "Deal Room", icon: <Handshake /> },
    { href: "/invoices", label: "Payouts", icon: <Receipt /> },
  ],
  participant: [
    { href: "/dashboard", label: "Overview", icon: <LayoutDashboard /> },
    { href: "/profile", label: "My details", icon: <UserCircle2 /> },
    { href: "/tasks", label: "Tasks", icon: <ClipboardList /> },
  ],
  admin: [
    { href: "/dashboard", label: "Overview", icon: <LayoutDashboard /> },
    { href: "/admin", label: "Verification", icon: <Shield /> },
    { href: "/admin/brands", label: "Brand checks", icon: <Briefcase /> },
    { href: "/admin/ownership", label: "Link checks", icon: <BadgeCheck /> },
    { href: "/admin/disputes", label: "Disputes", icon: <Sparkles /> },
    { href: "/admin/ledger", label: "Ledger", icon: <BarChart3 /> },
  ],
};

export function AppShell({ children }: { children: React.ReactNode }) {
  const { session, ready } = useSession();
  const router = useRouter();
  const path = usePathname();
  const [open, setOpen] = useState(false);

  useEffect(() => {
    if (ready && !session) router.replace("/login");
  }, [ready, session, router]);
  // Keep role statuses fresh (e.g. after an admin approves a profile).
  useEffect(() => {
    if (!ready || !session) return;
    api<{ profiles: Session["profiles"]; account: Session["account"] }>("/me")
      .then((me) => {
        const cur = getSession();
        if (cur && JSON.stringify(cur.profiles) !== JSON.stringify(me.profiles)) setSession({ ...cur, profiles: me.profiles, account: me.account });
      })
      .catch(() => {});
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ready, path]);
  if (!ready || !session) return <div className="grid min-h-screen place-items-center"><div className="skeleton h-10 w-40" /></div>;

  const active = activeProfile(session);
  const role = active?.role ?? "none";
  const nav = NAV[role] ?? [{ href: "/onboarding", label: "Choose a role", icon: <Sparkles /> }];

  function switchTo(id: string) {
    setSession({ ...session!, active_profile: id });
    setOpen(false);
    router.push("/dashboard");
  }

  return (
    <div className="min-h-screen bg-canvas lg:grid lg:grid-cols-[264px_1fr]">
      <aside className="sticky top-0 z-30 hidden h-screen flex-col border-r border-line bg-white px-4 py-5 lg:flex print:!hidden">
        <div className="flex items-center justify-between"><Logo className="px-2" /><NotificationBell profileId={active?.id} /></div>
        <div className="relative mt-6">
          <button data-testid="role-switcher" onClick={() => setOpen((o) => !o)} className="flex w-full items-center gap-3 rounded-2xl border border-line bg-canvas px-3 py-2.5 text-left transition hover:border-brand-300">
            <Avatar name={session.account.display_name} url={session.account.avatar_url} className="h-9 w-9 text-[14px]" rounded="rounded-xl" />
            <span className="min-w-0 flex-1">
              <span className="block truncate text-[14px] font-semibold">{session.account.display_name}</span>
              <span className="block truncate text-[12px] text-muted">{active?.team_role ? `${active.org_name} · ${active.team_role}` : ROLE_LABEL[role] ?? "No role yet"}</span>
            </span>
            <ChevronDown className="h-4 w-4 text-muted" />
          </button>
          {open && (
            <div className="absolute left-0 right-0 z-20 mt-2 rounded-2xl border border-line bg-white p-1.5 shadow-[var(--shadow-lift)] animate-rise">
              {session.profiles.map((p) => (
                <button key={p.id} onClick={() => switchTo(p.id)} className={cx("flex w-full items-center justify-between rounded-xl px-3 py-2 text-[14px] hover:bg-canvas", p.id === active?.id && "bg-brand-50")}>
                  <span>{p.team_role ? `${p.org_name} (${p.team_role})` : ROLE_LABEL[p.role]}</span>
                  <StatusBadge status={p.verification_status} />
                </button>
              ))}
              <Link href="/onboarding" className="block rounded-xl px-3 py-2 text-[13.5px] font-medium text-brand-700 hover:bg-canvas">+ Add another role</Link>
            </div>
          )}
        </div>
        <nav className="mt-6 flex-1 space-y-1">
          {nav.map((n) => {
            const on = path === n.href || (!["/dashboard", "/admin"].includes(n.href) && path.startsWith(n.href + "/"));
            return (
              <Link key={n.href} href={n.href} className={cx("flex items-center gap-3 rounded-xl px-3 py-2.5 text-[14px] font-medium transition [&>svg]:h-[18px] [&>svg]:w-[18px]", on ? "bg-brand-50 text-brand-700" : "text-slate-600 hover:bg-canvas hover:text-ink")}>
                {n.icon}
                {n.label}
              </Link>
            );
          })}
        </nav>
        <button onClick={() => { setSession(null); router.push("/"); }} className="flex items-center gap-3 rounded-xl px-3 py-2.5 text-[14px] font-medium text-slate-500 hover:bg-canvas hover:text-ink">
          <LogOut className="h-[18px] w-[18px]" /> Sign out
        </button>
      </aside>
      <div className="min-w-0">
        <header className="glass sticky top-0 z-20 flex h-14 items-center justify-between border-b border-line px-5 lg:hidden print:!hidden">
          <Logo />
          <div className="flex items-center gap-2"><NotificationBell profileId={active?.id} align="right" />
          <button onClick={() => setOpen((o) => !o)} className="flex items-center gap-1 rounded-lg border border-line px-2.5 py-1 text-[13px] font-medium text-slate-700">{ROLE_LABEL[role] ?? "Menu"}<ChevronDown className="h-3.5 w-3.5" /></button></div>
        </header>
        {open && (
          <div className="border-b border-line bg-white p-3 lg:hidden animate-rise" data-testid="mobile-roles">
            {session.profiles.map((p) => (
              <button key={p.id} onClick={() => switchTo(p.id)} className={cx("flex w-full items-center justify-between rounded-xl px-3 py-2.5 text-[14px]", p.id === active?.id && "bg-brand-50")}>
                <span>{p.team_role ? `${p.org_name} (${p.team_role})` : ROLE_LABEL[p.role]}</span>
                <StatusBadge status={p.verification_status} />
              </button>
            ))}
            <button onClick={() => { setSession(null); router.push("/"); }} className="mt-1 w-full rounded-xl px-3 py-2.5 text-left text-[14px] text-muted">Sign out</button>
          </div>
        )}
        <nav className="flex gap-1 overflow-x-auto border-b border-line bg-white px-3 py-2 lg:hidden">
          {nav.map((n) => (
            <Link key={n.href} href={n.href} className={cx("whitespace-nowrap rounded-lg px-3 py-1.5 text-[13px] font-medium", path === n.href ? "bg-brand-50 text-brand-700" : "text-slate-600")}>{n.label}</Link>
          ))}
        </nav>
        <main className="mx-auto max-w-6xl px-5 py-8 lg:px-10 lg:py-10 animate-rise">{children}</main>
      </div>
    </div>
  );
}
