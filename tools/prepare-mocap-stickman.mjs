#!/usr/bin/env node

import { mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const projectRoot = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const sourceDirectory = path.join(projectRoot, "work", "stickman-mocap-5s", "source");
const asfPath = path.join(sourceDirectory, "90.asf");
const amcPath = path.join(sourceDirectory, "90_17.amc");
const outputPath = path.join(projectRoot, "app", "domain", "mocap-stickman-hyperframes", "data", "stickman-mocap-5s.json");

const OUTPUT_FRAMES = 150;
const SOURCE_START = 120;
const SOURCE_END = 604;

const identity = () => [1, 0, 0, 0, 1, 0, 0, 0, 1];

function multiply(a, b) {
  return [
    a[0] * b[0] + a[1] * b[3] + a[2] * b[6],
    a[0] * b[1] + a[1] * b[4] + a[2] * b[7],
    a[0] * b[2] + a[1] * b[5] + a[2] * b[8],
    a[3] * b[0] + a[4] * b[3] + a[5] * b[6],
    a[3] * b[1] + a[4] * b[4] + a[5] * b[7],
    a[3] * b[2] + a[4] * b[5] + a[5] * b[8],
    a[6] * b[0] + a[7] * b[3] + a[8] * b[6],
    a[6] * b[1] + a[7] * b[4] + a[8] * b[7],
    a[6] * b[2] + a[7] * b[5] + a[8] * b[8],
  ];
}

function transpose(m) {
  return [m[0], m[3], m[6], m[1], m[4], m[7], m[2], m[5], m[8]];
}

function transform(m, v) {
  return [
    m[0] * v[0] + m[1] * v[1] + m[2] * v[2],
    m[3] * v[0] + m[4] * v[1] + m[5] * v[2],
    m[6] * v[0] + m[7] * v[1] + m[8] * v[2],
  ];
}

function add(a, b) {
  return [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
}

function rotationX(angle) {
  const c = Math.cos(angle);
  const s = Math.sin(angle);
  return [1, 0, 0, 0, c, -s, 0, s, c];
}

function rotationY(angle) {
  const c = Math.cos(angle);
  const s = Math.sin(angle);
  return [c, 0, s, 0, 1, 0, -s, 0, c];
}

function rotationZ(angle) {
  const c = Math.cos(angle);
  const s = Math.sin(angle);
  return [c, -s, 0, s, c, 0, 0, 0, 1];
}

// transforms3d.euler.euler2mat(..., "sxyz"): rotations around fixed X, Y, Z axes.
function eulerXYZ(degrees) {
  const [x = 0, y = 0, z = 0] = degrees.map((value) => value * Math.PI / 180);
  return multiply(rotationZ(z), multiply(rotationY(y), rotationX(x)));
}

function parseAsf(text) {
  const boneSection = text.split(":bonedata")[1].split(":hierarchy")[0];
  const hierarchySection = text.split(":hierarchy")[1];
  const bones = new Map();

  for (const match of boneSection.matchAll(/\bbegin\s+([\s\S]*?)\s+end\b/g)) {
    const lines = match[1].split(/\r?\n/).map((line) => line.trim()).filter(Boolean);
    const bone = { name: "", direction: [0, 0, 0], length: 0, axis: [0, 0, 0], dof: [], parent: null, children: [] };
    for (const line of lines) {
      const parts = line.split(/\s+/);
      if (parts[0] === "name") bone.name = parts[1];
      if (parts[0] === "direction") bone.direction = parts.slice(1, 4).map(Number);
      if (parts[0] === "length") bone.length = Number(parts[1]);
      if (parts[0] === "axis") bone.axis = parts.slice(1, 4).map(Number);
      if (parts[0] === "dof") bone.dof = parts.slice(1);
    }
    bone.C = eulerXYZ(bone.axis);
    bone.Cinv = transpose(bone.C);
    bones.set(bone.name, bone);
  }

  const root = { name: "root", direction: [0, 0, 0], length: 0, axis: [0, 0, 0], dof: [], parent: null, children: [], C: identity(), Cinv: identity() };
  bones.set("root", root);
  for (const rawLine of hierarchySection.split(/\r?\n/)) {
    const parts = rawLine.trim().split(/\s+/);
    if (parts.length < 2 || parts[0] === "begin") continue;
    const parent = bones.get(parts[0]);
    if (!parent) continue;
    for (const childName of parts.slice(1)) {
      const child = bones.get(childName);
      if (!child) continue;
      child.parent = parent.name;
      parent.children.push(child.name);
    }
  }
  return bones;
}

function parseAmc(text) {
  const frames = [];
  let current = null;
  for (const rawLine of text.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (!line || line.startsWith("#") || line.startsWith(":")) continue;
    if (/^\d+$/.test(line)) {
      current = { number: Number(line), motion: {} };
      frames.push(current);
      continue;
    }
    if (!current) continue;
    const parts = line.split(/\s+/);
    current.motion[parts[0]] = parts.slice(1).map(Number);
  }
  return frames;
}

function calculatePose(bones, frame) {
  const coordinates = {};
  const matrices = {};
  const rootMotion = frame.motion.root;
  coordinates.root = rootMotion.slice(0, 3);
  matrices.root = eulerXYZ(rootMotion.slice(3, 6));

  function visit(parentName) {
    const parent = bones.get(parentName);
    for (const childName of parent.children) {
      const bone = bones.get(childName);
      const channels = frame.motion[childName] ?? [];
      const rotation = [0, 0, 0];
      bone.dof.forEach((dof, index) => {
        const axis = dof === "rx" ? 0 : dof === "ry" ? 1 : 2;
        rotation[axis] = channels[index] ?? 0;
      });
      const local = multiply(bone.C, multiply(eulerXYZ(rotation), bone.Cinv));
      matrices[childName] = multiply(matrices[parentName], local);
      const extent = transform(matrices[childName], bone.direction.map((value) => value * bone.length));
      coordinates[childName] = add(coordinates[parentName], extent);
      visit(childName);
    }
  }
  visit("root");
  return coordinates;
}

function lerp(a, b, amount) {
  return a + (b - a) * amount;
}

function interpolatePose(left, right, amount) {
  const pose = {};
  for (const name of Object.keys(left)) pose[name] = left[name].map((value, axis) => lerp(value, right[name][axis], amount));
  return pose;
}

function round(value) {
  return Math.round(value * 1000) / 1000;
}

function projectPose(pose) {
  return Object.fromEntries(Object.entries(pose).map(([name, [x, y, z]]) => [name, [round(z), round(y), round(x)]]));
}

const [asfText, amcText] = await Promise.all([readFile(asfPath, "utf8"), readFile(amcPath, "utf8")]);
const bones = parseAsf(asfText);
const sourceFrames = parseAmc(amcText);
const sourcePoses = sourceFrames.map((frame) => calculatePose(bones, frame));

const frames = Array.from({ length: OUTPUT_FRAMES }, (_, outputFrame) => {
  const sourceIndex = SOURCE_START + outputFrame * (SOURCE_END - SOURCE_START) / (OUTPUT_FRAMES - 1);
  const lower = Math.floor(sourceIndex);
  const upper = Math.min(sourcePoses.length - 1, Math.ceil(sourceIndex));
  const pose = interpolatePose(sourcePoses[lower], sourcePoses[upper], sourceIndex - lower);
  return {
    outputFrame,
    sourceFrame: round(sourceIndex + 1),
    joints: projectPose(pose),
  };
});

const standingFeet = frames.slice(0, 60).flatMap((frame) => [frame.joints.ltoes[1], frame.joints.rtoes[1]]).sort((a, b) => a - b);
const floorY = standingFeet[Math.floor(standingFeet.length * 0.2)];
const checkpoints = [0, 18, 36, 54, 72, 90, 108, 126, 149].map((outputFrame, index) => ({
  index: index + 1,
  outputFrame,
  timeSeconds: round(outputFrame / 30),
  sourceFrame: frames[outputFrame].sourceFrame,
  label: ["mise en place", "anticipation", "départ", "accélération", "contact", "déséquilibre", "chute", "impact", "immobilisation"][index],
}));

const payload = {
  metadata: {
    title: "Le test scientifique de la peau de banane",
    outputFps: 30,
    outputFrames: OUTPUT_FRAMES,
    durationSeconds: 5,
    sourceFps: 120,
    sourceStartFrame: SOURCE_START + 1,
    sourceEndFrame: SOURCE_END + 1,
    source: "CMU Graphics Lab Motion Capture Database · Subject 90 · Trial 17 · BannanaPeelSlip",
    sourceUrl: "https://mocap.cs.cmu.edu/search.php?subjectnumber=90",
    licenseStatement: "The dataset of motions is free for all uses.",
    projection: "side view: horizontal=Z, vertical=Y, depth=X",
    floorY: round(floorY),
    bananaWorldX: 8.8,
    checkpoints,
  },
  frames,
};

await mkdir(path.dirname(outputPath), { recursive: true });
await writeFile(outputPath, `${JSON.stringify(payload)}\n`, "utf8");
console.log(JSON.stringify({ outputPath, sourceFrames: sourceFrames.length, outputFrames: frames.length, floorY: payload.metadata.floorY, checkpoints }, null, 2));
