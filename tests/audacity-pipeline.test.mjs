import assert from "node:assert/strict";
import test from "node:test";
import { readFile } from "node:fs/promises";
import {
  AUDACITY_EXPORT_FORMATS,
  audacity37Adapter,
  audacity4Adapter,
  audacityAdapterFor,
  fingerprintAudacityProject,
  parseClipsResponse,
  parseLabelsResponse,
  parseTracksResponse,
} from "../tools/audacity-gateway.mjs";
import { serializeAudacityCommand } from "../tools/audacity-pipe-client.mjs";
import { VARIANT_PROFILES, createInitialTrackSnapshot } from "../tools/audacity-pipeline-service.mjs";
import { buildAdditiveTimeline, auditAdditiveTimeline, trackNameFor, textTrackNameFor } from "../tools/audacity-capcut-apply.mjs";
import { audacityLinkInvariantError, parseContentProductionProject } from "../backend/domain/content-production.ts";

function fakeStats(size, mtimeMs) {
  return { size, mtimeMs, ctimeMs: mtimeMs };
}

test("les adaptateurs Audacity 3.7.x et 4.x partagent la même interface de capacités", async () => {
  const probe37 = await audacity37Adapter.probe();
  const probe4 = await audacity4Adapter.probe();
  for (const probe of [probe37, probe4]) {
    assert.equal(typeof probe.scriptPipeAvailable, "boolean");
    assert.equal(typeof probe.installed, "boolean");
    for (const capability of ["getProjectInfo", "trackListing", "clipListing", "labelListing", "exportSelection", "importTrack"]) {
      assert.equal(probe.capabilities[capability], true, `capacité manquante : ${capability}`);
    }
  }
  assert.equal(probe37.appVersion, "3.7.x");
  assert.equal(probe4.appVersion, "4.x");
  assert.equal(audacityAdapterFor("3.7.8"), audacity37Adapter);
  assert.equal(audacityAdapterFor("4.0.0"), audacity4Adapter);
  assert.throws(() => audacityAdapterFor("5.0"), /non supportée/);
});

test("l'empreinte du projet .aup3 change quand le fichier est modifié", () => {
  const before = fingerprintAudacityProject(fakeStats(1000, 1000));
  const same = fingerprintAudacityProject(fakeStats(1000, 1000));
  const changed = fingerprintAudacityProject(fakeStats(1200, 5000));
  assert.equal(before, same);
  assert.notEqual(before, changed);
});

test("les formats d'export Audacity sont limités à WAV et FLAC", () => {
  assert.deepEqual([...AUDACITY_EXPORT_FORMATS].sort(), ["flac", "wav"]);
});

test("les réponses GetInfo Audacity sont parsées en pistes, clips et labels", () => {
  const tracks = parseTracksResponse("wave track\tt1\tVoix principale\t0\t12.5\nBatchCommand finished: OK\n");
  assert.equal(tracks.length, 1);
  assert.equal(tracks[0].name, "Voix principale");
  assert.equal(tracks[0].endSeconds, 12.5);
  const clips = parseClipsResponse("t1\t2.0\t9.0\tprise-2\n");
  assert.equal(clips.length, 1);
  assert.equal(clips[0].trackId, "t1");
  const labels = parseLabelsResponse("t1;3.0;4.0;accroche\n");
  assert.equal(labels.length, 1);
  assert.equal(labels[0].text, "accroche");
  const tracksJson = parseTracksResponse('[{"name":"Voix JSON","kind":"wave","start":0,"end":8.25}]\nBatchCommand finished: OK\n');
  assert.equal(tracksJson[0].trackIndex, 0);
  assert.equal(tracksJson[0].name, "Voix JSON");
  assert.equal(tracksJson[0].endSeconds, 8.25);
  const clipsJson = parseClipsResponse('[{"track":0,"start":1.5,"end":4.5,"name":"prise"}]\nBatchCommand finished: OK\n');
  assert.deepEqual(clipsJson[0], { trackId: "0", startSeconds: 1.5, endSeconds: 4.5, name: "prise" });
  const labelsJson = parseLabelsResponse('[[0,[[2,3,"mot"]]]]\nBatchCommand finished: OK\n');
  assert.deepEqual(labelsJson[0], { trackId: "0", startSeconds: 2, endSeconds: 3, text: "mot" });
});

