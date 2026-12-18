import type { Metadata, Viewport } from "next";
import { Geist } from "next/font/google";

import { site } from "@/lib/site";

import "./globals.css";

export const metadata: Metadata = {
  metadataBase: new URL("https://shibbirweb.github.io/bugbell/"),
  title: `${site.name}: Sentry assignments to Claude Code`,
  description: site.tagline,
  openGraph: {
    title: site.name,
    description: site.tagline,
    type: "website",
  },
};

export const viewport: Viewport = {
  themeColor: "#fbfaf7",
  colorScheme: "light",
};

const wordmarkFont = Geist({
  subsets: ["latin"],
  weight: "900",
  variable: "--font-wordmark",
});

const noScriptStyle =
  "<style>[data-reveal]{opacity:1!important;filter:none!important;transform:none!important}</style>";

export default function RootLayout({ children }: Readonly<{ children: React.ReactNode }>) {
  return (
    <html lang="en" className={wordmarkFont.variable}>
      <body suppressHydrationWarning>
        <noscript dangerouslySetInnerHTML={{ __html: noScriptStyle }} />
        {children}
      </body>
    </html>
  );
}
