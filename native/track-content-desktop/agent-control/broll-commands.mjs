import { lstat, mkdir, realpath, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { readJson, selectSession, submit } from './core.mjs';
import { connectPage, targets } from './cdp.mjs';
import { BROLL_SEARCH_SITES, buildBrollSearchUrl } from './broll-search.mjs';
import { BROLL_HOSTS, brollContextExpression, brollPageKind, classifyBrollPage, requireBrollSite } from './broll-page.mjs';
import { brollResultsExpression } from './broll-results.mjs';
import { brollInspectExpression } from './broll-inspect.mjs';

const repo = fileURLToPath(new URL('../../../', import.meta.url));
const delay = ms => new Promise(resolve => setTimeout(resolve, ms));
const evaluate = async (page, expression) => {
  const response = await page.send('Runtime.evaluate', { expression, returnByValue: true });
  const value = response.result?.value;
  if (!value || typeof value !== 'object') throw new Error('La page n’a pas retourné de données structurées.');
  return value;
};
const briefTarget = ({ id, title, url }) => ({ target_id: id, title, url });

async function prepareOutput(output) {
  if (!output) return null;
  const destination = path.resolve(repo, output), relative = path.relative(repo, destination);
  if (!relative || relative === '..' || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative) || path.extname(destination).toLowerCase() !== '.json') throw new Error('--output exige un nouveau fichier JSON dans le dépôt.');
  try { await lstat(destination); throw new Error('Le fichier de sortie existe déjà; choisir un nouveau nom avant de piloter le navigateur.'); }
  catch (error) { if (error.code !== 'ENOENT') throw error; }
  let ancestor = path.dirname(destination);
  while (true) {
    try { ancestor = await realpath(ancestor); break; }
    catch(error) { if (error.code !== 'ENOENT') throw error; ancestor = path.dirname(ancestor); }
  }
  const realRoot = await realpath(repo), realRelative = path.relative(realRoot, ancestor);
  if (realRelative === '..' || realRelative.startsWith(`..${path.sep}`) || path.isAbsolute(realRelative)) throw new Error('Le dossier de sortie redirige hors du dépôt.');
  return destination;
}

async function resumeObservation(executable, source, options) {
  const previous = await readJson(source);
  if (previous.format !== 'track-content-broll-observation-v1' || previous.schema_version !== 1) throw new Error('Une observation B-roll enregistrée par --output est requise.');
  const site = requireBrollSite(previous.site || previous.broll_search?.site);
  const address = previous.url || previous.broll_search?.page?.url || previous.broll_search?.url || previous.page?.url || previous.requested_url;
  if (!address || new URL(address).hostname !== BROLL_HOSTS[site]) throw new Error('L’observation ne contient pas de page de ce fournisseur.');
  const inventory = await targets(executable, 'chrome_sites');
  const matches = inventory.targets.filter(target => matchesBrollUrl(target.url, address, site));
  const original = matches.find(target=>target.id===previous.target_id);
  const target = original || (matches.length === 1 ? matches[0] : null);
  if (!target) return { schema_version: 1, ok: false, status: matches.length ? 'target_required' : 'page_missing', site, url: address, message: matches.length ? 'Plusieurs onglets ont cette URL. Choisir le target_id exact avec broll-resume <site> <target_id>.' : 'L’onglet a été fermé. Rouvrir explicitement la recherche ou la fiche enregistrée avant de reprendre.', candidates: matches.map(briefTarget) };
  const result = await readBrollPage(executable, 'broll-resume', site, target.id, options);
  return { ...result, resumed_from: path.resolve(source), target_rebound: target.id !== previous.target_id };
}

