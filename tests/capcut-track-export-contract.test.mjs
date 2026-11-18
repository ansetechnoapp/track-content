import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { appendVectorizeTrackData, vectorizeExportTrackName } from "../tools/capcut-track-export-service.mjs";

const root = fileURLToPath(new URL("../", import.meta.url));
const read = (file) => readFile(path.join(root, file), "utf8");

function draftFixture({ withTrack = true } = {}) {
  return {
    version: 360000,
    duration: 8_000_000,
    fps: 30,
    canvas_config: { width: 1080, height: 1920 },
    update_time: 1,
    materials: { videos: withTrack ? [{ id: "m-existing", type: "video", material_name: "existant.mp4", path: "C:/videos/existant.mp4", duration: 8_000_000, has_audio: true }] : [] },
    tracks: withTrack ? [{
      id: "track-existing",
      type: "video",
      name: "Piste existante",
      render_index: 0,
      segments: [{ id: "seg-existing", material_id: "m-existing", source_timerange: { start: 0, duration: 8_000_000 }, target_timerange: { start: 0, duration: 8_000_000 }, visible: true }],
    }] : [],
  };
}

test("appendVectorizeTrackData ajoute exactement une piste sans toucher aux pistes existantes", () => {
  const source = draftFixture();
  const result = appendVectorizeTrackData(source, { trackName: "Track Content · Vectorisation abc", idSeed: "draft|job", mediaPath: "C:/draft/track-content-vectorize/out.mp4", fileName: "out.mp4", durationSeconds: 5 });
  assert.equal(result.created, true);
  assert.equal(result.data.tracks.length, source.tracks.length + 1);
  // la piste d'origine est identique octet pour octet
  assert.deepEqual(result.data.tracks[0], source.tracks[0]);
  // les matériaux d'origine sont conservés, un seul ajouté
  assert.equal(result.data.materials.videos.length, source.materials.videos.length + 1);
  assert.deepEqual(result.data.materials.videos[0], source.materials.videos[0]);
  const added = result.data.tracks[1];
  assert.equal(added.type, "video");
  assert.equal(added.segments.length, 1);
  assert.equal(added.render_index, 1);
  // la piste ajoutée commence après la fin de la timeline existante
  assert.equal(added.segments[0].target_timerange.start, 8_000_000);
  assert.equal(added.segments[0].target_timerange.duration, 5_000_000);
  // la durée totale couvre la nouvelle piste
  assert.equal(result.data.duration, 13_000_000);
  // aucun champ non standard dans la timeline écrite
  assert.equal(added.segments[0].material_path_ref, undefined);
  // le matériau ajouté porte le chemin réel (résolution par material_id)
  assert.equal(result.data.materials.videos[1].path, "C:/draft/track-content-vectorize/out.mp4");
});

test("appendVectorizeTrackData produit des identifiants déterministes et est idempotent", () => {
  const source = draftFixture();
  const options = { trackName: "Track Content · Vectorisation abc", idSeed: "draft|job", mediaPath: "C:/draft/track-content-vectorize/out.mp4", fileName: "out.mp4", durationSeconds: 5 };
  const first = appendVectorizeTrackData(source, options);
  // deux miroirs du même export produisent les mêmes identifiants
  const mirror = appendVectorizeTrackData(source, options);
  assert.equal(mirror.data.tracks[1].id, first.data.tracks[1].id);
  assert.equal(mirror.data.materials.videos[1].id, first.data.materials.videos[1].id);
  // une graine différente produit des identifiants différents
  const otherSeed = appendVectorizeTrackData(source, { ...options, idSeed: "autre|job" });
  assert.notEqual(otherSeed.data.tracks[1].id, first.data.tracks[1].id);
  const second = appendVectorizeTrackData(first.data, options);
  assert.equal(second.created, false);
  assert.equal(second.idempotent, true);
  assert.equal(second.data.tracks.length, first.data.tracks.length);
  // un média identique en chemin + durée est accepté sans modification
  assert.deepEqual(second.data, first.data);
});

