import { lstat, mkdir, realpath, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { selectSession } from './core.mjs';
import { targets, connectPage } from './cdp.mjs';
import { FLOW_HOSTS, flowContextExpression, classifyFlowPage } from './flow-page.mjs';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const safeCandidate = page => {
  const url = new URL(page.url);
  const title = /account|compte|@/iu.test(page.title || '') ? '[titre masqué]' : String(page.title || '').slice(0,180);
  return {target_id:page.id,title,url:url.origin+url.pathname};
};

async function outputPath(value) {
  if (!value) return null;
  const destination = path.resolve(root, value);
  const relative = path.relative(root, destination);
  if (!relative || relative.startsWith('..' + path.sep) || relative === '..' || path.isAbsolute(relative) || path.extname(destination) !== '.json') throw new Error('--output exige un nouveau JSON dans le dépôt.');
  try { await lstat(destination); throw new Error('La sortie existe déjà; choisir un nouveau chemin.'); } catch (error) { if (error.code !== 'ENOENT') throw error; }
  let ancestor = path.dirname(destination);
  while (true) { try { ancestor = await realpath(ancestor); break; } catch (error) { if (error.code !== 'ENOENT') throw error; ancestor = path.dirname(ancestor); } }
  const actualRoot = await realpath(root), actualRelative = path.relative(actualRoot, ancestor);
  if (actualRelative === '..' || actualRelative.startsWith('..' + path.sep) || path.isAbsolute(actualRelative)) throw new Error('La sortie redirige hors du dépôt.');
  return destination;
}

export async function inspectFlow(executable, targetId, options = {}, dependencies = {}) {
  const control = {selectSession, targets, connectPage, ...dependencies};
  const started = new Date().toISOString();
  const destination = await outputPath(options.output);
  const session = await control.selectSession(executable, options.sessionId);
  const profiles = session.state.browser_profiles;
  const profileName = options.browserProfile || 'Personnel';
  const profile = profiles?.sessions?.find(item => item.id === profileName || item.name === profileName);
  let result;
  if (!profile) throw new Error('Profil navigateur demandé absent.');
  const runtime = profiles.runtime;
  if (!runtime?.process_alive || runtime.state !== 'running' || runtime.view_created === false || runtime.ipc_connected === false) {
    result = {ok:false,status:'browser_unavailable',message:'Le navigateur intégré doit avoir terminé son démarrage avant observation.'};
  } else {
    if (profiles.active_session_id !== profile.id) throw new Error('Activer explicitement le profil navigateur demandé avant inspection Flow.');
    if (!runtime.controlled) {
      result = {ok:false,status:'manual_handoff',human_action:{kind:'manual_browser',instruction:'Terminer la connexion/vérification dans Track Content, puis reprendre explicitement le mode piloté.'}};
    } else {
    try {
      const inventory = await control.targets(executable, 'chrome_sites');
      const ownedTargets = new Set((runtime.pages || []).filter(page => page.session_id === profile.id).map(page => page.target_id));
      const candidates = inventory.targets.filter(page => { try { const host = new URL(page.url).hostname; return ownedTargets.has(page.id) && (FLOW_HOSTS.includes(host) || host === 'accounts.google.com' && page.id === runtime.active_target_id); } catch { return false; } });
      const selected = targetId ? candidates.find(page => page.id === targetId) : candidates.length === 1 ? candidates[0] : null;
      if (!selected) {
        result = { ok: false, status: 'target_required', message: 'Choisir un target_id Flow du profil demandé; aucun onglet n’est créé automatiquement.', candidates: candidates.map(safeCandidate) };
      } else {
        const page = await control.connectPage(executable, 'chrome_sites', selected.id, inventory);
        try {
          const response = await page.send('Runtime.evaluate', {expression: flowContextExpression(), returnByValue: true});
          const data = response.result?.value;
          if (!data || typeof data !== 'object') throw new Error('Observation Flow structurée absente.');
          result = { ...data, ...classifyFlowPage(data), target_id: selected.id };
        } finally { page.close(); }
      }
    } catch (error) {
      if (error.code !== 'BROWSER_MANUAL_HANDOFF') throw error;
      result = {ok:false,status:'manual_handoff',human_action:{kind:'manual_browser',instruction:error.message}};
    }
    }
  }
  result = {format:'track-content-flow-observation-v1',schema_version:1,operation:'flow-inspect',window_session_id:session.session_id,browser_profile:{id:profile.id,name:profile.name},desktop_project_id:session.state.project_id,...result,timing:{started_at:started,completed_at:new Date().toISOString()}};
  if (destination) { await mkdir(path.dirname(destination),{recursive:true}); result.saved_to=destination; await writeFile(destination,JSON.stringify(result,null,2)+'\n',{flag:'wx',mode:0o600}); }
  return options.summary ? {format:result.format,schema_version:1,ok:result.ok,status:result.status,url:result.url,target_id:result.target_id,candidates:result.candidates,browser_profile:result.browser_profile,image_mode_verified:result.image_mode_verified,readiness:result.readiness,human_action:result.human_action,message:result.message,saved_to:result.saved_to} : result;
}
