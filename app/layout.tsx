import type { Metadata, Viewport } from "next";
import "./globals.css";
import StoreProvider from "./store/provider";

export const metadata: Metadata = {
  title: "Track / Content — Arbre de pensée V3",
  description: "Espace local pour relier pensées, sources, chaînes, analyses, variantes et production de contenu.",
  icons: { icon: "/favicon.svg", shortcut: "/favicon.svg" },
};

export const viewport: Viewport = {
  width: "device-width",
  initialScale: 1,
};

export default function RootLayout({ children }: Readonly<{ children: React.ReactNode }>) {
  return <html lang="fr"><body><StoreProvider>{children}</StoreProvider></body></html>;
}