test("appendVectorizeTrackData refuse un conflit de piste, un mauvais schéma et une graine manquante", () => {
  const options = { trackName: "Track Content · Vectorisation abc", idSeed: "draft|job", mediaPath: "C:/autre.mp4", fileName: "autre.mp4", durationSeconds: 5 };
  const populated = appendVectorizeTrackData(draftFixture(), { ...options, mediaPath: "C:/draft/track-content-vectorize/out.mp4", fileName: "out.mp4" });
  assert.throws(() => appendVectorizeTrackData(populated.data, options), /contenu différent/);
  const old = draftFixture();
  old.version = 350000;
  assert.throws(() => appendVectorizeTrackData(old, { ...options, mediaPath: "C:/x.mp4", fileName: "x.mp4" }), /Schéma CapCut/);
  const empty = draftFixture({ withTrack: false });
  assert.throws(() => appendVectorizeTrackData(empty, { ...options, mediaPath: "C:/x.mp4", fileName: "x.mp4" }), /aucune piste vidéo/);
  assert.throws(() => appendVectorizeTrackData(draftFixture(), { ...options, idSeed: "" }), /graine d'identifiants/);
});

test("le service d'export et la UI respectent le contrat : verrou, snapshots, médias internes, pas de chemin client", async () => {
  const service = await read("tools/capcut-track-export-service.mjs");
  const server = await read("tools/speech-removal-server.mjs");
  const workspace = await read("app/components/vectorize-workspace.tsx");
  const api = await read("app/store/api.ts");
  // écriture sûre
  assert.match(service, /EXPORT_LOCKS/);
  assert.match(service, /restoreSnapshots/);
  assert.match(service, /fingerprintFiles/);
  assert.match(service, /writeJsonAtomic/);
  assert.match(service, /existingTracksUntouched/);
  assert.match(service, /mediaEmbeddedInDraft/);
  assert.match(service, /capcutRunning\(\)\.open/);
  assert.match(service, /readCapcutDraftImage/);
  // Le catalogue photo peut être présent dans draft_meta_info avant la timeline.
  assert.match(service, /draft_meta_info\.json/);
  assert.match(service, /metetype.*photo/);
  // la méta du brouillon est couverte par le snapshot/rollback
  assert.match(service, /draft_meta_info\.json/);
  assert.match(service, /snapshots\.set\(metaPath/);
  // identifiants déterministes : identiques entre miroirs (jamais aléatoires)
  assert.match(service, /derivedId\("track"/);
  assert.match(service, /derivedId\("material"/);
  assert.match(service, /derivedId\("segment"/);
  assert.match(service, /derivedId\("meta"/);
  assert.doesNotMatch(service, /randomUUID/);
  // le média embarqué ne peut pas être partagé entre deux brouillons
  assert.match(service, /ensureMediaNotSharedAcrossDrafts/);
  // le MP4 est copié dans le brouillon : ressource interne, jamais externe
  assert.match(service, /track-content-vectorize/);
  assert.match(service, /copyFile\(mp4Path, targetMediaPath\)/);
  // le chemin du média n'est jamais reçu du client : résolution par jobId + propriétaire
  assert.match(service, /resolveVectorizeOutput/);
  assert.match(service, /ownerUserId/);
  assert.match(service, /ne vous appartient pas/);
  assert.match(server, /x-track-owner/);
  assert.doesNotMatch(api, /mediaPath: string; fileName: string; durationSeconds: number/);
  // les appels client passent par le proxy même origine (fiabilité CORS + X-Track-Owner)
  assert.doesNotMatch(api.slice(api.indexOf("vectorizeDraftImages"), api.indexOf("exportVectorizeTrack") + 800), /http:\/\/127\.0\.0\.1:8789/);
  // routes 8789 + source interne CapCut (les regex du routeur contiennent \/)
  assert.match(server, /export-track/);
  assert.match(server, /exportVectorizeToCapcutTrack/);
  assert.match(server, /listCapcutDraftImages/);
  assert.match(server, /listCapcutDraftImages/);
  assert.match(workspace, /importFromCapcut/);
  assert.match(workspace, /exportToCapcut/);
  assert.match(api, /createVectorizeSourceFromCapcut/);
  const capcutRoute = await read("app/api/vectorize/source-capcut/route.ts");
  assert.match(capcutRoute, /getStudioContentProject/);
  assert.match(capcutRoute, /LOCAL_CAPCUT_URL|127\.0\.0\.1:8789/);
  assert.match(capcutRoute, /X-Track-Owner/);
});

test("le nom de piste d'export est dérivé du jobId et borné", () => {
  const name = vectorizeExportTrackName("01234567-89ab-cdef-0123-456789abcdef");
  assert.match(name, /^Track Content · Vectorisation 01234567$/);
});

test("aucune écriture disque n'est déclenchée par la fonction pure (aucun accès fs dans appendVectorizeTrackData)", async () => {
  // double sécurité : la fonction pure n'importe aucun module fs
  const source = await read("tools/capcut-track-export-service.mjs");
  const pureFunction = source.slice(source.indexOf("export function appendVectorizeTrackData"), source.indexOf("// ------------------------------------------------------------------ orchestration"));
  assert.ok(pureFunction.length > 500);
  assert.doesNotMatch(pureFunction, /await (copyFile|writeFile|rename|rm|mkdir)\(/);
});
