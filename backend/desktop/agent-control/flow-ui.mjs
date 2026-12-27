import { FLOW_HOSTS } from './flow-page.mjs';

function projectAddress(value) {
  const url = new URL(value);
  if (url.protocol !== 'https:' || !FLOW_HOSTS.includes(url.hostname) || url.username || url.password || url.search || url.hash || !/\/(?:project|projects)\/[^/]+/u.test(url.pathname)) throw new Error('URL exacte du projet Flow requise, sans jeton ni fragment.');
  return url.origin + url.pathname;
}
async function evaluate(page, expression) {
  const response = await page.send('Runtime.evaluate',{expression,returnByValue:true});
  if (!response.result?.value || typeof response.result.value !== 'object') throw new Error('Observation de contrôle absente.');
  return response.result.value;
}
function refuse(result) {
  const error = new Error(`Contrôle Flow refusé : ${result.reason || 'état modifié'}${result.count !== undefined ? ` (${result.count} correspondances)` : ''}.`);
  error.code='FLOW_UI_STATE_CHANGED';throw error;
}

// Callers first select the verified CEF page/profile with the shared native contract.
// This helper never retries a dispatched input or interprets it as business success.
export async function clickFlowControl(page, {expectedUrl,label}) {
  const expected = projectAddress(expectedUrl);
  if (typeof label !== 'string' || !label.trim() || label.length > 300) throw new Error('Libellé observé requis.');
  const state = await evaluate(page,`(() => {
    if(location.origin+location.pathname!==${JSON.stringify(expected)})return {ok:false,reason:'project_changed'};
    const normalize=v=>String(v||'').replace(/\\s+/gu,' ').trim();
    const wanted=normalize(${JSON.stringify(label)});
    const items=[...document.querySelectorAll('button,[role=button],[role=menuitem],[role=option]')].filter(e=>e.getClientRects().length&&getComputedStyle(e).visibility!=='hidden'&&normalize(e.getAttribute('aria-label')||e.innerText)===wanted);
    if(items.length!==1)return {ok:false,reason:'control_not_unique',count:items.length};
    const e=items[0],r=e.getBoundingClientRect();if(e.disabled||e.getAttribute('aria-disabled')==='true'||r.width<1||r.height<1)return {ok:false,reason:'control_disabled'};
    const x=r.x+r.width/2,y=r.y+r.height/2;if(x<0||y<0||x>=innerWidth||y>=innerHeight)return {ok:false,reason:'outside_viewport'};
    const hit=document.elementFromPoint(x,y);if(!hit||(hit!==e&&!e.contains(hit)))return {ok:false,reason:'control_obscured'};
    return {ok:true,x,y};
  })()`);
  if (!state.ok) refuse(state);
  await page.send('Input.dispatchMouseEvent',{type:'mouseMoved',x:state.x,y:state.y});
  try {
    await page.send('Input.dispatchMouseEvent',{type:'mousePressed',x:state.x,y:state.y,button:'left',buttons:1,clickCount:1});
    await page.send('Input.dispatchMouseEvent',{type:'mouseReleased',x:state.x,y:state.y,button:'left',buttons:0,clickCount:1});
  } catch(error) { const uncertain=new Error('Entrée souris Flow incertaine; observer la page avant toute reprise.',{cause:error});uncertain.code='FLOW_UI_OUTCOME_UNCERTAIN';throw uncertain; }
  return {input_dispatched:true,label,verification_required:true};
}

export async function fillFlowPrompt(page,{expectedUrl,prompt,expectedCurrent=''}) {
  const expected=projectAddress(expectedUrl);
  if(typeof prompt!=='string'||!prompt.trim()||prompt.length>16000||typeof expectedCurrent!=='string')throw new Error('Prompt texte borné requis.');
  const state=await evaluate(page,`(() => {
    if(location.origin+location.pathname!==${JSON.stringify(expected)})return {ok:false,reason:'project_changed'};
    const editors=[...document.querySelectorAll('[contenteditable=true][role=textbox],textarea')].filter(e=>e.getClientRects().length&&!e.disabled);
    if(editors.length!==1)return {ok:false,reason:'editor_not_unique',count:editors.length};
    const e=editors[0],current=String(e.value??e.innerText??''),expected=${JSON.stringify(expectedCurrent)};
    if(expected===''?current.trim()!=='':current!==expected)return {ok:false,reason:'draft_changed'};
    e.focus();return {ok:true};
  })()`);
  if(!state.ok)refuse(state);
  if(expectedCurrent){
    await page.send('Input.dispatchKeyEvent',{type:'keyDown',key:'a',code:'KeyA',windowsVirtualKeyCode:65,modifiers:2});
    await page.send('Input.dispatchKeyEvent',{type:'keyUp',key:'a',code:'KeyA',windowsVirtualKeyCode:65,modifiers:2});
  }
  await page.send('Input.insertText',{text:prompt});
  const result=await evaluate(page,`(() => {const e=document.activeElement;return {prompt_matches:String(e?.value??e?.innerText??'').trim()===${JSON.stringify(prompt.trim())}};})()`);
  if(!result.prompt_matches)throw Object.assign(new Error('La saisie Flow doit être relue avant envoi.'),{code:'FLOW_UI_OUTCOME_UNCERTAIN'});
  return {prompt_matches:true,length:prompt.length,submitted:false};
}
