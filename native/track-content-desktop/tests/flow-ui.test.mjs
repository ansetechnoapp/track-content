import test from 'node:test';import assert from 'node:assert/strict';
import vm from 'node:vm';
import {clickFlowControl,fillFlowPrompt} from '../agent-control/flow-ui.mjs';
const expectedUrl='https://flow.google.com/project/example';
function fake(values){const calls=[];return {calls,send:async(method,params)=>{calls.push({method,params});if(method==='Runtime.evaluate')return {result:{value:values.shift()}};return {};}};}
test('ambiguous or moved controls cause no pointer input',async()=>{for(const reason of ['control_not_unique','project_changed']){const page=fake([{ok:false,reason,count:2}]);await assert.rejects(clickFlowControl(page,{expectedUrl,label:'Télécharger'}),{code:'FLOW_UI_STATE_CHANGED'});assert.deepEqual(page.calls.map(c=>c.method),['Runtime.evaluate']);}});
test('a verified visible control uses native pointer down/up once',async()=>{const page=fake([{ok:true,x:100,y:200}]);const result=await clickFlowControl(page,{expectedUrl,label:'Télécharger'});assert.equal(result.verification_required,true);assert.deepEqual(page.calls.filter(c=>c.method==='Input.dispatchMouseEvent').map(c=>c.params.type),['mouseMoved','mousePressed','mouseReleased']);});
test('pointer failure is uncertain and is never retried',async()=>{let presses=0;const page=fake([{ok:true,x:1,y:2}]);const send=page.send;page.send=async(m,p)=>{if(p?.type==='mousePressed'){presses++;throw new Error('connection lost');}return send(m,p);};await assert.rejects(clickFlowControl(page,{expectedUrl,label:'Générer'}),{code:'FLOW_UI_OUTCOME_UNCERTAIN'});assert.equal(presses,1);});
test('changed prompt is preserved without keyboard input',async()=>{const page=fake([{ok:false,reason:'draft_changed'}]);await assert.rejects(fillFlowPrompt(page,{expectedUrl,prompt:'new'}),{code:'FLOW_UI_STATE_CHANGED'});assert.equal(page.calls.length,1);});
test('filling verifies visible draft and does not submit',async()=>{const page=fake([{ok:true},{prompt_matches:true}]);const r=await fillFlowPrompt(page,{expectedUrl,prompt:'One image'});assert.equal(r.submitted,false);assert.deepEqual(page.calls.map(c=>c.method),['Runtime.evaluate','Input.insertText','Runtime.evaluate']);});
test('credentials and query-bearing project URLs are rejected before page access',async()=>{for(const url of ['https://flow.google.com/project/x?token=private','https://x:y@flow.google.com/project/x','https://example.com/project/x']){const page=fake([]);await assert.rejects(clickFlowControl(page,{expectedUrl:url,label:'Generate'}));assert.equal(page.calls.length,0);}});
test('a contenteditable blank paragraph and its trailing newline are handled as visible prompt text',async()=>{
  const document={activeElement:null};
  const editor={innerText:'\n',disabled:false,getClientRects:()=>[{}],focus(){document.activeElement=this;}};
  document.querySelectorAll=()=>[editor];
  const calls=[];
  const page={send:async(method,params)=>{calls.push(method);if(method==='Runtime.evaluate')return {result:{value:vm.runInNewContext(params.expression,{document,location:{origin:'https://flow.google.com',pathname:'/project/example'}})}};if(method==='Input.insertText')editor.innerText=params.text+'\n';return {};}};
  const result=await fillFlowPrompt(page,{expectedUrl,prompt:'Image précise',expectedCurrent:''});
  assert.equal(result.prompt_matches,true);assert.equal(result.submitted,false);assert.deepEqual(calls,['Runtime.evaluate','Input.insertText','Runtime.evaluate']);
});
