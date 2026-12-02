import { NextRequest, NextResponse } from "next/server";
import { createHash, timingSafeEqual } from "crypto";

export async function POST(req: NextRequest) {
  const code = process.env.STAGING_PASSCODE;
  const form = await req.formData();
  const given = String(form.get("passcode") ?? "");
  const next = String(form.get("next") ?? "/");
  const safeNext = next.startsWith("/") && !next.startsWith("//") ? next : "/";
  const ok = !!code && given.length === code.length && timingSafeEqual(Buffer.from(given), Buffer.from(code));
  if (!ok) return NextResponse.redirect(new URL(`/access?error=1&next=${encodeURIComponent(safeNext)}`, req.url), 303);
  const res = NextResponse.redirect(new URL(safeNext, req.url), 303);
  res.cookies.set("av_access", createHash("sha256").update(`amplivoca:${code}`).digest("hex"), {
    httpOnly: true, secure: req.nextUrl.protocol === "https:", sameSite: "lax", path: "/", maxAge: 60 * 60 * 24 * 14,
  });
  return res;
}
