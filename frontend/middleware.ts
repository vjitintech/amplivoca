import { NextRequest, NextResponse } from "next/server";

/**
 * Staging gate: when STAGING_PASSCODE is set, every page needs the tester passcode first.
 * The cookie holds a SHA-256 of the passcode, never the passcode itself.
 */
export const config = { matcher: ["/((?!_next/|icon.svg|access|api/access).*)"] };

async function sha256(text: string) {
  const buf = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return Array.from(new Uint8Array(buf)).map((b) => b.toString(16).padStart(2, "0")).join("");
}

export async function middleware(req: NextRequest) {
  const code = process.env.STAGING_PASSCODE;
  if (!code) return NextResponse.next();
  if (req.cookies.get("av_access")?.value === (await sha256(`amplivoca:${code}`))) return NextResponse.next();
  // Middleware redirects must be absolute; nextUrl already reflects the public host the browser used.
  const next = req.nextUrl.pathname + req.nextUrl.search;
  const url = req.nextUrl.clone();
  url.pathname = "/access";
  url.search = `?next=${encodeURIComponent(next)}`;
  return NextResponse.redirect(url);
}