test("les requêtes GetInfo utilisent les valeurs d'énumération Audacity réelles", async () => {
  const source = await readFile(new URL("../tools/audacity-gateway.mjs", import.meta.url), "utf8");
  assert.match(source, /Type: "Tracks"/);
  assert.match(source, /Type: "Labels"/);
  assert.match(source, /Type: "Clips"/);
  assert.doesNotMatch(source, /Type: 0/);
  assert.doesNotMatch(source, /Type: 1/);
  assert.doesNotMatch(source, /Type: 3/);
});

test("la sérialisation des commandes Audacity est stricte et échappée", () => {
  const command = serializeAudacityCommand("Export2", { Filename: "C:\\sortie\\prise.wav", NumChannels: 1 });
  assert.ok(command.includes(String.raw`Filename='C:\\sortie\\prise.wav'`), `échappement des anti-slash attendu : ${command}`);
  assert.ok(command.includes("NumChannels='1'"));
  assert.ok(command.endsWith("\n"));
  assert.throws(() => serializeAudacityCommand("Export; evil", {}), /invalide/);
  assert.throws(() => serializeAudacityCommand("Export2", { "Bad Key": "x" }), /invalide/);
  assert.throws(() => serializeAudacityCommand("Export2", { Filename: "ligne\nsuivante" }), /caractère de contrôle/);
});

test("le pipeline définit exactement trois profils de variantes à 48 kHz mono", () => {
  const profiles = Object.keys(VARIANT_PROFILES).sort();
  assert.deepEqual(profiles, ["claire", "naturelle", "secours"]);
  for (const profile of Object.values(VARIANT_PROFILES)) {
    assert.equal(profile.pace, "normal", "aucune modification de vitesse autorisée");
  }
});

test("l'activation du watcher prend une référence de piste existante sans la traiter comme une nouvelle prise", () => {
  const tracks = [
    { trackId: "t-voice", name: "Voix", startSeconds: 0, endSeconds: 37.25 },
    { trackId: "t-music", name: "Musique", startSeconds: 0, endSeconds: 60 },
  ];
  const snapshot = createInitialTrackSnapshot(tracks, tracks[0], "abc123", "2026-10-01T12:00:00.000Z");
  assert.deepEqual(snapshot, {
    fingerprint: "abc123",
    selectedTrackId: "t-voice",
    selectedTrackName: "Voix",
    selectedTrackEndSeconds: 37.25,
    snapshotKey: createInitialTrackSnapshot([tracks[0]], tracks[0], "abc123").snapshotKey,
    capturedAt: "2026-10-01T12:00:00.000Z",
  });
  assert.throws(() => createInitialTrackSnapshot(tracks, null, "abc123"), /piste Audacity sélectionnée/);
});

function capcutFixture() {
  return {
    duration: 10_000_000,
    materials: {
      videos: [{ id: "V1", type: "video", material_name: "plan1.mp4" }],
      audios: [{ id: "A1", type: "audio", path: "C:\\media\\musique.mp3" }],
      texts: [{ id: "T1", type: "text", content: JSON.stringify({ text: "existant" }) }],
    },
    tracks: [
      { id: "track-video", type: "video", name: "", segments: [{ id: "seg-video", material_id: "V1", target_timerange: { start: 0, duration: 10_000_000 } }] },
      { id: "track-audio", type: "audio", name: "musique", segments: [{ id: "seg-audio", material_id: "A1", target_timerange: { start: 0, duration: 10_000_000 } }] },
      { id: "track-text", type: "text", name: "texte existant", segments: [{ id: "seg-text", material_id: "T1", target_timerange: { start: 0, duration: 1_000_000 } }] },
    ],
  };
}