export async function chooseBrollPage(executable, site, targetId) {
  const inventory = await targets(executable, 'chrome_sites');
  const candidates = inventory.targets.filter(target => { try { return new URL(target.url).hostname === BROLL_HOSTS[site]; } catch { return false; } });
  const target = targetId ? candidates.find(t => t.id === targetId) : candidates.length === 1 ? candidates[0] : null;
  if (!target) {
    const error = new Error(targetId ? 'Onglet absent ou déplacé; redécouvrir les target_id après une relance du navigateur.' : 'Choisir le target_id exact parmi les onglets de ce site.');
    error.code = targetId ? 'stale_target' : 'target_required';
    error.candidates = candidates.map(briefTarget);
    throw error;
  }
  return connectPage(executable, 'chrome_sites', target.id, inventory);
}

function publicResult(data, targetId, action) {
  const { body_text: _body, challenge_gate: _challenge, login_gate: _login, ...page } = data;
  const state = classifyBrollPage(data);
  const hostMatches = data.url && new URL(data.url).hostname === BROLL_HOSTS[data.site];
  if (!hostMatches) return { schema_version: 1, ok: false, status: 'navigation_changed', target_id: targetId, page: { url: data.url, title: data.title }, message: 'La page a changé de site pendant la lecture.' };
  const output = { schema_version: 1, ok: state.status === 'loaded', status: state.status, target_id: targetId, ...page };
  if (state.message) output.message = state.message;
  if (state.human_action) output.human_action = {
    kind: state.human_action, target_id: targetId, url: data.url,
    instruction: state.message,
    resume: ['node', 'native/track-content-desktop/agent-control.mjs', action, data.site, targetId],
    target_ids_may_change: true,
  };
  return output;
}

export async function readBrollPage(executable, action, site, targetId, options = {}) {
  const limit = Number(options.limit || 20), scrolls = Number(options.scrolls ?? 3);
  if (!Number.isInteger(limit) || limit < 1 || limit > 50) throw new Error('--limit doit être compris entre 1 et 50.');
  if (!Number.isInteger(scrolls) || scrolls < 0 || scrolls > 5) throw new Error('--scrolls doit être compris entre 0 et 5.');
  const page = await chooseBrollPage(executable, site, targetId);
  try {
    const context = await evaluate(page, brollContextExpression(site));
    const state = publicResult(context, page.target.id, action);
    if (!state.ok) return state;
    const kind = brollPageKind(site, context.url);
    const inspecting = action === 'broll-inspect' || action === 'broll-resume' && kind === 'asset';
    if (inspecting) {
      if (kind !== 'asset') return { ...state, ok: false, status: 'not_asset_page', message: 'Cette page ne correspond pas à une fiche média. Lire ses résultats avec broll-results.' };
      return publicResult(await evaluate(page, brollInspectExpression(site)), page.target.id, action);
    }
    if (kind !== 'search') return { ...state, ok: false, status: 'not_search_page', message: 'Cette page ne correspond pas aux résultats. Lire la fiche avec broll-inspect.' };
    const collected = new Map(), steps = [];
    let latest, stop = 'loaded_cards', unchanged = 0;
    for (let step = 0; step <= (action === 'broll-collect' ? scrolls : 0); step++) {
      latest = publicResult(await evaluate(page, brollResultsExpression(site, 50, { freeOnly: action === 'broll-collect' })), page.target.id, action);
      if (!latest.ok) return { ...latest, collected_before_gate: collected.size, collection: steps };
      for (const item of latest.items) {
        const previous = collected.get(item.url);
        collected.set(item.url, previous ? { ...previous, ...item, thumbnail: item.thumbnail || previous.thumbnail, preview: item.preview || previous.preview } : item);
      }
      const count = collected.size;
      steps.push({ step, count, scroll_y: latest.scroll.y, document_height: latest.scroll.document_height });
      if (count >= limit) { stop = 'limit_reached'; break; }
      if (step >= scrolls || action !== 'broll-collect') { stop = action === 'broll-collect' ? 'scroll_budget' : 'loaded_cards'; break; }
      const scroll = latest.scroll;
      if (scroll.y + scroll.viewport_height >= scroll.document_height - 3) {
        if (++unchanged >= 2) { stop = latest.next_page ? 'next_page_available' : 'end_of_loaded_page'; break; }
      }
      await page.send('Runtime.evaluate', { expression: 'window.scrollBy({top:Math.max(500,innerHeight*0.85),behavior:"instant"});', returnByValue: true });
      await delay(400);
    }
    const items = [...collected.values()].slice(0, limit);
    return {
      ...latest, items, visible_items: items.length, loaded_items: collected.size,
      status: items.length ? 'loaded' : 'no_cards', ok: true,
      ...(items.length ? {} : { message: 'Aucune carte reconnue dans le DOM chargé. Examiner la page et ses filtres avant de conclure à une absence de résultats.' }),
      ...(action === 'broll-collect' ? { collection: { stop_reason: stop, steps, limit, scroll_budget: scrolls } } : {}),
    };
  } finally { page.close(); }
}

