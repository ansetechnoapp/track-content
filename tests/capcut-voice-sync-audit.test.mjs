import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";
import { auditVoiceSyncMetadata, auditVoiceSyncTimeline, buildVoiceSyncTimeline, preflightCapcutVoiceSync, registerVoiceSyncMedia } from "../tools/capcut-voice-sync-service.mjs";

const cues = [
  { index: 0, text: "Un", startUs: 100_000, durationUs: 250_000 },
  { index: 1, text: "mot", startUs: 600_000, durationUs: 200_000 },
];

test("la réparation CapCut construit un payload déterministe et l’audit confirme chaque mot", () => {
  const built = buildVoiceSyncTimeline({
    id: "timeline",
    duration: 5_000_000,
    tracks: [],
    materials: { texts: [], audios: [] },
  }, { cues, audioPath: "C:/work/voix-propre.wav", offsetUs: 300_000, audioDurationUs: 800_000 });
  const audit = auditVoiceSyncTimeline(built.data, { cues, audioPath: "C:/work/voix-propre.wav", offsetUs: 300_000, audioDurationUs: 800_000 });
  assert.equal(audit.ok, true);
  assert.deepEqual(audit.checks, { oneTextTrack: true, oneAudioTrack: true, wordSegments: true, audioSegment: true });
  assert.equal(audit.textSegmentCount, 2);
  assert.equal(audit.audioSegmentCount, 1);
});

test("l’audit détecte une modification silencieuse d’un timecode", () => {
  const built = buildVoiceSyncTimeline({ duration: 5_000_000, tracks: [], materials: { texts: [], audios: [] } }, { cues, audioPath: "C:/work/voix-propre.wav", audioDurationUs: 800_000 });
  built.data.tracks.find((track) => track.type === "text").segments[1].target_timerange.start += 1_000;
  const audit = auditVoiceSyncTimeline(built.data, { cues, audioPath: "C:/work/voix-propre.wav", audioDurationUs: 800_000 });
  assert.equal(audit.ok, false);
  assert.equal(audit.checks.wordSegments, false);
});

test("la construction refuse une durée audio plus courte que le dernier mot", () => {
  assert.throws(() => buildVoiceSyncTimeline({ duration: 5_000_000, tracks: [], materials: { texts: [], audios: [] } }, { cues, audioPath: "C:/work/voix-propre.wav", audioDurationUs: 700_000 }), /plus courte que le dernier mot/);
});

test("une nouvelle synchronisation supprime les anciennes pistes module sans toucher aux autres pistes", () => {
  const built = buildVoiceSyncTimeline({
    duration: 5_000_000,
    tracks: [
      { type: "text", name: "VOIX OFF · MOTS SYNCHRONISÉS · BAS SÉCURISÉ", segments: [{ material_id: "OLD-TEXT" }] },
      { type: "text", name: "TEXTE MANUEL", segments: [{ material_id: "KEEP-TEXT" }] },
    ],
    materials: { texts: [{ id: "OLD-TEXT", content: JSON.stringify({ text: "ancien" }) }, { id: "KEEP-TEXT", content: JSON.stringify({ text: "manuel" }) }], audios: [] },
  }, { cues, audioPath: "C:/work/voix-propre.wav", audioDurationUs: 800_000 });
  assert.equal(built.data.tracks.some((track) => track.name === "VOIX OFF · MOTS SYNCHRONISÉS · BAS SÉCURISÉ"), true);
  assert.equal(built.data.materials.texts.some((material) => material.id === "OLD-TEXT"), false);
  assert.equal(built.data.materials.texts.some((material) => material.id === "KEEP-TEXT"), true);
});

test("le mode Desktop ajoute des pistes nommées et conserve toutes les pistes CapCut préexistantes", () => {
  const existingTracks = [
    { type: "text", name: "VOIX OFF · MOTS SYNCHRONISÉS · BAS SÉCURISÉ", segments: [{ material_id: "OLD-TEXT" }] },
    { type: "audio", name: "MUSIQUE", segments: [{ material_id: "KEEP-AUDIO" }] },
  ];
  const existingMaterials = {
    texts: [{ id: "OLD-TEXT", type: "text", content: JSON.stringify({ text: "ne pas retirer" }) }],
    audios: [{ id: "KEEP-AUDIO", type: "audio", path: "C:/project/music.mp3" }],
  };
  const trackNames = { text: "Track Content · Mots synchronisés · op-12345678", audio: "Track Content · Voix · op-12345678" };
  const built = buildVoiceSyncTimeline({
    duration: 5_000_000,
    tracks: existingTracks,
    materials: existingMaterials,
  }, { cues, audioPath: "C:/project/voice.wav", audioDurationUs: 800_000, trackNames, replaceManagedTracks: false });
  assert.deepEqual(built.data.tracks.slice(0, existingTracks.length), existingTracks);
  assert.deepEqual(built.data.materials.texts[0], existingMaterials.texts[0]);
  assert.deepEqual(built.data.materials.audios[0], existingMaterials.audios[0]);
  assert.equal(built.data.tracks.filter((track) => [trackNames.text, trackNames.audio].includes(track.name)).length, 2);
  assert.equal(auditVoiceSyncTimeline(built.data, { cues, audioPath: "C:/project/voice.wav", audioDurationUs: 800_000, trackNames }).ok, true);
});

