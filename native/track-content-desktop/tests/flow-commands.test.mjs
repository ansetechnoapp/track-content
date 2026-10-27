import test from 'node:test';
import assert from 'node:assert/strict';
import { inspectFlow } from '../agent-control/flow-commands.mjs';

function context(overrides = {}) {
  return {session_id:'window-1',state:{project_id:'production-1',browser_profiles:{active_session_id:'default',sessions:[{id:'default',name:'Personnel'},{id:'other',name:'Travail'}],runtime:{state:'running',process_alive:true,controlled:true,active_target_id:'flow-1',pages:[{target_id:'flow-1',session_id:'default'},{target_id:'other-1',session_id:'other'}],...overrides}}}};
}
const page = {id:'flow-1',url:'https://flow.google.com/project/one',title:'Projet'};
function controls(session, pages = [page], data = {host:'flow.google.com',url:page.url,editors:[{label:'Que voulez-vous créer ?',role:'textbox'}]}) {
  const effects = {connections:0,closed:0,methods:[]};
  return {effects,dependencies:{selectSession:async()=>session,targets:async()=>({surface:'chrome_sites',targets:pages}),connectPage:async()=>{effects.connections++;return {send:async(method)=>{effects.methods.push(method);return {result:{value:data}};},close:()=>effects.closed++};}}};
}
test('manual handoff never opens CDP',async()=>{
  const fixture=controls(context({controlled:false}));
  const result=await inspectFlow('exe',undefined,{},fixture.dependencies);
  assert.equal(result.status,'manual_handoff');assert.equal(fixture.effects.connections,0);
});
test('startup does not falsely request account sign-in',async()=>{
  const fixture=controls(context({state:'starting',process_alive:false,controlled:false}));
  fixture.dependencies.selectSession=async()=>{const s=context({state:'starting',process_alive:false,controlled:false});s.state.browser_profiles.active_session_id=null;return s;};
  const result=await inspectFlow('exe',undefined,{},fixture.dependencies);
  assert.equal(result.status,'browser_unavailable');assert.equal(fixture.effects.connections,0);
});
test('ambiguous summary retains safe candidate IDs without query or account labels',async()=>{
  const session=context();session.state.browser_profiles.runtime.pages.push({target_id:'flow-2',session_id:'default'});
  const fixture=controls(session,[{...page,title:'Account person@example.com',url:page.url+'?token=secret#session'},{id:'flow-2',title:'Two',url:'https://flow.google.com/project/two'}]);
  const result=await inspectFlow('exe',undefined,{summary:true},fixture.dependencies);
  assert.equal(result.status,'target_required');assert.equal(result.candidates.length,2);
  assert.equal(result.candidates[0].target_id,'flow-1');assert.equal(result.candidates[0].url,page.url);
  assert.doesNotMatch(JSON.stringify(result),/secret|example.com/);assert.equal(fixture.effects.connections,0);
});
test('requested profile must be the active profile',async()=>{
  const fixture=controls(context());
  await assert.rejects(inspectFlow('exe',undefined,{browserProfile:'Travail'},fixture.dependencies),/Activer explicitement/);
  assert.equal(fixture.effects.connections,0);
});
test('explicit target from a different profile is refused',async()=>{
  const fixture=controls(context(),[page,{id:'other-1',url:'https://flow.google.com/project/two'}]);
  const result=await inspectFlow('exe','other-1',{},fixture.dependencies);
  assert.equal(result.status,'target_required');assert.equal(fixture.effects.connections,0);
});
test('a redirected active Google login becomes a handoff observation',async()=>{
  const fixture=controls(context(),[{id:'flow-1',url:'https://accounts.google.com/signin'}],{host:'accounts.google.com',url:'https://accounts.google.com/'});
  const result=await inspectFlow('exe','flow-1',{},fixture.dependencies);
  assert.equal(result.status,'login_required');assert.equal(fixture.effects.closed,1);
  assert.deepEqual(fixture.effects.methods,['Runtime.evaluate']);
});
test('observation preserves production context and stays read-only',async()=>{
  const fixture=controls(context());
  const result=await inspectFlow('exe','flow-1',{},fixture.dependencies);
  assert.equal(result.desktop_project_id,'production-1');assert.equal(result.browser_profile.name,'Personnel');
  assert.equal(result.target_id,'flow-1');assert.equal(result.image_mode_verified,false);
  assert.equal(fixture.effects.closed,1);assert.deepEqual(fixture.effects.methods,['Runtime.evaluate']);
});