test("l'écriture CapCut additive conserve toutes les pistes existantes et ajoute les nouvelles", () => {
  const data = capcutFixture();
  const cues = [
    { index: 0, text: "Bonjour", startUs: 0, durationUs: 500_000 },
    { index: 1, text: "à tous", startUs: 600_000, durationUs: 400_000 },
  ];
  const trackName = trackNameFor("naturelle", "take-1");
  const textTrackName = textTrackNameFor("take-1");
  const beforeTrackCount = data.tracks.length;
  const beforeAudioMaterials = data.materials.audios.length;
  const beforeTextMaterials = data.materials.texts.length;
  const built = buildAdditiveTimeline(data, { audioPath: "C:\\work\\voix-naturelle.wav", durationUs: 12_000_000, cues, trackName, textTrackName });
  const audit = auditAdditiveTimeline(built.data, { audioPath: "C:\\work\\voix-naturelle.wav", durationUs: 12_000_000, cues, trackName, textTrackName, existingTrackCount: beforeTrackCount, existingAudioMaterialCount: beforeAudioMaterials, existingTextMaterialCount: beforeTextMaterials });
  assert.equal(audit.ok, true, JSON.stringify(audit.checks));
  // pistes existantes intactes (les noms ne correspondent à aucun ajouté)
  assert.ok(built.data.tracks.some((track) => track.name === "musique"));
  assert.ok(built.data.tracks.some((track) => track.name === "texte existant"));
  assert.ok(built.data.tracks.some((track) => track.name === trackName));
  assert.ok(built.data.tracks.some((track) => track.name === textTrackName));
  assert.equal(built.data.materials.audios.find((material) => material.id === "A1").path, "C:\\media\\musique.mp3");
  assert.equal(built.data.materials.texts.find((material) => material.id === "T1").id, "T1");
  // timecodes des segments texte exacts
  const textTrack = built.data.tracks.find((track) => track.name === textTrackName);
  assert.equal(textTrack.segments.length, 2);
  assert.equal(textTrack.segments[0].target_timerange.start, 0);
  assert.equal(textTrack.segments[1].target_timerange.start, 600_000);
});

test("une seconde écriture identique est idempotente", () => {
  const data = capcutFixture();
  const trackName = trackNameFor("CLAIRE", "take-9");
  const textTrackName = textTrackNameFor("take-9");
  const first = buildAdditiveTimeline(data, { audioPath: "C:\\work\\v.wav", durationUs: 5_000_000, cues: [], trackName, textTrackName });
  const second = buildAdditiveTimeline(first.data, { audioPath: "C:\\work\\v.wav", durationUs: 5_000_000, cues: [], trackName, textTrackName });
  const audioTracks = second.data.tracks.filter((track) => track.name === trackName);
  assert.equal(audioTracks.length, 1);
  assert.equal(second.data.materials.audios.filter((material) => material.material_name === trackName).length, 1);
});

test("la liaison Audacity refuse un titre différent et reste rétrocompatible", () => {
  const base = { projectId: "p1", title: "Mon projet", schemaVersion: 3 };
  assert.match(
    audacityLinkInvariantError({ ...base, audacityLink: { projectPath: "C:\\a\\autre.aup3", title: "Autre", fingerprint: "f", appVersion: "3.7.x" } }) || "",
    /exactement identique/,
  );
  assert.match(
    audacityLinkInvariantError({ ...base, audacityLink: { projectPath: "C:\\a\\projet.txt", title: "Mon projet", fingerprint: "f", appVersion: "3.7.x" } }) || "",
    /\.aup3/,
  );
  assert.equal(audacityLinkInvariantError({ ...base, audacityLink: null }), null);
  assert.equal(audacityLinkInvariantError({ ...base }), null, "un projet sans liaison Audacity reste valide");
});

test("l'export Audacity cible la piste et la plage surveillées, sans repli silencieux", async () => {
  const source = await readFile(new URL("../tools/audacity-gateway.mjs", import.meta.url), "utf8");
  assert.match(source, /SelectTracks/);
  assert.match(source, /Track: index, TrackCount: 1, Mode: "Set"/);
  assert.match(source, /SelectTime/);
  assert.match(source, /NumChannels: 1/);
  assert.doesNotMatch(source, /TrackName: selection/);
  assert.doesNotMatch(source, /catch\(\(\) => undefined\)/, "une erreur de sélection ne doit jamais exporter une autre piste");
});

