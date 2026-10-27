export const FLOW_HOSTS = Object.freeze(['flow.google.com', 'labs.google']);

const ACCOUNT_LABEL = /(?:\bgoogle\s+account\b|\baccount\b|\bprofile\b|\bcompte\b|\bprofil\b|[\w.+-]+@[\w.-]+\.[a-z]{2,})/iu;
const EMAIL = /[\w.+-]+@[\w.-]+\.[a-z]{2,}/giu;
const IMAGE_MODE = /(?:^|\b)(?:image(?:s)?|imagen|photo(?:s)?|text[ -]to[ -]image|generate image|image generation|image mode|mode image)(?:\b|$)/iu;
const VIDEO_MODE = /(?:^|\b)(?:video(?:s)?|text[ -]to[ -]video|video generation|video mode|mode video)(?:\b|$)/iu;
const PROMPT_EDITOR = /(?:\bprompt\b|what (?:do you want|would you like) to create|que voulez[- ]vous creer|que veux[- ]tu creer|describe (?:an? |your |the )?(?:image|scene|idea)|describe what you|type (?:your )?prompt|write (?:a |your )?prompt|start with (?:a )?prompt|decris? (?:votre )?(?:image|scene|idee)|decrivez? (?:votre )?(?:image|scene|idee))/iu;
const NON_PROMPT_EDITOR = /(?:\bsearch\b|recherch(?:er|e)|\bfilter\b|filtrer|\btitle\b|\btitre\b|\bname\b|\bnom\b|texte modifiable)/iu;

function normalizeText(value) {
  return String(value || '').normalize('NFD').replace(/[\u0300-\u036f]/gu, '').replace(/\s+/gu, ' ').trim().toLowerCase();
}

function isPromptEditor(editor) {
  if (!editor || editor.visible === false || editor.disabled === true) return false;
  const label = normalizeText(editor.label || editor.name || editor.placeholder || '');
  return !NON_PROMPT_EDITOR.test(label) && (editor.kind === 'prompt' || PROMPT_EDITOR.test(label) || /que voulez[- ]vous modifier|what .* (?:edit|change)/iu.test(label));
}