export function matchesBrollUrl(actualAddress, requestedAddress, site) {
  let actual, requested;
  try { actual = new URL(actualAddress); requested = new URL(requestedAddress); } catch { return false; }
  if (actual.hostname !== requested.hostname) return false;
  for (const [key, value] of requested.searchParams) if (actual.searchParams.get(key) !== value) return false;
  if (actual.pathname === requested.pathname) return true;
  if (site === 'mixkit') return actual.pathname === requested.pathname.replace('/discover/', '/');
  if (site === 'openverse') return actual.pathname.replace(/^\/[a-z]{2}(?:-[a-z]{2})?(?=\/)/iu, '') === requested.pathname;
  return false;
}

async function navigate(executable, site, address, options) {
  const session = await selectSession(executable, options.sessionId);
  const name = options.browserProfile || 'Recherche B-roll';
  const profiles = session.state?.browser_profiles?.sessions;
  if (!Array.isArray(profiles)) throw new Error('Catalogue des profils CEF indisponible. Ouvrir le navigateur intégré et attendre son initialisation.');
  const profile = profiles.find(p => p.name === name);
  if (!profile) throw new Error(`Profil CEF « ${name} » absent. Le créer dans le navigateur intégré avant de lancer la recherche.`);
  let before = [];
  try { before = (await targets(executable, 'chrome_sites')).targets.map(t=>t.id); } catch { /* Navigation also initializes CEF. */ }
  let receipt;
  try { receipt = await submit(executable, { session_id: session.session_id, command: { action: 'browser_navigate_in_session', url: address, browser_session_id: profile.id } }, options); }
  catch (error) { return { schema_version: 1, ok: false, status: 'navigation_rejected', request_id: error.receipt?.request_id, page: null, message: error.message, browser_profile: profile }; }
  const deadline = Date.now() + 20_000;
  let lastError;
  while (Date.now() < deadline) {
    try {
      const inventory = await targets(executable, 'chrome_sites');
      const candidates = inventory.targets.filter(t=>matchesBrollUrl(t.url, address, site));
      const fresh = candidates.filter(t=>!before.includes(t.id));
      const target = fresh.length === 1 ? fresh[0] : !fresh.length && candidates.length === 1 ? candidates[0] : null;
      if (target) {
        const page = await connectPage(executable, 'chrome_sites', target.id, inventory);
        try {
          const data = await evaluate(page, brollContextExpression(site));
          const result = publicResult(data, target.id, brollPageKind(site, address) === 'asset' ? 'broll-inspect' : 'broll-results');
          if (result.status !== 'loading') return { ...result, request_id: receipt.request_id, session_id: session.session_id, browser_profile: profile, page: briefTarget(target) };
        } finally { page.close(); }
      }
    } catch(error) {
      if (error.code === 'BROWSER_MANUAL_HANDOFF') {
        return { schema_version: 1, ok: false, status: 'human_verification_required', site, requested_url: address, human_action: { kind: 'captcha_or_login', instruction: error.message, resume: ['node','native/track-content-desktop/agent-control.mjs','broll-resume',site], after_human_success: ['node','native/track-content-desktop/agent-control.mjs','browser-mode','controlled'], browser_restart_required: true, target_ids_preserved: false }, page: null, browser_profile: profile, request_id: receipt.request_id, message: error.message };
      }
      lastError = error.message;
    }
    await delay(500);
  }
  return { schema_version: 1, ok: false, status: 'not_confirmed', page: null, browser_profile: profile, request_id: receipt.request_id, message: `Ouverture demandée, page non confirmée après 20 s.${lastError ? ` ${lastError}` : ''}` };
}

