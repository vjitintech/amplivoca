import { NextRequest, NextResponse } from "next/server";
import { createHash, timingSafeEqual } from "crypto";

/** Relative redirect: behind a hosting proxy req.url is the internal address (e.g. localhost:10000),
 *  so we never build an absolute URL from it. Browsers resolve a relative Location against the public site. */
function go(path: string) {
  return new NextResponse(null, { status: 303, headers: { Location: path } });
}

export async function POST(req: NextRequest) {
  const code = process.env.STAGING_PASSCODE;
  const form = await req.formData();
  const given = String(form.get("passcode") ?? "");
  const next = String(form.get("next") ?? "/");
  const safeNext = next.startsWith("/") && !next.startsWith("//") && !next.startsWith("/\\") ? next : "/";
  const ok = !!code && given.length === code.length && timingSafeEqual(Buffer.from(given), Buffer.from(code));
  if (!ok) return go(`/access?error=1&next=${encodeURIComponent(safeNext)}`);
  const https = (req.headers.get("x-forwarded-proto") ?? req.nextUrl.protocol.replace(":", "")) === "https";
  const res = go(safeNext);
  res.cookies.set("av_access", createHash("sha256").update(`amplivoca:${code}`).digest("hex"), {
    httpOnly: true, secure: https, sameSite: "lax", path: "/", maxAge: 60 * 60 * 24 * 14,
  });
  return res;
}
