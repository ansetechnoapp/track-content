export type ReviewArtifactDownload =
  | { kind: "link"; href: string; downloadName: string }
  | { kind: "unavailable"; message: string };

export function getReviewArtifactDownload(data: unknown, downloadName: string): ReviewArtifactDownload {
  if (typeof data !== "string" || !data.trim()) {
    return { kind: "unavailable", message: "Le fichier n’est pas disponible au téléchargement pour cet artefact." };
  }
  return { kind: "link", href: data, downloadName };
}
