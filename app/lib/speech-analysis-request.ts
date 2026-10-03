type SpeechAnalysisRequestOptions = {
  serverUrl: string;
  draftId?: string | null;
  sessionId?: string | null;
  sourceMediaId?: string | null;
  sensitivity: string;
  keepAmbiguous: boolean;
  mergeShortGaps: boolean;
  assistants: {
    mediaInfo: boolean;
    sceneDetection: boolean;
    visualHuman: boolean;
    subtitleSync: boolean;
  };
};

export async function requestSpeechAnalysis(
  options: SpeechAnalysisRequestOptions,
  fetcher: typeof fetch = fetch,
): Promise<Response> {
  const { serverUrl, draftId, sessionId, sourceMediaId, sensitivity, keepAmbiguous, mergeShortGaps, assistants } = options;

  if (draftId) {
    if (!sourceMediaId) {
      throw new Error("Sélectionne explicitement la vidéo à traiter dans ce projet CapCut.");
    }
    const formData = new FormData();
    formData.set("draftId", draftId);
    formData.set("sourceMediaId", sourceMediaId);
    formData.set("sensitivity", sensitivity);
    formData.set("keepAmbiguous", String(keepAmbiguous));
    formData.set("mergeShortGaps", String(mergeShortGaps));
    formData.set("assistants", JSON.stringify(assistants));
    return fetcher(`${serverUrl}/api/speech/analyze`, { method: "POST", body: formData });
  }

  if (sessionId) {
    return fetcher(`${serverUrl}/api/capcut/control/analysis-sessions/${encodeURIComponent(sessionId)}/analyze`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ sensitivity, keepAmbiguous, mergeShortGaps }),
    });
  }

  throw new Error("Sélectionne un projet CapCut et une vidéo, ou importe une vidéo pour ouvrir une session temporaire.");
}
