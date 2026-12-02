import Link from "next/link";

/** Amplivoca mark: rising voice bars (amplify) inside a speech tile (voice). */
export function LogoMark({ size = 36 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 36 36" aria-hidden="true">
      <defs>
        <linearGradient id="av-g" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#4F46E5" />
          <stop offset="1" stopColor="#F97362" />
        </linearGradient>
      </defs>
      <path d="M9 2h18a7 7 0 0 1 7 7v13a7 7 0 0 1-7 7H16l-6.5 5.2c-.7.5-1.5 0-1.5-.8V29A7 7 0 0 1 2 22V9a7 7 0 0 1 7-7z" fill="url(#av-g)" />
      <rect x="9" y="15" width="3.2" height="6" rx="1.6" fill="#fff" opacity=".75" />
      <rect x="14.2" y="11.5" width="3.2" height="9.5" rx="1.6" fill="#fff" opacity=".85" />
      <rect x="19.4" y="8" width="3.2" height="13" rx="1.6" fill="#fff" />
      <path d="M25.6 10.5a6.5 6.5 0 0 1 0 9" stroke="#fff" strokeWidth="2.2" strokeLinecap="round" fill="none" />
    </svg>
  );
}

export function Logo({ className = "" }: { className?: string }) {
  return (
    <Link href="/" className={`flex items-center gap-2.5 ${className}`} aria-label="Amplivoca home">
      <span className="drop-shadow-[0_6px_14px_rgb(79_70_229/0.45)]"><LogoMark /></span>
      <span className="font-display text-[19px] font-bold tracking-tight text-ink">
        Ampli<span className="bg-gradient-to-r from-brand-600 to-coral-500 bg-clip-text text-transparent">voca</span>
      </span>
    </Link>
  );
}