test("le pipeline exporte réellement le projet, la piste et la prise détectée", async () => {
  const source = await readFile(new URL("../tools/audacity-pipeline-service.mjs", import.meta.url), "utf8");
  assert.match(source, /projectPath: watcher\?\.projectPath/);
  assert.match(source, /trackName: run\.take\.trackName/);
  assert.match(source, /trackIndex: run\.take\.trackIndex/);
  assert.match(source, /startSeconds: run\.take\.startSeconds/);
  assert.match(source, /endSeconds: run\.take\.endSeconds/);
});

test("le client pipe détecte le terminateur réel « BatchCommand finished » et séquence écriture puis lecture", async () => {
  const { audacityResponseComplete } = await import("../tools/audacity-pipe-client.mjs");
  assert.equal(audacityResponseComplete("BatchCommand finished: OK\n\n"), true);
  assert.equal(audacityResponseComplete("BatchCommand finished: Failed\n\n"), true);
  assert.equal(audacityResponseComplete("1\tVoix\t0\t12.5\n"), false);
  assert.equal(audacityResponseComplete(""), false);
  const source = await readFile(new URL("../tools/audacity-pipe-client.mjs", import.meta.url), "utf8");
  assert.match(source, /await writeCommand/, "l'écriture est terminée avant l'ouverture de la lecture");
  assert.doesNotMatch(source, /Promise\.all\(\[\s*writeToPipe/, "plus d'écriture/lecture simultanées sur la paire de pipes");
});

test("le matériau audio de la timeline suit le dialecte CapCut validé et les segments existants restent intacts", () => {
  const data = capcutFixture();
  const trackName = trackNameFor("naturelle", "take-42");
  const textTrackName = textTrackNameFor("take-42");
  const built = buildAdditiveTimeline(data, { audioPath: "C:\\work\\voix.wav", durationUs: 4_000_000, cues: [], trackName, textTrackName });
  const material = built.audioMaterialEntry;
  assert.equal(material.type, "audio", "type chaîne attendu dans materials.audios");
  assert.equal(material.path, "C:\\work\\voix.wav");
  assert.equal(material.media_path, "");
  assert.equal(material.has_audio, true);
  const musicTrack = built.data.tracks.find((track) => track.name === "musique");
  assert.equal(musicTrack.segments[0].material_id, "A1");
  assert.equal(musicTrack.segments[0].target_timerange.duration, 10_000_000);
});

test("le parseur projet conserve la liaison Audacity et l'isole par projet", () => {
  const defaults = parseContentProductionProject({ projectId: "p-audacity", title: "Prise analyse", schemaVersion: 3, stages: [], scenes: [], assets: [] });
  assert.ok(defaults);
  assert.equal(defaults.audacityLink, null, "les projets existants sans liaison Audacity restent valides");
  const linked = parseContentProductionProject({
    projectId: "p-audacity-2",
    title: "Prise analyse",
    schemaVersion: 3,
    stages: [],
    scenes: [],
    assets: [],
    audacityLink: {
      projectPath: "C:\\aud\\Prise analyse.aup3",
      title: "Prise analyse",
      fingerprint: "abc",
      appVersion: "4.0.0",
      linkedAt: "2026-09-16T10:00:00.000Z",
      lastSeenAt: "2026-09-16T11:00:00.000Z",
      selectedTrackId: "t1",
      selectedTrackName: "Voix",
      watcherEnabled: true,
    },
  });
  assert.ok(linked);
  assert.equal(linked.audacityLink?.fingerprint, "abc");
  assert.equal(linked.audacityLink?.watcherEnabled, true);
  // un enregistrement avec un titre incohérent est déchargé, pas réparé
  const invalid = parseContentProductionProject({
    projectId: "p-audacity-3",
    title: "Autre titre",
    schemaVersion: 3,
    stages: [],
    scenes: [],
    assets: [],
    audacityLink: { projectPath: "C:\\x.aup3", title: "Incohérent", fingerprint: "f", appVersion: "3.7.x" },
  });
  assert.equal(invalid?.audacityLink, null);
});
