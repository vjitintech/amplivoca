import { LogoMark } from "@/components/brand";

export const metadata = { title: "Amplivoca — tester access" };

export default async function Access({ searchParams }: { searchParams: Promise<{ next?: string; error?: string }> }) {
  const sp = await searchParams;
  return (
    <div className="bg-mesh grid min-h-screen place-items-center px-5">
      <form method="post" action="/api/access" className="w-full max-w-sm rounded-[20px] border border-line bg-white p-8 shadow-[var(--shadow-lift)]">
        <LogoMark size={44} />
        <h1 className="mt-4 font-display text-[24px] font-bold">Amplivoca test version</h1>
        <p className="mt-1 text-[14px] text-muted">Enter the tester passcode you were given.</p>
        <input type="hidden" name="next" value={sp.next ?? "/"} />
        <label htmlFor="passcode" className="mt-5 block text-[13px] font-medium text-slate-700">Passcode</label>
        <input id="passcode" name="passcode" type="password" autoFocus required className="mt-1.5 h-11 w-full rounded-xl border border-line px-3.5 text-[15px] outline-none focus:border-brand-400 focus:ring-4 focus:ring-brand-100" />
        {sp.error && <p className="mt-2 text-[13px] text-red-600" role="alert">That passcode is not right.</p>}
        <button className="mt-5 h-11 w-full rounded-xl bg-brand-600 text-[14px] font-semibold text-white hover:bg-brand-700">Continue</button>
        <p className="mt-4 text-[12px] text-muted">This is a test environment. Please don&apos;t enter real personal or payment details.</p>
      </form>
    </div>
  );
}
