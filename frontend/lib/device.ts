"use client";
/** A stable, non-identifying device fingerprint used only to stop duplicate entries in one campaign. */
export function deviceFingerprint() {
  let id = localStorage.getItem("ubgm.device");
  if (!id) {
    id = crypto.randomUUID();
    localStorage.setItem("ubgm.device", id);
  }
  return `${id}|${navigator.userAgent}|${Intl.DateTimeFormat().resolvedOptions().timeZone}|${screen.width}x${screen.height}`;
}
