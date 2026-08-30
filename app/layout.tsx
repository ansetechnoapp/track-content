import type { Metadata } from "next";
import "./globals.css";

export const metadata: Metadata = {
  title: "Track / Content — veille YouTube",
  description: "Tableau de bord gratuit pour analyser et suivre l’évolution publique d’une chaîne YouTube.",
  icons: { icon: "/favicon.svg", shortcut: "/favicon.svg" },
};

export default function RootLayout({ children }: Readonly<{ children: React.ReactNode }>) { return <html lang="fr"><body>{children}</body></html>; }
