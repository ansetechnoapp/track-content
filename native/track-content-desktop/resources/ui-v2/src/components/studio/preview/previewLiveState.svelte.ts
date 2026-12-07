import type { LiveTransformDraft } from './previewTransformHelpers';

class PreviewLiveState {
  draft = $state<LiveTransformDraft | null>(null);
}

export const previewLive = new PreviewLiveState();
