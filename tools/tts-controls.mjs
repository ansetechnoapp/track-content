export const TTS_SETTING_LIMITS = Object.freeze({
  rate: Object.freeze({ min: -30, max: 30, defaultValue: 2, unit: "%" }),
  pitch: Object.freeze({ min: -40, max: 40, defaultValue: 0, unit: "Hz" }),
  volume: Object.freeze({ min: -20, max: 20, defaultValue: 0, unit: "%" }),
  bass: Object.freeze({ min: -6, max: 6, defaultValue: 0, unit: "dB" }),
  presence: Object.freeze({ min: -6, max: 6, defaultValue: 0, unit: "dB" }),
  brilliance: Object.freeze({ min: -6, max: 6, defaultValue: 0, unit: "dB" }),
});

function boundedInteger(settings, key) {
  const limit = TTS_SETTING_LIMITS[key];
  const rawValue = settings?.[key] ?? limit.defaultValue;
  const value = typeof rawValue === "number" ? rawValue : Number(rawValue);
  if (!Number.isFinite(value) || !Number.isInteger(value) || value < limit.min || value > limit.max) {
    throw new RangeError(`Réglage ${key} invalide : valeur entière attendue entre ${limit.min} et ${limit.max} ${limit.unit}.`);
  }
  return value;
}

export function resolveTtsSettings(value) {
  const settings = value && typeof value === "object" && !Array.isArray(value) ? value : {};
  return Object.freeze({
    rate: boundedInteger(settings, "rate"),
    pitch: boundedInteger(settings, "pitch"),
    volume: boundedInteger(settings, "volume"),
    bass: boundedInteger(settings, "bass"),
    presence: boundedInteger(settings, "presence"),
    brilliance: boundedInteger(settings, "brilliance"),
  });
}

function signed(value, unit) {
  return `${value >= 0 ? "+" : ""}${value}${unit}`;
}

export function edgeTtsProsodyArgs(settings) {
  const resolved = resolveTtsSettings(settings);
  return [
    "--rate", signed(resolved.rate, "%"),
    "--volume", signed(resolved.volume, "%"),
    "--pitch", signed(resolved.pitch, "Hz"),
  ];
}

export function buildTtsToneFilter(settings) {
  const resolved = resolveTtsSettings(settings);
  const filters = [];
  if (resolved.bass !== 0) filters.push(`equalizer=f=120:t=q:w=0.7:g=${resolved.bass}`);
  if (resolved.presence !== 0) filters.push(`equalizer=f=3000:t=q:w=1:g=${resolved.presence}`);
  if (resolved.brilliance !== 0) filters.push(`equalizer=f=8000:t=q:w=0.8:g=${resolved.brilliance}`);
  if (filters.length) filters.push("alimiter=limit=0.95");
  return filters.join(",");
}
