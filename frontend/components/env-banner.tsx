export function EnvBanner() {
  if (process.env.NEXT_PUBLIC_APP_ENV !== "staging") return null;
  return (
    <div className="sticky top-0 z-50 bg-amber-400 px-4 py-1.5 text-center text-[12.5px] font-semibold text-amber-950" data-testid="env-banner">
      Test version — sign-in codes appear on screen and payments are simulated. Please don&apos;t enter real personal details.
    </div>
  );
}
