"use client";
import { useRouter } from "next/navigation";
import { useState } from "react";
import { motion, AnimatePresence } from "framer-motion";
import { ArrowLeft, ArrowRight, ShieldCheck, Smartphone } from "lucide-react";
import { Logo } from "@/components/brand";
import { Button, Card, Input } from "@/components/ui";
import { api, ApiError, setSession, Session } from "@/lib/api";
import { useToast } from "@/components/providers";

export default function Login() {
  const router = useRouter();
  const toast = useToast();
  const [step, setStep] = useState<"phone" | "code">("phone");
  const [phone, setPhone] = useState("");
  const [code, setCode] = useState("");
  const [name, setName] = useState("");
  const [devCode, setDevCode] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function send(e?: React.FormEvent) {
    e?.preventDefault();
    setBusy(true);
    try {
      const r = await api<{ dev_code?: string }>("/auth/otp/request", { body: { phone } });
      setDevCode(r.dev_code ?? null);
      setStep("code");
    } catch (err) {
      toast("err", (err as ApiError).message);
    } finally {
      setBusy(false);
    }
  }

  async function verify(e: React.FormEvent) {
    e.preventDefault();
    setBusy(true);
    try {
      const r = await api<Session & { is_new: boolean }>("/auth/otp/verify", { body: { phone, code, display_name: name || undefined } });
      const nonAdmin = r.profiles.find((p) => p.role !== "admin");
      setSession({ ...r, active_profile: (nonAdmin ?? r.profiles[0])?.id });
      toast("ok", r.is_new ? "Welcome to Amplivoca!" : "Signed in");
      router.push(r.profiles.length === 0 ? "/onboarding" : "/dashboard");
    } catch (err) {
      const e2 = err as ApiError;
      toast("err", e2.status === 401 ? "That code is not correct. Please try again." : e2.message);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="bg-mesh grid min-h-screen lg:grid-cols-2">
      <div className="flex flex-col px-6 py-8 sm:px-12">
        <Logo />
        <div className="flex flex-1 items-center justify-center">
          <Card className="w-full max-w-md p-8 shadow-[var(--shadow-lift)]">
            <AnimatePresence mode="wait">
              {step === "phone" ? (
                <motion.form key="p" onSubmit={send} initial={{ opacity: 0, x: -12 }} animate={{ opacity: 1, x: 0 }} exit={{ opacity: 0, x: 12 }} transition={{ duration: 0.22 }} className="space-y-5">
                  <div className="grid h-12 w-12 place-items-center rounded-2xl bg-brand-50 text-brand-600"><Smartphone className="h-6 w-6" /></div>
                  <div>
                    <h1 className="font-display text-[26px] font-bold">Sign in or create an account</h1>
                    <p className="mt-1 text-[14.5px] text-muted">We&apos;ll text a 6-digit code to your mobile. No password needed.</p>
                  </div>
                  <Input label="Mobile number" name="phone" inputMode="tel" autoComplete="tel" placeholder="98765 43210" value={phone} onChange={(e) => setPhone(e.target.value)} required />
                  <Button type="submit" className="w-full" loading={busy}>Send code <ArrowRight className="h-4 w-4" /></Button>
                  <p className="text-center text-[12.5px] text-muted">By continuing you agree to the Terms and Privacy Notice.</p>
                </motion.form>
              ) : (
                <motion.form key="c" onSubmit={verify} initial={{ opacity: 0, x: 12 }} animate={{ opacity: 1, x: 0 }} exit={{ opacity: 0, x: -12 }} transition={{ duration: 0.22 }} className="space-y-5">
                  <button type="button" onClick={() => setStep("phone")} className="flex items-center gap-1 text-[13px] font-medium text-muted hover:text-ink"><ArrowLeft className="h-4 w-4" /> Change number</button>
                  <div>
                    <h1 className="font-display text-[26px] font-bold">Enter your code</h1>
                    <p className="mt-1 text-[14.5px] text-muted">Sent to <span className="font-semibold text-ink">{phone}</span>. It expires in 5 minutes.</p>
                  </div>
                  {devCode && (
                    <div className="rounded-xl border border-amber-200 bg-amber-50 px-3.5 py-2.5 text-[13px] text-amber-800">
                      {process.env.NEXT_PUBLIC_APP_ENV === "staging" ? "Test version" : "Development mode"} — your code is <span data-testid="dev-code" className="font-mono font-semibold tracking-widest">{devCode}</span>
                    </div>
                  )}
                  <Input label="6-digit code" name="code" inputMode="numeric" autoComplete="one-time-code" maxLength={6} className="text-center font-mono text-[22px] tracking-[0.5em]" value={code} onChange={(e) => setCode(e.target.value.replace(/\D/g, ""))} required autoFocus />
                  <Input label="Your name" name="display_name" placeholder="Shown on your profile (new accounts)" value={name} onChange={(e) => setName(e.target.value)} hint="Skip this if you already have an account." />
                  <Button type="submit" className="w-full" loading={busy} disabled={code.length !== 6}>Verify and continue</Button>
                  <button type="button" onClick={() => send()} className="w-full text-center text-[13px] font-medium text-brand-700 hover:underline">Resend code</button>
                </motion.form>
              )}
            </AnimatePresence>
          </Card>
        </div>
      </div>
      <div className="relative hidden overflow-hidden bg-gradient-to-br from-brand-900 via-brand-800 to-brand-600 lg:block">
        <div className="absolute -right-24 -top-24 h-96 w-96 rounded-full bg-coral-500/30 blur-3xl" />
        <div className="absolute bottom-0 left-0 h-80 w-80 rounded-full bg-sky-400/20 blur-3xl" />
        <div className="relative flex h-full flex-col justify-end p-14 text-white">
          <ShieldCheck className="h-10 w-10 text-coral-400" />
          <blockquote className="mt-6 max-w-md font-display text-[28px] font-semibold leading-snug">
            &ldquo;Every match explains itself, every rupee has a ledger entry, and every piece of feedback is kept — good or bad.&rdquo;
          </blockquote>
          <p className="mt-4 text-[14px] text-brand-100">The Amplivoca trust promise</p>
        </div>
      </div>
    </div>
  );
}
