"use client";

export const API_BASE = process.env.NEXT_PUBLIC_API_BASE ?? "http://127.0.0.1:8080/api/v1";

export type Session = {
  access_token: string;
  refresh_token: string;
  account: { id: string; phone: string; display_name: string; avatar_url?: string | null };
  profiles: { id: string; role: string; verification_status: string; team_role?: string; org_name?: string }[];
  active_profile?: string;
};

const KEY = "ubgm.session";

export function getSession(): Session | null {
  if (typeof window === "undefined") return null;
  try {
    const raw = localStorage.getItem(KEY);
    return raw ? (JSON.parse(raw) as Session) : null;
  } catch {
    return null;
  }
}
export function setSession(s: Session | null) {
  if (s) localStorage.setItem(KEY, JSON.stringify(s));
  else localStorage.removeItem(KEY);
  window.dispatchEvent(new Event("ubgm-session"));
}
export function activeProfile(s: Session | null) {
  if (!s) return null;
  return s.profiles.find((p) => p.id === s.active_profile) ?? s.profiles[0] ?? null;
}

export class ApiError extends Error {
  constructor(public status: number, public code: string, message: string) {
    super(message);
  }
}

async function refresh(s: Session): Promise<Session | null> {
  const r = await fetch(`${API_BASE}/auth/refresh`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ refresh_token: s.refresh_token }),
  });
  if (!r.ok) return null;
  const t = await r.json();
  const next = { ...s, access_token: t.access_token, refresh_token: t.refresh_token };
  setSession(next);
  return next;
}

export async function api<T = unknown>(path: string, opts: { method?: string; body?: unknown; retry?: boolean } = {}): Promise<T> {
  const s = getSession();
  const headers: Record<string, string> = { "content-type": "application/json" };
  if (s) {
    headers.authorization = `Bearer ${s.access_token}`;
    const p = activeProfile(s);
    if (p) headers["x-role-profile"] = p.id;
  }
  const res = await fetch(`${API_BASE}${path}`, {
    method: opts.method ?? (opts.body ? "POST" : "GET"),
    headers,
    body: opts.body ? JSON.stringify(opts.body) : undefined,
  });
  if (res.status === 401 && s && opts.retry !== false) {
    const n = await refresh(s);
    if (n) return api<T>(path, { ...opts, retry: false });
    setSession(null);
  }
  const text = await res.text();
  const data = text ? JSON.parse(text) : null;
  if (!res.ok) {
    throw new ApiError(res.status, data?.error?.code ?? "error", data?.error?.message ?? `Request failed (${res.status})`);
  }
  return data as T;
}

/** Authenticated file download (CSV reports etc.): fetches with the session and saves via a temporary link. */
export async function apiDownload(path: string, fallbackName: string): Promise<void> {
  const s = getSession();
  const headers: Record<string, string> = {};
  if (s) {
    headers.authorization = `Bearer ${s.access_token}`;
    const p = activeProfile(s);
    if (p) headers["x-role-profile"] = p.id;
  }
  const res = await fetch(`${API_BASE}${path}`, { headers });
  if (!res.ok) throw new ApiError(res.status, "error", `Download failed (${res.status})`);
  const name = /filename="([^"]+)"/.exec(res.headers.get("content-disposition") ?? "")?.[1] ?? fallbackName;
  const url = URL.createObjectURL(await res.blob());
  const a = Object.assign(document.createElement("a"), { href: url, download: name });
  document.body.appendChild(a);
  a.click();
  a.remove();
  URL.revokeObjectURL(url);
}
