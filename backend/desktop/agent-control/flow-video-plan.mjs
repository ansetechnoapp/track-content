import { FLOW_HOSTS } from './flow-page.mjs';

const ALLOWED_RATIOS = ['16:9', '9:16'];
const ALLOWED_MODES = ['first_frame_i2v', 'start_end_i2v', 'text_to_video'];

export function isFlowPeakPauseWat(now = new Date()) {
  const utcHour = now.getUTCHours();
  return utcHour >= 14 && utcHour < 17;
}

export function buildFlowVideoPlan(job, now = new Date()) {
  if (!job || job.schema_version !== 1 || !Array.isArray(job.clips) || job.clips.length < 1 || job.clips.length > 5) {
    throw new Error('Un lot vidéo Google Flow 0 € contient entre 1 et 5 clips explicites (plafond 50 cr/j Veo 3.1 Lite).');
  }
  const url = new URL(job.flow_project_url);
  if (
    url.protocol !== 'https:' ||
    !FLOW_HOSTS.includes(url.hostname) ||
    url.username ||
    url.password ||
    url.search ||
    url.hash ||
    !/\/(?:project|projects)\/[^/]+\/?$/u.test(url.pathname)
  ) {
    throw new Error('URL de projet Google Flow exacte requise.');
  }
  const aspectRatio = job.aspect_ratio || '16:9';
  if (!ALLOWED_RATIOS.includes(aspectRatio)) {
    throw new Error('Ratio vidéo Flow reconnu requis (16:9 ou 9:16).');
  }
  if (typeof job.job_id !== 'string' || !job.job_id.trim() || typeof job.desktop_project_id !== 'string' || !job.desktop_project_id.trim()) {
    throw new Error('job_id et desktop_project_id requis.');
  }
  const ids = new Set();
  const clips = job.clips.map((clip, index) => {
    if (!clip || typeof clip !== 'object' || Array.isArray(clip)) {
      throw new Error('Chaque clip doit être un objet structuré.');
    }
    const id = clip.id || `VID-${String(index + 1).padStart(2, '0')}`;
    if (!/^[A-Za-z0-9][A-Za-z0-9_-]{0,39}$/u.test(id) || ids.has(id)) {
      throw new Error('Identifiants de clips distincts requis.');
    }
    ids.add(id);
    const mode = clip.mode || 'first_frame_i2v';
    if (!ALLOWED_MODES.includes(mode)) {
      throw new Error(`Mode vidéo IA inconnu : ${mode}`);
    }
    const prompt = typeof clip.prompt === 'string' ? clip.prompt.trim() : '';
    if (!prompt || prompt.length > 1000) {
      throw new Error(`clips[${index}].prompt requis (1..1000 caractères, un seul mouvement caméra).`);
    }
    return {
      id,
      passage_id: clip.passage_id || null,
      role: clip.role === 'a_roll_hero' ? 'a_roll_hero' : 'b_roll_insert',
      mode,
      model: 'veo-3.1-lite',
      duration_sec: 8,
      resolution: '720p',
      number_of_outputs: 1,
      visible_watermark_off: true,
      mute_ai_audio_on_import: true,
      anchor_image_path: clip.anchor_image_path || null,
      prompt,
    };
  });

  const peakWarning = isFlowPeakPauseWat(now)
    ? 'Alerte pointe Google Flow (15h00-18h00 WAT / 14h-17h UTC) : basculer sur LoreMotion LTX-2.5 ou HF ZeroGPU si la file gratuite est en pause.'
    : null;

  return {
    schema_version: 1,
    format: 'track-content-flow-video-plan-v1',
    provider_id: 'google_flow',
    commercial_status: 'verified_commercial',
    job_id: job.job_id.trim(),
    desktop_project_id: job.desktop_project_id.trim(),
    flow_project_url: url.origin + url.pathname,
    aspect_ratio: aspectRatio,
    estimated_credits: clips.length * 10,
    peak_pause_wat_warning: peakWarning,
    count: clips.length,
    expected_ids: clips.map((c) => c.id),
    clips,
  };
}
