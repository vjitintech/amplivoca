export function compact(n: number) {
  return new Intl.NumberFormat("en-IN", { notation: "compact", maximumFractionDigits: 1 }).format(n);
}
export const PLATFORM_LABEL: Record<string, string> = {
  instagram: "Instagram", youtube: "YouTube", linkedin: "LinkedIn", x: "X", facebook: "Facebook", threads: "Threads", snapchat: "Snapchat",
  sharechat: "ShareChat", moj: "Moj", josh: "Josh", pinterest: "Pinterest", telegram: "Telegram channel", whatsapp_channel: "WhatsApp channel",
  podcast: "Podcast", blog: "Blog / newsletter", twitch: "Twitch", reddit: "Reddit", other: "Other",
};
export const BRAND_LINK_LABEL: Record<string, string> = {
  website: "Website", linkedin: "LinkedIn page", instagram: "Instagram", facebook: "Facebook", x: "X", youtube: "YouTube",
  google_business: "Google Business Profile", crunchbase: "Crunchbase", tracxn: "Tracxn", indiamart: "IndiaMART", justdial: "Justdial", other: "Other",
};
