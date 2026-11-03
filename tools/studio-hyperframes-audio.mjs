function seconds(microseconds) {
  return Number((microseconds / 1_000_000).toFixed(6));
}

function ffNumber(value) {
  if (!Number.isFinite(value)) throw new Error("Une valeur de mixage audio n’est pas finie.");
  return Number(value.toFixed(6)).toString();
}

function ifExpression(condition, yes, no) {
  return "if(" + condition + "," + yes + "," + no + ")";
}

function envelopeExpression(points, time) {
  if (!points?.length) return "1";
  const sorted = [...points].sort((left, right) => left.timeUs - right.timeUs);
  let expression = ffNumber(sorted[sorted.length - 1].gain);
  for (let index = sorted.length - 2; index >= 0; index -= 1) {
    const left = sorted[index];
    const right = sorted[index + 1];
    const leftTime = seconds(left.timeUs);
    const rightTime = seconds(right.timeUs);
    const slope = ffNumber((right.gain - left.gain) / Math.max(0.000001, rightTime - leftTime));
    const line = ffNumber(left.gain) + "+(" + slope + ")*(" + time + "-" + ffNumber(leftTime) + ")";
    expression = ifExpression("lt(" + time + "," + ffNumber(rightTime) + ")", line, expression);
  }
  const first = sorted[0];
  return ifExpression("lt(" + time + "," + ffNumber(seconds(first.timeUs)) + ")", ffNumber(first.gain), expression);
}

function fadeExpression(durationUs, fadeInUs, fadeOutUs, time) {
  const duration = seconds(durationUs);
  const fadeIn = seconds(fadeInUs);
  const fadeOut = seconds(fadeOutUs);
  let result = "1";
  if (fadeOut > 0) {
    const fadeOutStart = duration - fadeOut;
    const linear = "max(0, (" + ffNumber(duration) + "-" + time + ")/" + ffNumber(fadeOut) + ")";
    result = ifExpression("lt(" + time + "," + ffNumber(fadeOutStart) + ")", "1", linear);
  }
  if (fadeIn > 0) {
    const linear = "max(0,min(1," + time + "/" + ffNumber(fadeIn) + "))";
    result = "(" + ifExpression("lt(" + time + "," + ffNumber(fadeIn) + ")", linear, "1") + ")*(" + result + ")";
  }
  return result;
}

function duckingExpression(source, voices, time) {
  const ducking = source.ducking;
  if (!ducking) return "1";
  const target = Number(ducking.target_gain);
  const attack = seconds(Number(ducking.attack_us || 0));
  const release = seconds(Number(ducking.release_us || 0));
  if (!Number.isFinite(target) || target < 0 || target > 1) throw new Error("Le gain de ducking doit être compris entre 0 et 1.");
  let expression = "1";
  for (const voiceId of ducking.voice_clip_ids || []) {
    for (const voice of voices.filter((item) => item.clipId === voiceId)) {
      const start = seconds(voice.startUs - source.startUs);
      const end = seconds(voice.endUs - source.startUs);
      if (end <= 0 || start >= seconds(source.durationUs)) continue;
      const attackEnd = start + attack;
      const releaseEnd = end + release;
      const down = attack > 0
        ? "(1-" + ffNumber(1 - target) + "*(" + time + "-" + ffNumber(start) + ")/" + ffNumber(attack) + ")"
        : ffNumber(target);
      const up = release > 0
        ? "(" + ffNumber(target) + "+(1-" + ffNumber(target) + ")*(" + time + "-" + ffNumber(end) + ")/" + ffNumber(release) + ")"
        : "1";
      const voiceExpr = ifExpression("lt(" + time + "," + ffNumber(start) + ")", "1",
        ifExpression("lt(" + time + "," + ffNumber(attackEnd) + ")", down,
          ifExpression("lt(" + time + "," + ffNumber(end) + ")", ffNumber(target),
            ifExpression("lt(" + time + "," + ffNumber(releaseEnd) + ")", up, "1"))));
      expression = "min(" + expression + "," + voiceExpr + ")";
    }
  }
  return expression;
}

export function buildAudioMixPlan(prepared, sources = prepared.audioSources || [], inputOffset = 0) {
  const intersecting = [];
  for (const source of sources) {
    const startUs = Math.max(source.startUs, prepared.range.startUs);
    const endUs = Math.min(source.endUs, prepared.range.endUs);
    if (endUs <= startUs) continue;
    intersecting.push({
      ...source,
      outputStartUs: startUs - prepared.range.startUs,
      outputDurationUs: endUs - startUs,
      clipOffsetUs: startUs - source.startUs,
      sourceOffsetUs: source.sourceInUs + (startUs - source.startUs) * source.playbackRate,
    });
  }
  if (!intersecting.length) return { hasAudio: false, inputArgs: [], filterComplex: "", tracks: [] };
  const voices = intersecting.filter((source) => source.kind === "voiceover");
  const inputArgs = [];
  const filters = [];
  const tracks = [];
  for (const [index, source] of intersecting.entries()) {
    const sourceDurationUs = Math.ceil(source.outputDurationUs * source.playbackRate);
    const inputStartUs = source.sourceOffsetUs;
    inputArgs.push("-ss", String(seconds(inputStartUs)), "-t", String(seconds(sourceDurationUs)), "-i", source.path);
    const clipTime = "(t+" + ffNumber(seconds(source.clipOffsetUs)) + ")";
    const fade = fadeExpression(source.durationUs, source.fadeInUs || 0, source.fadeOutUs || 0, clipTime);
    const envelope = envelopeExpression(source.envelope || [], clipTime);
    const ducking = duckingExpression(source, voices, clipTime);
    const volume = ffNumber(source.gain ?? 1) + "*(" + fade + ")*(" + envelope + ")*(" + ducking + ")";
    const channelExpression = "val(ch)*(" + volume + ")";
    const outputStartMs = Math.max(0, Math.round(source.outputStartUs / 1_000));
    const outputDuration = seconds(source.outputDurationUs);
    filters.push("[" + (index + inputOffset) + ":a:0]aresample=48000,atrim=duration=" + ffNumber(outputDuration)
      + ",asetpts=PTS-STARTPTS,aeval=exprs='" + channelExpression + "':c=same,adelay=" + outputStartMs + "|" + outputStartMs + "[a"
      + index + "]");
    tracks.push({
      clipId: source.clipId,
      assetId: source.assetId,
      kind: source.kind,
      startUs: source.startUs,
      durationUs: source.durationUs,
      sourceInUs: source.sourceInUs,
      outputStartUs: source.outputStartUs,
      outputDurationUs: source.outputDurationUs,
      gain: source.gain,
      fadeInUs: source.fadeInUs || 0,
      fadeOutUs: source.fadeOutUs || 0,
    });
  }
  const labels = intersecting.map((_, index) => "[a" + index + "]").join("");
  filters.push(labels + "amix=inputs=" + intersecting.length + ":duration=longest:dropout_transition=0:normalize=0,atrim=duration="
    + ffNumber(prepared.durationSeconds) + ",asetpts=PTS-STARTPTS[aout]");
  return { hasAudio: true, inputArgs, filterComplex: filters.join(";\n"), tracks };
}

