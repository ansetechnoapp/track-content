"use client";

import { createPortal } from "react-dom";
import type { ReactNode } from "react";

type StudioContextBarSurfaceProps = {
  surface: string;
  children: ReactNode;
};

/**
 * Lets an embedded workspace keep its real handlers while rendering its
 * page-specific actions in the shell navigation. Hidden environments can
 * stay mounted without leaking their controls into the active bar.
 */
export function StudioContextBarSurface({ surface, children }: StudioContextBarSurfaceProps) {
  const host = typeof document === "undefined" ? null : document.getElementById("studio-context-nav");

  if (!host) return null;

  return createPortal(
    <div className="studio-contextbar-surface" data-context-source="component" data-surface={surface}>
      {children}
    </div>,
    host,
  );
}