function readFlowContext(allowedHosts) {
  const MAX_TEXT = 220;
  const emailPattern = /[\w.+-]+@[\w.-]+\.[a-z]{2,}/giu;
  const accountPattern = /(?:\bgoogle\s+account\b|\baccount\b|\bprofile\b|\bcompte\b|\bprofil\b|[\w.+-]+@[\w.-]+\.[a-z]{2,})/iu;
  const iconPattern = /^(?:home|more_vert|search|filter_list|add|help|settings_2|article_spark|tune|arrow_forward)$/iu;
  const imageModePattern = /(?:^|\b)(?:image(?:s)?|imagen|photo(?:s)?|text[ -]to[ -]image|generate image|image generation|image mode|mode image)(?:\b|$)/iu;
  const videoModePattern = /(?:^|\b)(?:video(?:s)?|text[ -]to[ -]video|video generation|video mode|mode video)(?:\b|$)/iu;
  const ratioValue = value => {
    const normalized = String(value || '').normalize('NFD').replace(/[\u0300-\u036f]/gu, '').replace(/\s+/gu, ' ').trim();
    const withoutIcon = normalized.replace(/^(?:crop[_\s]*(?:\d{1,2}[_:]\d{1,2}|square|landscape|portrait))\s+/iu, '').trim();
    const match = withoutIcon.match(/^(\d{1,2}\s*:\s*\d{1,2})$/u);
    return match ? match[1].replace(/\s+/gu, '') : '';
  };
  const outputCountPattern = /^(?:x|×)\s*[1-4]$/iu;
  const modelPattern = /(?:\bmodel\b|modele|nano\s*banana|\bimagen\b|\bgemini\b|\bveo\b)/iu;
  const creditCostPattern = /^(?:generation (?:will use|uses)|la generation utilisera|la generation coutera)\s+\d+\s+credits?$/iu;
  const promptLabelPattern = /(?:\bprompt\b|what (?:do you want|would you like) to create|que voulez[- ]vous creer|que veux[- ]tu creer|describe (?:an? |your |the )?(?:image|scene|idea)|describe what you|type (?:your )?prompt|write (?:a |your )?prompt|start with (?:a )?prompt|decris? (?:votre )?(?:image|scene|idee)|decrivez? (?:votre )?(?:image|scene|idee))/iu;
  const nonPromptFieldPattern = /(?:\bsearch\b|recherch(?:er|e)|\bfilter\b|filtrer|\btitle\b|\btitre\b|\bname\b|\bnom\b|texte modifiable)/iu;
  const clean = (value, limit = MAX_TEXT) => String(value || '')
    .replace(emailPattern, '[email masqué]')
    .replace(/\s+/gu, ' ')
    .trim()
    .slice(0, limit);
  const attribute = (element, name) => {
    try { return element?.getAttribute?.(name) || ''; } catch { return ''; }
  };
  const accountLabel = value => accountPattern.test(String(value || ''));
  const visible = element => {
    if (!element || element.hidden || attribute(element, 'aria-hidden') === 'true') return false;
    try {
      const style = getComputedStyle(element);
      return element.getClientRects().length > 0 && style.visibility !== 'hidden' && style.display !== 'none';
    } catch { return false; }
  };
  const nodes = selector => {
    try { return Array.from(document.querySelectorAll(selector) || []); } catch { return []; }
  };
  const rawLabelOf = element => attribute(element, 'aria-label') || attribute(element, 'title')
    || attribute(element, 'placeholder') || element?.innerText || '';
  const editorLabelOf = element => attribute(element, 'aria-label') || attribute(element, 'title')
    || attribute(element, 'placeholder') || attribute(element, 'name') || attribute(element, 'data-testid') || '';
  const labelOf = element => {
    const raw = rawLabelOf(element);
    if (!raw || accountLabel(raw) || iconPattern.test(String(raw).trim())) return null;
    return clean(raw);
  };
  const selected = element => {
    const state = [attribute(element, 'aria-pressed'), attribute(element, 'aria-selected'),
      attribute(element, 'aria-checked'), attribute(element, 'data-state')]
      .map(value => value.toLowerCase());
    if (element.checked === true || element.selected === true) return true;
    if (state.some(value => ['true', 'checked', 'selected', 'active', 'on'].includes(value))) return true;
    const className = typeof element.className === 'string' ? element.className.toLowerCase() : '';
    return /(?:^|\s)(?:selected|active|current|checked)(?:\s|$)/u.test(className);
  };
  const selectionStateExposed = element => ['aria-pressed', 'aria-selected', 'aria-checked', 'data-state']
    .some(name => attribute(element, name) !== '')
    || (/^(?:radio|checkbox)$/iu.test(String(element.type || '')) && typeof element.checked === 'boolean')
    || /(?:^|\s)(?:selected|active|current|checked)(?:\s|$)/iu.test(typeof element.className === 'string' ? element.className : '');
  const groupLabels = scope => {
    try {
      return Array.from(scope?.querySelectorAll?.('[role="radio"],button,[role="button"]') || [])
        .filter(visible).map(labelOf).filter(Boolean).slice(0, 12);
    } catch { return []; }
  };
  const settingSignals = [];
  const visibleModelName = element => {
    const raw = String(element?.innerText || '');
    const match = raw.match(/\bnano\s*banana\s*(?:pro|2(?:\.\d+)?(?:\s+lite)?)/iu);
    return match ? clean(match[0], 80) : '';
  };
  const safePage = (() => {
    try {
      const protocol = String(location.protocol || '');
      const origin = String(location.origin || '');
      const pathname = String(location.pathname || '');
      const parsed = new URL(`${origin}${pathname}`);
      if (!['http:', 'https:'].includes(protocol) || parsed.protocol !== protocol || parsed.username || parsed.password) return null;
      return { host: parsed.hostname.toLowerCase(), url: `${parsed.origin}${parsed.pathname}` };
    } catch { return null; }
  })();
  const page = safePage || { host: '', url: '' };
  const flowHost = allowedHosts.some(host => page.host === host || page.host.endsWith(`.${host}`));
  const loginHost = page.host === 'accounts.google.com';
  const result = {
    schema_version: 1,
    host: page.host,
    url: flowHost ? clean(page.url, 400) : (loginHost ? 'https://accounts.google.com/' : ''),
    title: flowHost && !accountLabel(document.title) ? clean(document.title, 180) : '',
    ready_state: flowHost ? String(document.readyState || '') : '',
    headings: [],
    alerts: [],
    dialogs: [],
    buttons: [],
    editors: [],
    cards: [],
    card_count_visible: 0,
    media_previews: [],
    settings: { panel_visible: false, trigger_visible: false, controls: [] },
    login_form_visible: false,
    challenge_gate: false,
    loading: false,
  };

  // Unknown pages reveal no page text; Google sign-in pages expose only a challenge flag.
  if (!flowHost && !loginHost) return result;
  if (loginHost) {
    result.challenge_gate = nodes('#challenge-form,#cf-challenge-running,.cf-browser-verification,[data-sitekey],[class*="captcha" i],[id*="captcha" i]').some(visible);
    return result;
  }

  const addText = (target, selector, limit, maxText = 220) => {
    for (const element of nodes(selector)) {
      if (!visible(element)) continue;
      const raw = element?.innerText || element?.textContent || '';
      if (!raw || accountLabel(raw)) continue;
      const text = clean(raw, maxText);
      if (text && !target.includes(text)) target.push(text);
      if (target.length >= limit) break;
    }
  };
  addText(result.headings, 'h1,h2,[role="heading"]', 6, 180);
  addText(result.alerts, '[role="alert"],[role="status"],[aria-live="polite"],[aria-live="assertive"]', 6);
  for (const dialog of nodes('[role="dialog"],dialog[open]').filter(visible).slice(0, 4)) {
    let staticText = [];
    try {
      staticText = Array.from(dialog.querySelectorAll('h1,h2,h3,p,[role="alert"],[role="status"]') || [])
        .filter(node => visible(node) && !node.closest?.('textarea,input,[contenteditable="true"],[role="textbox"]'))
        .map(node => node.innerText || node.textContent || '')
        .filter(text => text && !accountLabel(text))
        .slice(0, 10);
    } catch { /* A dialog with limited DOM support contributes no text. */ }
    const text = clean(staticText.join(' '), 420);
    const controls = nodes('button,[role="button"]')
      .filter(button => visible(button) && dialog.contains?.(button))
      .map(labelOf).filter(Boolean).slice(0, 8);
    if (text || controls.length) result.dialogs.push({ text, controls });
  }

  const buttonNodes = nodes('button,[role="button"],[role="tab"],[role="radio"],[role="option"],[role="combobox"],select,input[type="radio"]')
    .filter(visible).slice(0, 80);
  for (const element of buttonNodes) {
    const rawLabel = rawLabelOf(element);
    const dataId = attribute(element, 'data-testid');
    if (/settings|tune|param[eè]tres|r[eé]glages/iu.test(`${rawLabel} ${dataId}`)) result.settings.trigger_visible = true;
    const label = labelOf(element);
    if (!label) continue;
    const role = attribute(element, 'role') || element.tagName?.toLowerCase() || 'control';
    const isSelected = selected(element);
    const disabled = !!element.disabled || attribute(element, 'aria-disabled') === 'true';
    const control = { label, role, disabled };
    if (selectionStateExposed(element)) control.selected = isSelected;
    if (result.buttons.length < 48 && /^(?:button|tab|radio|option)$/iu.test(role)) result.buttons.push(control);

    const scope = (() => {
      try { return element.closest?.('[role="dialog"],[role="menu"],[role="tablist"],[role="radiogroup"],[role="group"],[data-testid*="mode" i],[data-testid*="settings" i],[aria-label*="mode" i],[aria-label*="generation" i],[aria-label*="settings" i],[aria-label*="paramètre" i]') || null; }
      catch { return null; }
    })();
    const scopeLabel = scope && !accountLabel(attribute(scope, 'aria-label') || attribute(scope, 'title'))
      ? clean(attribute(scope, 'aria-label') || attribute(scope, 'title'), 100) : '';
    const scopeRole = attribute(scope, 'role');
    const peers = scopeRole === 'radiogroup' ? groupLabels(scope) : [];
    const explicitMode = /(?:image|video)\s+(?:generation\s+)?mode|mode\s+(?:image|video)|(?:image|video)\s+generation|type\s+of\s+(?:media|content)|mode\s+de\s+g[eé]n[eé]ration|type\s+de\s+m[eé]dia/iu.test(`${label} ${scopeLabel} ${dataId}`);
    const normalizedLabel = label.normalize('NFD').replace(/[\u0300-\u036f]/gu, '');
    const modeWord = imageModePattern.test(normalizedLabel) || videoModePattern.test(normalizedLabel);
    const modePair = scopeRole === 'radiogroup'
      && peers.some(value => imageModePattern.test(value.normalize('NFD').replace(/[\u0300-\u036f]/gu, '')))
      && peers.some(value => videoModePattern.test(value.normalize('NFD').replace(/[\u0300-\u036f]/gu, '')));
    if ((explicitMode || modePair) && modeWord && result.settings.controls.length < 24) {
      result.settings.controls.push({ label, selected: isSelected, disabled, kind: 'generation_mode' });
      result.settings.panel_visible = true;
    } else if (scopeRole === 'radiogroup' && peers.filter(value => ratioValue(value)).length >= 2
        && ratioValue(normalizedLabel) && result.settings.controls.length < 24) {
      const value = ratioValue(normalizedLabel);
      result.settings.controls.push({ label: value, value, selected: isSelected, disabled, kind: 'ratio' });
      settingSignals.push({ element, kind: 'ratio' });
      result.settings.panel_visible = true;
    } else if (scopeRole === 'radiogroup' && peers.filter(value => outputCountPattern.test(value)).length >= 2
        && outputCountPattern.test(normalizedLabel) && result.settings.controls.length < 24) {
      result.settings.controls.push({ label, selected: isSelected, disabled, kind: 'output_count' });
      settingSignals.push({ element, kind: 'output_count' });
      result.settings.panel_visible = true;
    } else if (modelPattern.test(normalizedLabel) && result.settings.controls.length < 24) {
      const model = { label, kind: 'model', selection_state_exposed: selectionStateExposed(element) };
      const modelName = visibleModelName(element);
      if (modelName) model.model_name = modelName;
      if (model.selection_state_exposed) model.selected = isSelected;
      result.settings.controls.push(model);
      settingSignals.push({ element, kind: 'model' });
      result.settings.panel_visible = true;
    }
    if ((explicitMode || modePair) && modeWord) settingSignals.push({ element, kind: 'generation_mode' });
    if (scope && /settings|mode|generation|param[eè]tres|g[eé]n[eé]ration/iu.test(`${scopeLabel} ${attribute(scope, 'data-testid')}`)) {
      result.settings.panel_visible = true;
    }
  }

  result.settings.panel_visible = result.settings.controls.some(control => ['generation_mode','ratio','output_count'].includes(control.kind));

  // Treat a cost label as settings metadata only when several distinct setting
  // controls share a nearby non-page ancestor. Never search document/body text.
  const ancestorDistances = new Map();
  for (const signal of settingSignals) {
    let ancestor = signal.element;
    for (let distance = 0; ancestor && distance <= 6; distance++, ancestor = ancestor.parentElement) {
      const tag = String(ancestor.tagName || '').toUpperCase();
      if (tag === 'BODY' || tag === 'HTML') continue;
      let entry = ancestorDistances.get(ancestor);
      if (!entry) { entry = { kinds: new Set(), distance: 0 }; ancestorDistances.set(ancestor, entry); }
      entry.kinds.add(signal.kind);
      entry.distance += distance;
    }
  }
  const settingsRoot = [...ancestorDistances.entries()]
    .filter(([, entry]) => entry.kinds.size >= 2)
    .sort((a, b) => a[1].distance - b[1].distance)[0]?.[0] || null;
  if (settingsRoot && result.settings.controls.length < 24) {
    let costCandidates = [];
    try { costCandidates = Array.from(settingsRoot.querySelectorAll?.('div,span,p') || []).slice(0, 100); } catch { /* Incomplete popup DOM contributes no cost text. */ }
    for (const node of costCandidates) {
      if (!visible(node) || node.closest?.('textarea,input,[contenteditable="true"],[role="textbox"]')) continue;
      try { if ((node.querySelectorAll?.('div,span,p') || []).length) continue; } catch { continue; }
      const raw = String(node.innerText || node.textContent || '').normalize('NFD')
        .replace(/[\u0300-\u036f]/gu, '').replace(/\s+/gu, ' ').trim();
      if (!creditCostPattern.test(raw) || accountLabel(raw)) continue;
      result.settings.controls.push({ label: clean(node.innerText || node.textContent || ''), kind: 'cost' });
      break;
    }
  }

  for (const editor of nodes('textarea,input:not([type]),input[type="text"],input[type="search"],[role="textbox"],[contenteditable="true"]')
    .filter(visible).slice(0, 24)) {
    const type = String(editor.type || '').toLowerCase();
    if (['password', 'email', 'hidden'].includes(type)) continue;
    const raw = editorLabelOf(editor);
    if (!raw || accountLabel(raw)) continue;
    const label = clean(raw);
    const normalizedLabel = label.normalize('NFD').replace(/[\u0300-\u036f]/gu, '');
    if (label && !nonPromptFieldPattern.test(normalizedLabel)
        && (promptLabelPattern.test(normalizedLabel) || /que voulez[- ]vous modifier|what .* (?:edit|change)/iu.test(normalizedLabel) || attribute(editor, 'data-testid').toLowerCase().includes('prompt'))
        && result.editors.length < 10) {
      result.editors.push({ label, role: attribute(editor, 'role') || editor.tagName?.toLowerCase() || 'textbox', disabled: !!editor.disabled || attribute(editor, 'aria-disabled') === 'true', kind: 'prompt' });
    }
  }

  const flowTiles = nodes('flow-image-tile,flow-video-tile').filter(visible);
  const cardNodes = (flowTiles.length ? flowTiles : nodes('article,[role="article"],[role="gridcell"],[role="listitem"],[data-testid*="asset" i],[data-testid*="media" i],[data-testid*="generation" i],[data-testid*="thumbnail" i]').filter(visible)).slice(0, 200);
  result.card_count_visible = cardNodes.length;
  for (const card of cardNodes) {
    if (result.cards.length >= 32) break;
    const tag = card.tagName?.toLowerCase() || 'card';
    const role = attribute(card, 'role') || tag;
    let images = 0, videos = 0;
    try {
      images = card.querySelectorAll('img').length;
      videos = card.querySelectorAll('video').length;
    } catch { /* A card with incomplete DOM support remains countable. */ }
    result.cards.push({ role, images, videos });
  }
  result.media_previews = nodes('img').filter(element => visible(element) && element.naturalWidth > 128 && element.naturalHeight > 128).slice(0,32)
    .map(element => ({width:Number(element.naturalWidth),height:Number(element.naturalHeight)}));

  result.login_form_visible = nodes('input[type="password"]').some(visible);
  result.challenge_gate = nodes('#challenge-form,#cf-challenge-running,.cf-browser-verification,[data-sitekey],[class*="captcha" i],[id*="captcha" i]')
    .some(visible);
  result.loading = document.readyState !== 'complete'
    || nodes('[aria-busy="true"],[role="progressbar"],[data-testid*="loading" i],[class*="skeleton" i]').some(visible);
  return result;
}

