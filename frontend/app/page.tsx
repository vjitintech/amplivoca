"use client";
import Link from "next/link";
import { motion } from "framer-motion";
import { useEffect, useState } from "react";
import { ArrowRight, BadgeCheck, Handshake, LineChart, Megaphone, ShieldCheck, Sparkles, Users, Wallet, ClipboardCheck } from "lucide-react";
import { Logo } from "@/components/brand";
import { Button, Card, MoneyBreakdown } from "@/components/ui";
import { API_BASE } from "@/lib/api";

const fade = { initial: { opacity: 0, y: 16 }, whileInView: { opacity: 1, y: 0 }, viewport: { once: true, margin: "-60px" }, transition: { duration: 0.5, ease: [0.2, 0.8, 0.2, 1] as const } };

export default function Landing() {
  const [amount, setAmount] = useState(50000);
  const [fees, setFees] = useState<{ base: number; platform_fee: number; gst: number; total_charged: number } | null>(null);
  const [apiOk, setApiOk] = useState<boolean | null>(null);

  useEffect(() => {
    fetch(`${API_BASE}/health`).then((r) => setApiOk(r.ok)).catch(() => setApiOk(false));
  }, []);
  useEffect(() => {
    const t = setTimeout(() => {
      fetch(`${API_BASE}/fees/preview?amount=${Math.max(0, Math.round(amount * 100))}&fee_bps=1000`)
        .then((r) => r.json())
        .then(setFees)
        .catch(() => setFees(null));
    }, 180);
    return () => clearTimeout(t);
  }, [amount]);

  return (
    <div className="bg-mesh min-h-screen">
      <header className="glass sticky top-0 z-30 border-b border-white/60">
        <div className="mx-auto flex h-16 max-w-6xl items-center justify-between px-5">
          <Logo />
          <nav className="hidden items-center gap-7 text-[14px] font-medium text-slate-600 md:flex">
            <a href="#divisions" className="hover:text-ink">Marketplaces</a>
            <a href="#how" className="hover:text-ink">How it works</a>
            <a href="#trust" className="hover:text-ink">Trust</a>
            <a href="#pricing" className="hover:text-ink">Pricing</a>
          </nav>
          <div className="flex items-center gap-2">
            <Link href="/login"><Button variant="ghost" size="sm">Sign in</Button></Link>
            <Link href="/login"><Button size="sm">Get started <ArrowRight className="h-4 w-4" /></Button></Link>
          </div>
        </div>
      </header>

      <section className="mx-auto max-w-6xl px-5 pb-20 pt-16 md:pt-24">
        <div className="grid items-center gap-12 md:grid-cols-[1.1fr_0.9fr]">
          <motion.div initial={{ opacity: 0, y: 18 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.6, ease: [0.2, 0.8, 0.2, 1] }}>
            <span className="inline-flex items-center gap-2 rounded-full border border-brand-200 bg-white/80 px-3 py-1 text-[12.5px] font-semibold text-brand-700">
              <Sparkles className="h-3.5 w-3.5" /> Amplify your brand. Hear the truth.
            </span>
            <h1 className="mt-5 font-display text-[44px] font-extrabold leading-[1.08] tracking-[-0.025em] text-ink md:text-[56px]">
              From brand awareness to <span className="bg-gradient-to-r from-brand-600 via-brand-500 to-coral-500 bg-clip-text text-transparent">customer intelligence.</span>
            </h1>
            <p className="mt-5 max-w-xl text-[17px] leading-7 text-slate-600">
              One trusted marketplace to find the right creators, run measurable field campaigns, test products with real people — and learn what customers genuinely think.
            </p>
            <div className="mt-8 flex flex-wrap gap-3">
              <Link href="/login"><Button size="lg">Start as a brand <ArrowRight className="h-4 w-4" /></Button></Link>
              <Link href="/login"><Button size="lg" variant="secondary">Join as creator or lead</Button></Link>
            </div>
            <div className="mt-8 flex items-center gap-5 text-[13px] text-muted">
              <span className="flex items-center gap-1.5"><BadgeCheck className="h-4 w-4 text-emerald-600" /> Verified profiles</span>
              <span className="flex items-center gap-1.5"><ShieldCheck className="h-4 w-4 text-emerald-600" /> Partner-held payments</span>
              <span className="flex items-center gap-1.5" data-testid="api-status">
                <span className={`h-2 w-2 rounded-full ${apiOk ? "bg-emerald-500" : apiOk === false ? "bg-red-500" : "bg-slate-300"}`} />
                {apiOk ? "All systems operational" : apiOk === false ? "API offline" : "Checking…"}
              </span>
            </div>
          </motion.div>

          <motion.div initial={{ opacity: 0, y: 24, scale: 0.98 }} animate={{ opacity: 1, y: 0, scale: 1 }} transition={{ duration: 0.7, delay: 0.1, ease: [0.2, 0.8, 0.2, 1] }}>
            <Card className="relative overflow-hidden p-6 shadow-[var(--shadow-lift)]" id="pricing">
              <div className="absolute -right-16 -top-16 h-40 w-40 rounded-full bg-coral-400/20 blur-2xl" />
              <div className="flex items-center gap-2 text-[13px] font-semibold text-brand-700"><Wallet className="h-4 w-4" /> Transparent pricing, live</div>
              <h3 className="mt-2 font-display text-[22px] font-bold">See exactly what you pay</h3>
              <p className="mt-1 text-[14px] text-muted">Every deal shows three separate lines. No hidden fees on either side.</p>
              <label className="mt-5 block text-[13px] font-medium text-slate-700" htmlFor="amount">Collaboration or campaign budget (₹)</label>
              <input id="amount" type="range" min={5000} max={500000} step={5000} value={amount} onChange={(e) => setAmount(Number(e.target.value))} className="mt-3 w-full accent-brand-600" />
              <div className="mt-1 mb-4 font-display text-[26px] font-bold tabular">₹{amount.toLocaleString("en-IN")}</div>
              {fees ? (
                <MoneyBreakdown
                  rows={[
                    { label: "Creator / lead receives", value: fees.base, hint: "Released after you approve the work" },
                    { label: "Platform service fee (10%)", value: fees.platform_fee },
                    { label: "GST on fee (18%)", value: fees.gst },
                  ]}
                  total={{ label: "You pay", value: fees.total_charged }}
                />
              ) : (
                <div className="skeleton h-44" />
              )}
            </Card>
          </motion.div>
        </div>
      </section>

      <section id="divisions" className="mx-auto max-w-6xl px-5 py-16">
        <motion.div {...fade} className="max-w-2xl">
          <h2 className="font-display text-[34px] font-bold leading-tight">Amplify. Then listen.</h2>
          <p className="mt-3 text-[16px] text-slate-600">Amplivoca Amplify puts your brand in the voices of the right creators. Amplivoca Pulse puts it in the hands of real customers — and brings back what they honestly think.</p>
        </motion.div>
        <div className="mt-10 grid gap-6 md:grid-cols-2">
          {[
            { icon: <Megaphone className="h-6 w-6" />, tag: "Amplivoca Amplify", title: "Creator collaborations", tone: "from-brand-600 to-brand-400", points: ["Discover creators by category, city, platform and audience", "Explainable match scores — never a guarantee", "Chat opens only after the creator accepts", "Deliverables, rights and payment agreed up front"] },
            { icon: <Users className="h-6 w-6" />, tag: "Amplivoca Pulse", title: "Campaigns, testing & feedback", tone: "from-coral-500 to-orange-400", points: ["Individuals, communities or agencies lead execution", "Real participants paid for completion — never for praise", "Evidence-backed milestones and fraud checks", "Reports keep positive, neutral and negative feedback"] },
          ].map((d, i) => (
            <motion.div key={d.tag} {...fade} transition={{ ...fade.transition, delay: i * 0.08 }}>
              <Card className="group h-full p-7 transition-all duration-300 hover:-translate-y-1 hover:shadow-[var(--shadow-lift)]">
                <div className={`grid h-12 w-12 place-items-center rounded-2xl bg-gradient-to-br ${d.tone} text-white shadow-lg`}>{d.icon}</div>
                <div className="mt-5 text-[12.5px] font-semibold uppercase tracking-wider text-muted">{d.tag}</div>
                <h3 className="mt-1 font-display text-[22px] font-bold">{d.title}</h3>
                <ul className="mt-4 space-y-2.5">
                  {d.points.map((p) => (
                    <li key={p} className="flex gap-2.5 text-[14.5px] text-slate-700"><BadgeCheck className="mt-0.5 h-4.5 w-4.5 shrink-0 text-emerald-600" />{p}</li>
                  ))}
                </ul>
              </Card>
            </motion.div>
          ))}
        </div>
      </section>

      <section id="how" className="mx-auto max-w-6xl px-5 py-16">
        <motion.h2 {...fade} className="font-display text-[34px] font-bold">How a deal works</motion.h2>
        <div className="mt-10 grid gap-5 md:grid-cols-4">
          {[
            { icon: <Sparkles />, t: "Discover", b: "Search or publish a brief. Matches explain why they fit." },
            { icon: <Handshake />, t: "Agree", b: "Offers, counteroffers and one locked summary of terms." },
            { icon: <ClipboardCheck />, t: "Deliver & verify", b: "Milestones with evidence. Approve or raise a specific dispute." },
            { icon: <LineChart />, t: "Settle & learn", b: "Partner-held funds released. Ratings and honest reports." },
          ].map((s, i) => (
            <motion.div key={s.t} {...fade} transition={{ ...fade.transition, delay: i * 0.06 }}>
              <Card className="h-full p-6">
                <div className="flex items-center gap-3">
                  <span className="grid h-10 w-10 place-items-center rounded-xl bg-brand-50 text-brand-600 [&>svg]:h-5 [&>svg]:w-5">{s.icon}</span>
                  <span className="font-mono text-[12px] text-muted">0{i + 1}</span>
                </div>
                <h3 className="mt-4 font-display text-[18px] font-semibold">{s.t}</h3>
                <p className="mt-1.5 text-[14px] text-slate-600">{s.b}</p>
              </Card>
            </motion.div>
          ))}
        </div>
      </section>

      <section id="trust" className="mx-auto max-w-6xl px-5 py-16">
        <motion.div {...fade}>
          <Card className="overflow-hidden bg-gradient-to-br from-brand-900 via-brand-800 to-brand-700 p-10 text-white">
            <div className="grid gap-8 md:grid-cols-3">
              <div className="md:col-span-1">
                <ShieldCheck className="h-10 w-10 text-coral-400" />
                <h2 className="mt-4 font-display text-[28px] font-bold leading-tight">Trust before scale.</h2>
                <p className="mt-2 text-[15px] text-brand-100">Every number shows where it came from. Every rupee has a ledger entry.</p>
              </div>
              {[
                ["Data provenance", "Metrics labelled verified, externally checked or self-declared."],
                ["Partner-held funds", "An RBI-authorised partner holds money until work is approved."],
                ["Honest feedback", "Incentives reward completion, never positive sentiment."],
                ["Fair disputes", "Time-bound reviews, evidence-based outcomes and appeals."],
              ].map(([t, b]) => (
                <div key={t} className="rounded-2xl bg-white/8 p-5 ring-1 ring-white/15">
                  <div className="font-display text-[16px] font-semibold">{t}</div>
                  <p className="mt-1 text-[14px] text-brand-100">{b}</p>
                </div>
              ))}
            </div>
          </Card>
        </motion.div>
      </section>

      <section id="how-we-verify" className="mx-auto max-w-6xl px-5 py-16" data-testid="how-we-verify">
        <motion.div {...fade}>
          <div className="mx-auto max-w-3xl text-center">
            <div className="inline-flex items-center gap-2 rounded-full bg-emerald-50 px-3 py-1 text-[13px] font-semibold text-emerald-800 ring-1 ring-emerald-200"><ClipboardCheck className="h-4 w-4" /> How we verify</div>
            <h2 className="mt-4 font-display text-[32px] font-bold leading-tight">Every brand is reviewed by our team before it can post a brief — and re-checked every 4 months.</h2>
            <p className="mt-3 text-[16px] text-slate-600">Each brand profile shows exactly what we verified and when, so creators can decide for themselves. Documents and numbers stay private.</p>
          </div>
          <div className="mt-10 grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
            {[
              ["Registration", "Incorporation, partnership deed, trust/society or foreign registration — whichever fits the business."],
              ["Tax and MSME", "PAN, GST status on the public GST portal, Udyam/MSME and DPIIT recognition where claimed."],
              ["Licences", "Licences the product needs — for example FSSAI for food or a trade licence."],
              ["Online presence", "Website, LinkedIn and social pages, each proven with a code the brand places on it."],
              ["Authorised person", "Photo ID of the person acting for the brand, plus an authorisation letter."],
              ["Bank account", "An account in the brand's own name. Never shown publicly."],
              ["Contact email", "Any working email — many small businesses use Gmail, and that's fine."],
              ["Every 4 months", "Brands are re-checked every 4 months. If a re-check is overdue, new briefs pause until it's done."],
            ].map(([t, d]) => (
              <Card key={t} className="p-5"><BadgeCheck className="h-5 w-5 text-emerald-600" /><div className="mt-2 font-display text-[16px] font-semibold">{t}</div><p className="mt-1 text-[13.5px] leading-6 text-slate-600">{d}</p></Card>
            ))}
          </div>
          <p className="mt-6 text-center text-[13px] text-muted">Creators prove they own each social account the same way, with a code in their bio or a pinned post. Verification lowers risk; it can&apos;t guarantee outcomes, so every payment is also held safely until work is approved.</p>
        </motion.div>
      </section>

      <footer className="border-t border-line/70 py-10">
        <div className="mx-auto flex max-w-6xl flex-col items-center justify-between gap-4 px-5 text-[13px] text-muted md:flex-row">
          <Logo />
          <span>© 2026 Endoxous International Pvt Ltd · Hyderabad, India</span>
        </div>
      </footer>
    </div>
  );
}
