"use client";

import { useCallback } from "react";
import { createToolRun, type ToolContext, type ToolId, type ToolRun } from "../../domain/tools-workspace";
import { useAppSelector } from "../../store/hooks";

export type ToolsOwnerScope = {
  ownerKey: string;
  ownerGeneration: number;
};

export function useToolsOwnerScope(): ToolsOwnerScope {
  const ownerKey = useAppSelector((state) => state.tools.ownerKey);
  const ownerGeneration = useAppSelector((state) => state.tools.ownerGeneration);
  return { ownerKey, ownerGeneration };
}

export function useScopedToolRun() {
  const { ownerKey, ownerGeneration } = useToolsOwnerScope();
  return useCallback((
    toolId: ToolId,
    context: Omit<ToolContext, keyof ToolsOwnerScope>,
    inputFingerprints: string[] = [],
    settings: Record<string, string | number | boolean | null> = {},
  ): ToolRun => createToolRun(toolId, { ...context, ownerKey, ownerGeneration }, inputFingerprints, settings), [ownerGeneration, ownerKey]);
}
