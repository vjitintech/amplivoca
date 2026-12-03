"use client";
import { useRouter } from "next/navigation";
import { TeamInvites } from "@/components/features/team-invites";
import { useState } from "react";
import { motion } from "framer-motion";
import { Building2, Check, ClipboardCheck, Megaphone, Users } from "lucide-react";
import { Logo } from "@/components/brand";
import { Button, cx } from "@/components/ui";
import { api, ApiError, getSession, Session, setSession } from "@/lib/api";
import { useToast } from "@/components/providers";

const ROLES = [
  { role: "business", title: "Brand — products or services", body: "Companies, startups, small businesses, solo professionals, NGOs and agencies. Publish briefs, find creators, run campaigns and learn from customers.", icon: <Building2 /> },
  { role: "creator", title: "Creator or influencer", body: "Showcase your platforms and audience. Get paid for agreed deliverables.", icon: <Megaphone /> },
  { role: "lead", title: "Campaign lead", body: "Individual, community or agency. Recruit participants and deliver campaigns.", icon: <Users /> },
  { role: "participant", title: "Tester or participant", body: "Try products, complete tasks and give honest feedback. Paid for completion.", icon: <ClipboardCheck /> },
];

export default function Onboarding() {
  const router = useRouter();
  const toast = useToast();
  const existing = new Set((getSession()?.profiles ?? []).map((p) => p.role));
  const [picked, setPicked] = useState<string[]>([]);
  const [adult, setAdult] = useState(false);
  const [busy, setBusy] = useState(false);

  const toggle = (r: string) => setPicked((p) => (p.includes(r) ? p.filter((x) => x !== r) : [...p, r]));
  const needsAdult = picked.includes("participant");

  async function finish() {
    setBusy(true);
    try {
      for (const role of picked) await api("/me/profiles", { body: { role } });
      const me = await api<Omit<Session, "access_token" | "refresh_token">>("/me");
      const s = getSession()!;
      const first = me.profiles.find((p) => p.role === picked[0]);
      setSession({ ...s, ...me, active_profile: first?.id ?? s.active_profile });
      toast("ok", `Profile${picked.length > 1 ? "s" : ""} created`);
      router.push("/dashboard");
    } catch (e) {
      toast("err", (e as ApiError).message);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="bg-mesh min-h-screen px-5 py-8">
      <div className="mx-auto max-w-4xl">
        <Logo />
        <motion.div initial={{ opacity: 0, y: 12 }} animate={{ opacity: 1, y: 0 }} className="mt-12">
          <h1 className="font-display text-[34px] font-bold leading-tight">How will you use Amplivoca?</h1>
          <p className="mt-2 text-[16px] text-muted">Pick one or more. One account can hold several roles — switch any time.</p>
        </motion.div>
        <div className="mt-6"><TeamInvites /></div>
        <div className="mt-8 grid gap-4 sm:grid-cols-2">
          {ROLES.map((r, i) => {
            const has = existing.has(r.role);
            const on = picked.includes(r.role);
            return (
              <motion.button
                key={r.role}
                data-testid={`role-${r.role}`}
                disabled={has}
                onClick={() => toggle(r.role)}
                initial={{ opacity: 0, y: 12 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ delay: i * 0.05 }}
                className={cx(
                  "relative rounded-[20px] border-2 bg-white p-6 text-left transition-all duration-200 hover:-translate-y-0.5",
                  on ? "border-brand-500 shadow-[var(--shadow-lift)]" : "border-transparent shadow-[var(--shadow-soft)] hover:border-brand-200",
                  has && "cursor-not-allowed opacity-60",
                )}
              >
                <span className={cx("grid h-11 w-11 place-items-center rounded-2xl [&>svg]:h-5 [&>svg]:w-5", on ? "bg-brand-600 text-white" : "bg-brand-50 text-brand-600")}>{r.icon}</span>
                <div className="mt-4 font-display text-[18px] font-semibold">{r.title}</div>
                <p className="mt-1 text-[14px] text-muted">{r.body}</p>
                {(on || has) && <span className="absolute right-5 top-5 grid h-6 w-6 place-items-center rounded-full bg-brand-600 text-white"><Check className="h-3.5 w-3.5" /></span>}
                {has && <span className="mt-3 block text-[12.5px] font-medium text-brand-700">Already added</span>}
              </motion.button>
            );
          })}
        </div>
        {needsAdult && (
          <label className="mt-6 flex items-start gap-3 rounded-2xl border border-line bg-white p-4 text-[14px]">
            <input type="checkbox" checked={adult} onChange={(e) => setAdult(e.target.checked)} className="mt-1 h-4 w-4 accent-brand-600" data-testid="adult-confirm" />
            <span>I confirm I am 18 or older. Paid tasks are open to adults only during the pilot.</span>
          </label>
        )}
        <div className="mt-8 flex justify-end">
          <Button size="lg" onClick={finish} loading={busy} disabled={picked.length === 0 || (needsAdult && !adult)}>Continue</Button>
        </div>
      </div>
    </div>
  );
}
