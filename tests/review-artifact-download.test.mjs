import assert from "node:assert/strict";
import test from "node:test";
import { getReviewArtifactDownload } from "../app/domain/review-artifact-download.ts";

test("review artifacts without a URL explain that the file is unavailable instead of rendering a dead link", () => {
  assert.deepEqual(getReviewArtifactDownload({ fileName: "result.mp4" }, "result.mp4"), {
    kind: "unavailable",
    message: "Le fichier n’est pas disponible au téléchargement pour cet artefact.",
  });
  assert.deepEqual(getReviewArtifactDownload("   ", "result.mp4"), {
    kind: "unavailable",
    message: "Le fichier n’est pas disponible au téléchargement pour cet artefact.",
  });
});

test("review artifacts with a URL keep a keyboard accessible download link", () => {
  assert.deepEqual(getReviewArtifactDownload("/api/tools/artifacts/artifact-1", "result.mp4"), {
    kind: "link",
    href: "/api/tools/artifacts/artifact-1",
    downloadName: "result.mp4",
  });
});