export async function runBrollCommand(executable, action, values, options = {}) {
  if (!['broll-catalog','broll-search','broll-open','broll-results','broll-collect','broll-inspect','broll-resume'].includes(action)) throw new Error('Commande B-roll inconnue.');
  const started = new Date().toISOString();
  const destination = await prepareOutput(options.output);
  let result;
  if (action === 'broll-catalog') {
    if (values.length) throw new Error('broll-catalog ne prend pas d’argument.');
    result = {
      schema_version: 1, ok: true, browser: 'CEF intégré Track Content', default_profile: 'Recherche B-roll',
      sites: BROLL_SEARCH_SITES.map(site=>({ site, host: BROLL_HOSTS[site], kind: site === 'openverse' ? 'image' : 'video', commands: ['broll-search','broll-results','broll-collect','broll-open','broll-inspect','broll-resume'], automated_filters: site === 'pexels' ? ['orientation','resolution:4k'] : site === 'pixabay' ? ['resolution:4k'] : [], availability: 'verify_in_browser' })),
      method: 'native/track-content-desktop/docs/broll-browser-workflow.md',
    };
  } else if (action === 'broll-resume' && values.length === 1 && values[0].toLowerCase().endsWith('.json')) {
    result = await resumeObservation(executable, values[0], options);
  } else {
    const site = requireBrollSite(values[0]);
    if (action === 'broll-search') {
      if (values.length < 2) throw new Error('broll-search <site> <mots-clés>.');
      const query = values.slice(1).join(' ').trim(), search = buildBrollSearchUrl(site, query, options);
      const navigation = await navigate(executable, site, search.url, options);
      result = { ...navigation, broll_search: { site, query, url: search.url, filters: search.filters, browser_profile: navigation.browser_profile, surface: 'navigateur intégré CEF', page_load: navigation.status, page: navigation.page, ...(navigation.message ? { message: navigation.message } : {}) } };
    } else if (action === 'broll-open') {
      if (values.length !== 2) throw new Error('broll-open <site> <URL de fiche observée>.');
      const url = new URL(values[1]);
      if (url.protocol !== 'https:' || url.username || url.password || brollPageKind(site, url.href) !== 'asset') throw new Error('Indiquer l’URL HTTPS observée d’une fiche média de ce fournisseur.');
      result = await navigate(executable, site, url.href, options);
    } else {
      if (values.length < 1 || values.length > 2) throw new Error(`${action} <site> [target_id].`);
      result = await readBrollPage(executable, action, site, values[1], options);
    }
  }
  result.format = 'track-content-broll-observation-v1';
  result.operation = action;
  result.timing = { started_at: started, completed_at: new Date().toISOString(), basis: 'helper_wall_clock' };
  result.timing.elapsed_ms = Date.parse(result.timing.completed_at) - Date.parse(started);
  if (destination) {
    result.saved_to = destination;
    if (result.human_action) result.human_action.resume = ['node', 'native/track-content-desktop/agent-control.mjs', 'broll-resume', destination];
    await mkdir(path.dirname(destination), { recursive: true });
    await writeFile(destination, JSON.stringify(result, null, 2) + '\n', { flag: 'wx' });
  }
  return options.summary && action !== 'broll-catalog' ? {
    schema_version: 1, ok: result.ok, status: result.status, site: result.site || result.broll_search?.site,
    target_id: result.target_id, page: result.page || { url: result.url, title: result.title },
    items: result.items?.length, variants: result.variants?.length, asset: result.asset,
    human_action: result.human_action, broll_search: result.broll_search, message: result.message,
    collection: result.collection, timing: result.timing, saved_to: result.saved_to,
  } : result;
}
