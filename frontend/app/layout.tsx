import type { Metadata } from "next";
import "@fontsource-variable/inter";
import "@fontsource-variable/plus-jakarta-sans";
import "@fontsource/jetbrains-mono/400.css";
import "./globals.css";
import { Providers } from "@/components/providers";
import { EnvBanner } from "@/components/env-banner";

export const metadata: Metadata = {
  title: "Amplivoca — Amplify your brand. Hear the truth.",
  description: "Amplivoca is one trusted marketplace to amplify your brand with creators and hear the truth from real customers — field campaigns, product testing and honest feedback.",
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en">
      <body>
        <EnvBanner />
        <Providers>{children}</Providers>
      </body>
    </html>
  );
}
