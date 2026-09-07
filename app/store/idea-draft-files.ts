import { ideaDraftStore } from "../features/ideas/idea-draft-store";
import type { IdeaDraft } from "../domain/idea-draft";

/*
 * File and attachment bytes deliberately stay outside Redux. This adapter is
 * the only client-facing boundary for the IndexedDB-backed attachment store.
 */
export const attachIdeaDraftFile = (draft: IdeaDraft, file: File) => ideaDraftStore.attachFile(draft, file);
export const removeIdeaDraftFile = (draft: IdeaDraft, attachmentId: string) => ideaDraftStore.removeFile(draft, attachmentId);
export const readIdeaDraftFile = (draft: IdeaDraft, attachmentId: string) => ideaDraftStore.readFile(draft, attachmentId);
export const readIdeaDraftSnapshots = (draftId: string) => ideaDraftStore.snapshots(draftId);