test("la réparation conserve les dialectes de matériaux CapCut subtitle et extract_music", () => {
  const built = buildVoiceSyncTimeline({
    duration: 5_000_000,
    tracks: [
      { type: "text", segments: [{ type: "text", clip: {} }] },
      { type: "audio", segments: [{ type: "audio" }] },
    ],
    materials: {
      texts: [{ id: "PROTO-TEXT", type: "subtitle", content: JSON.stringify({ text: "prototype", styles: [] }) }],
      audios: [{ id: "PROTO-AUDIO", type: "extract_music", path: "C:/old.mp3" }],
    },
  }, { cues, audioPath: "C:/work/voix-propre.wav", audioDurationUs: 800_000 });
  assert.equal(built.data.materials.texts.at(-1).type, "subtitle");
  assert.equal(built.data.materials.audios.at(-1).type, "extract_music");
});

test("le preflight refuse une clé d’opération forgée avant tout accès CapCut", async () => {
  await assert.rejects(() => preflightCapcutVoiceSync({ operationId: "retry-invalide", draftId: "draft", title: "Titre", cues, audioPath: "C:/missing.wav" }), /identifiant de synchronisation CapCut est invalide/);
});

test("l’audit des métadonnées exige une seule inscription audio et une durée cohérente", () => {
  const metadata = {
    tm_duration: 900_000,
    draft_materials: [{ type: 0, value: [{ file_Path: "C:/work/voix-propre.wav", metetype: "music", duration: 800_000 }] }],
  };
  const audit = auditVoiceSyncMetadata(metadata, { audioPath: "C:\\work\\voix-propre.wav", durationUs: 800_000, timelineDurationUs: 900_000 });
  assert.equal(audit.ok, true);
  metadata.draft_materials[0].value.push({ ...metadata.draft_materials[0].value[0] });
  assert.equal(auditVoiceSyncMetadata(metadata, { audioPath: "C:/work/voix-propre.wav", durationUs: 800_000, timelineDurationUs: 900_000 }).ok, false);
});

test("l’inscription du WAV est idempotente et met à jour l’index racine CapCut", async () => {
  const root = await mkdtemp(path.join(tmpdir(), "track-content-voice-meta-"));
  const projectPath = path.join(root, "copy");
  const audioPath = path.join(root, "voix-propre.wav");
  try {
    await writeFile(audioPath, Buffer.from("wav"));
    await mkdir(projectPath, { recursive: true });
    await writeFile(path.join(projectPath, "draft_meta_info.json"), JSON.stringify({ tm_duration: 1_000_000, draft_materials: [{ type: 0, value: [] }], draft_timeline_materials_size_: 10 }));
    await writeFile(path.join(root, "root_meta_info.json"), JSON.stringify({ all_draft_store: [{ draft_fold_path: projectPath.replaceAll("\\", "/"), draft_timeline_materials_size_: 10 }] }));
    const first = await registerVoiceSyncMedia(projectPath, audioPath, { durationUs: 800_000, timelineDurationUs: 900_000, byteCount: 3 });
    const second = await registerVoiceSyncMedia(projectPath, audioPath, { durationUs: 800_000, timelineDurationUs: 900_000, byteCount: 3 });
    assert.equal(first.registered, true);
    assert.equal(second.registered, false);
    const metadata = JSON.parse(await readFile(path.join(projectPath, "draft_meta_info.json"), "utf8"));
    assert.equal(metadata.draft_timeline_materials_size_, 13);
    assert.equal(auditVoiceSyncMetadata(metadata, { audioPath, durationUs: 800_000, timelineDurationUs: 900_000 }).ok, true);
    assert.equal(JSON.parse(await readFile(path.join(root, "root_meta_info.json"), "utf8")).all_draft_store[0].draft_timeline_materials_size_, 13);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});
