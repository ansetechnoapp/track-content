export interface AudacitySelection {
  projectPath: string;
  trackId: string;
}

export interface AudacitySelectionOverride extends AudacitySelection {
  identity: string;
}

export function audacitySelectionIdentity(
  projectId: string,
  linkedSelection: AudacitySelection,
): string {
  return JSON.stringify([projectId, linkedSelection.projectPath, linkedSelection.trackId]);
}

export function resolveAudacitySelection(
  identity: string,
  linkedSelection: AudacitySelection,
  override: AudacitySelectionOverride | null,
): AudacitySelection {
  if (override?.identity === identity) {
    return { projectPath: override.projectPath, trackId: override.trackId };
  }
  return linkedSelection;
}