export function flowContextExpression() {
  return `(${readFlowContext.toString()})(${JSON.stringify(FLOW_HOSTS)})`;
}

function textOf(values) {
  if (!Array.isArray(values)) return [];
  return values.slice(0, 24).map(value => {
    if (typeof value === 'string') return value.slice(0, 500);
    if (value && typeof value.text === 'string') return value.text.slice(0, 500);
    if (value && typeof value.label === 'string') return value.label.slice(0, 500);
    if (value && typeof value.name === 'string') return value.name.slice(0, 500);
    return '';
  }).filter(Boolean);
}

function withoutAccountMessages(values) {
  return textOf(values).filter(value => !ACCOUNT_LABEL.test(value));
}

function explicitImageMode(settings) {
  const controls = (Array.isArray(settings) ? settings : settings?.controls)?.slice(0, 24);
  if (!Array.isArray(controls)) return false;
  const selected = controls.filter(control => control && control.selected === true && control.disabled !== true
    && (control.kind === 'generation_mode' || control.context === 'generation_mode'));
  return selected.some(control => IMAGE_MODE.test(normalizeText(control.label || control.name || '')))
    && !selected.some(control => VIDEO_MODE.test(normalizeText(control.label || control.name || '')));
}

export function classifyFlowPage(data = {}) {
  const context = data && typeof data === 'object' ? data : {};
  let parsed;
  try { parsed = new URL(String(context.url || '')); } catch { parsed = null; }
  const host = String(context.host || parsed?.hostname || '').toLowerCase().slice(0, 253);
  const isFlowHost = FLOW_HOSTS.some(allowed => host === allowed || host.endsWith(`.${allowed}`));
  const isGoogleLogin = host === 'accounts.google.com';
  const rawTitle = String(context.title || '').slice(0, 300);
  const title = ACCOUNT_LABEL.test(rawTitle) ? '' : rawTitle.replace(EMAIL, '[email masqué]');
  const headings = withoutAccountMessages(context.headings);
  const alerts = withoutAccountMessages(context.alerts);
  const dialogs = withoutAccountMessages(context.dialogs);
  const visibleText = normalizeText([title, ...headings, ...alerts, ...dialogs].join(' '));
  const urlPath = parsed?.pathname || '';
  const loginFormVisible = context.login_form_visible === true;
  const challengePattern = /(?:captcha|verify (?:that )?you(?:'|’)re human|verify (?:that )?you are human|prove you(?:'|’)re not a robot|prove you are not a robot|unusual traffic|security check|required verification|verification de securite|verifiez que vous etes humain|activite inhabituelle|confirmez que c'est vous)/iu;
  const browserErrorPattern = /(?:this site can(?:not|’t|'t) be reached|privacy error|aw snap|page unavailable|something went wrong|err_(?:connection|name|cert|timed|internet))/iu;
  const quotaPattern = /(?:quota (?:is )?exceeded|limit (?:has been )?reached|you(?:'|’)ve (?:reached|hit|run out of) (?:your )?(?:daily )?(?:limit|credits)|out of credits|no credits remaining|daily generation limit|credit limit|quota depasse|limite (?:quotidienne )?atteinte|plus de credits|credits epuises)/iu;
  const paymentPattern = /(?:payment required|billing|subscribe|subscription|buy credits|purchase credits|upgrade to continue|paid plan|paiement requis|facturation|abonnement|acheter des credits|passer a une offre payante)/iu;
  const authText = `${title} ${headings.join(' ')}`.normalize('NFD').replace(/[\u0300-\u036f]/gu, '').toLowerCase();
  const passwordLogin = loginFormVisible && /(?:sign in|log in|login|connexion|create account|accounts\.google)/iu.test(`${authText} ${urlPath}`);
  const modeVerified = explicitImageMode(context.settings);
  const editors = Array.isArray(context.editors) ? context.editors.slice(0, 20) : [];
  const editorVisible = editors.some(isPromptEditor);
  const legacyFlowRoot = host === 'labs.google' && /^\/fx\/tools\/flow\/?$/iu.test(urlPath);
  const legacyFlowProject = host === 'labs.google' && /^\/fx\/tools\/flow\/project\/[^/]+(?:\/|$)/iu.test(urlPath);
  const routeProject = /^\/(?:project|projects)\/[^/]+(?:\/|$)/iu.test(urlPath) || legacyFlowProject;
  const projectPage = context.project_open === true || context.page_kind === 'project' || routeProject;
  const homeText = [...headings, ...textOf(context.buttons).map(value => value.normalize('NFD').replace(/[\u0300-\u036f]/gu, ''))].join(' ').toLowerCase();
  const flowNavLabels = textOf(context.buttons).map(value => value.normalize('NFD').replace(/[\u0300-\u036f]/gu, '').toLowerCase());
  const legacyFlowHomeUi = context.page_kind === 'home' || context.flow_home_ui === true || (Array.isArray(context.cards) && context.cards.length > 0)
    || /(?:my projects|your projects|new project|create project|mes projets|vos projets|nouveau projet|creer un projet)/iu.test(homeText)
    || ['images', 'personnages', 'scenes', 'bibliotheque', 'library', 'outils', 'tools'].filter(label => flowNavLabels.includes(label)).length >= 3;
  const homePage = context.page_kind === 'home' || /^\/(?:home|projects)?\/?$/iu.test(urlPath)
    || (legacyFlowRoot && legacyFlowHomeUi);
  const result = {
    schema_version: 1,
    status: 'unsupported_page',
    host: host || null,
    url: parsed && ['http:', 'https:'].includes(parsed.protocol) && !parsed.username && !parsed.password
      ? `${parsed.origin}${parsed.pathname}`.replace(/[\w.+-]+@[\w.-]+\.[a-z]{2,}/giu, '[email masqué]').slice(0, 600) : null,
    title: title || null,
    editor_visible: editorVisible,
    image_mode_verified: modeVerified,
    readiness: 'unqualified',
    ready_for_image_generation: false,
    ok: false,
    message: null,
    human_action: null,
    reasons: [],
  };

  if (context.challenge_gate === true || challengePattern.test(visibleText)) {
    result.status = 'human_verification_required';
    result.message = 'Une vérification humaine est requise dans Flow.';
    result.human_action = { kind: 'human_verification', instruction: 'Résoudre la vérification dans la page Flow, puis reprendre explicitement.' };
    result.reasons.push('human_verification');
    return result;
  }
  if (isGoogleLogin || /\/(?:login|signin|sign-in|auth)(?:\/|$)/iu.test(urlPath) || passwordLogin) {
    result.status = 'login_required';
    result.message = 'Une connexion Google est requise dans le navigateur CEF.';
    result.human_action = { kind: 'login', instruction: 'Terminer la connexion Google dans le navigateur CEF, puis reprendre explicitement.' };
    result.reasons.push('google_sign_in_required');
    return result;
  }
  if (quotaPattern.test(visibleText)) {
    result.status = 'quota_exhausted';
    result.message = 'Flow signale une limite de quota ou de crédits.';
    result.reasons.push('quota_or_credit_limit');
    return result;
  }
  if (paymentPattern.test(visibleText)) {
    result.status = 'payment_required';
    result.message = 'Flow demande un paiement ou une offre payante.';
    result.reasons.push('payment_or_paid_plan_required');
    return result;
  }
  if (browserErrorPattern.test(title) || browserErrorPattern.test(visibleText)) {
    result.status = 'unsupported_page';
    result.message = 'La page affiche une erreur de navigateur ou une erreur Flow.';
    result.reasons.push('browser_or_flow_error');
    return result;
  }
  if (!isFlowHost) return result;
  const hasVisibleContent = !!title || headings.length > 0 || alerts.length > 0 || dialogs.length > 0
    || editorVisible || (Array.isArray(context.buttons) && context.buttons.length > 0);
  if (context.loading === true || context.ready_state === 'loading' || !hasVisibleContent) {
    result.status = 'loading';
    result.message = 'La page Flow charge ou ne présente pas encore de contenu lisible.';
    result.reasons.push('page_loading_or_uninitialized');
    return result;
  }
  if (legacyFlowRoot && !legacyFlowHomeUi) {
    result.status = 'unsupported_page';
    result.message = 'La route Flow historique affiche une page d’accueil simple, sans interface Flow reconnue.';
    result.reasons.push('legacy_landing_without_flow_ui');
    return result;
  }
  if (projectPage || (editorVisible && !homePage)) {
    result.status = 'project';
    if (!editorVisible) result.reasons.push('editor_not_visible');
    if (!modeVerified) result.reasons.push('image_mode_not_verified');
    result.message = editorVisible && modeVerified
      ? 'Éditeur Flow visible et mode image explicitement sélectionné.'
      : !editorVisible && !modeVerified
        ? 'Projet Flow ouvert, mais éditeur et mode image non vérifiés.'
        : !editorVisible
          ? 'Projet Flow ouvert, mais aucun éditeur visible n’est vérifié.'
          : 'Projet Flow ouvert, mais le mode image n’est pas vérifié.';
    if (editorVisible && modeVerified) {
      result.readiness = 'qualified';
      result.ready_for_image_generation = true;
      result.ok = true;
      result.reasons = [];
    }
    return result;
  }
  if (homePage) {
    result.status = 'home';
    result.message = 'Flow est ouvert à l’accueil; aucun projet actif n’est vérifié.';
    result.reasons.push('project_not_open');
    return result;
  }
  result.message = 'Page ou route Flow non prise en charge par ce diagnostic.';
  result.reasons.push('unsupported_flow_route');
  return result;
}
