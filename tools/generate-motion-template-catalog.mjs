import { writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  MOTION_TEMPLATE_BACKGROUND_MODES,
  MOTION_TEMPLATE_CATEGORIES,
  MOTION_TEMPLATE_DEFAULT_DURATION_SECONDS,
  MOTION_TEMPLATE_FORMATS,
  MOTION_TEMPLATE_FPS,
  MOTION_TEMPLATE_IMAGE_MODES,
  MOTION_TEMPLATE_IMAGES_PER_SECOND,
  MOTION_TEMPLATE_MAX_DURATION_SECONDS,
  MOTION_TEMPLATE_MIN_DURATION_SECONDS,
  MOTION_TEMPLATE_VERSION,
  MOTION_TEMPLATE_CATALOG,
  TEMPLATE_AUTOMATION_MODES,
  TEMPLATE_EFFECTS,
  TEMPLATE_LAYOUTS,
  TEMPLATE_MOTIONS,
  TEMPLATE_TRANSITIONS,
} from "../backend/domain/motion-template-catalog.ts";
import { desktopRoot } from "./desktop-root.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const destination = path.join(desktopRoot(root), "resources/motion-template-catalog.v1.json");
const document = {
  schema_version: 1,
  source: "backend/domain/motion-template-catalog.ts",
  template_version: MOTION_TEMPLATE_VERSION,
  fps: MOTION_TEMPLATE_FPS,
  minimum_duration_seconds: MOTION_TEMPLATE_MIN_DURATION_SECONDS,
  maximum_duration_seconds: MOTION_TEMPLATE_MAX_DURATION_SECONDS,
  default_duration_seconds: MOTION_TEMPLATE_DEFAULT_DURATION_SECONDS,
  images_per_second: MOTION_TEMPLATE_IMAGES_PER_SECOND,
  image_modes: MOTION_TEMPLATE_IMAGE_MODES,
  formats: MOTION_TEMPLATE_FORMATS,
  background_modes: MOTION_TEMPLATE_BACKGROUND_MODES,
  layouts: TEMPLATE_LAYOUTS,
  motions: TEMPLATE_MOTIONS,
  transitions: TEMPLATE_TRANSITIONS,
  effects: TEMPLATE_EFFECTS,
  automation_modes: TEMPLATE_AUTOMATION_MODES,
  categories: MOTION_TEMPLATE_CATEGORIES,
  templates: MOTION_TEMPLATE_CATALOG,
};

await writeFile(destination, `${JSON.stringify(document, null, 2)}\n`, "utf8");
process.stdout.write(`Catalogue Motion natif synchronisé : ${MOTION_TEMPLATE_CATALOG.length} templates → ${destination}\n`);
