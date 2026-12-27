import test from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import { connectPage } from '../agent-control/cdp.mjs';
import { buildBrollSearchUrl } from '../agent-control/broll-search.mjs';
import { brollPageKind, classifyBrollPage } from '../agent-control/broll-page.mjs';
import { brollInspectExpression } from '../agent-control/broll-inspect.mjs';
import { brollResultsExpression } from '../agent-control/broll-results.mjs';
import { matchesBrollUrl, runBrollCommand } from '../agent-control/broll-commands.mjs';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

test('search routes, redirects and filters preserve the requested source and query', () => {
  assert.equal(new URL(buildBrollSearchUrl('pexels','forest path',{orientation:'vertical',resolution:'4k'}).url).searchParams.get('orientation'),'portrait');
  assert.match(buildBrollSearchUrl('mixkit','Forêt lumineuse').url,/discover\/foret-lumineuse\/$/u);
  assert.throws(()=>buildBrollSearchUrl('mixkit','forest',{resolution:'4k'}));
  assert.ok(matchesBrollUrl('https://mixkit.co/free-stock-video/forest/','https://mixkit.co/free-stock-video/discover/forest/','mixkit'));
  assert.ok(!matchesBrollUrl('https://mixkit.co/free-stock-video/ocean/','https://mixkit.co/free-stock-video/discover/forest/','mixkit'));
  assert.ok(!matchesBrollUrl('', 'https://mixkit.co/free-stock-video/discover/forest/','mixkit'));
  assert.ok(!matchesBrollUrl('https://www.pexels.com/search/videos/?q=forest','https://www.pexels.com/search/videos/?q=forest&orientation=landscape','pexels'));
  assert.equal(brollPageKind('openverse','https://openverse.org/fr/image/a3ac7a78-188b-4e96-8349-ae778b84d484?q=egypte'),'asset');
  assert.equal(brollPageKind('openverse','https://openverse.org/fr/search/image?q=forest'),'search');
  assert.equal(brollPageKind('mixkit','https://mixkit.co/free-stock-video/meadow-40657/'),'asset');
  assert.equal(brollPageKind('mixkit','https://mixkit.co/free-stock-video/forest/'),'search');
});

test('human handoff is based on the page gate, not comments or a footer mentioning CAPTCHA', () => {
  const base={url:'https://pixabay.com/videos/forest-287510/',title:'Forest video',ready:'complete'};
  assert.equal(classifyBrollPage({...base,body_text:'Log in or Join Pixabay to view comments. Protected by reCAPTCHA.'}).status,'loaded');
  assert.equal(classifyBrollPage({...base,title:'Un instant…',body_text:'Vérification de sécurité en cours'}).human_action,'captcha');
  assert.equal(classifyBrollPage({...base,challenge_gate:true}).status,'challenge');
  assert.equal(classifyBrollPage({...base,url:'https://pixabay.com/accounts/login/',title:'Log in'}).human_action,'login');
  assert.equal(classifyBrollPage({...base,title:'Page not found'}).status,'not_found');
  assert.equal(classifyBrollPage({...base,ready:'loading'}).status,'loading');
});

function sandbox({site='pixabay',url='https://pixabay.com/videos/forest-287510/',jsonld=[],videos=[],anchors=[]}={}) {
  const document={
    title:'Forest video',readyState:'complete',body:{innerText:'Forest video'},scrollingElement:{scrollHeight:2000},
    querySelector(selector){
      if(selector==='h1')return {innerText:'Forest'};
      if(selector==='link[rel="canonical"]')return {href:url};
      return null;
    },
    querySelectorAll(selector){
      if(selector==='script[type="application/ld+json"]')return jsonld.map(textContent=>({textContent}));
      if(selector==='video')return videos;
      if(selector==='a[href]')return anchors;
      return [];
    },
  };
  return {document,location:{href:url},URL,scrollX:0,scrollY:0,innerHeight:900,getComputedStyle:()=>({visibility:'visible',display:'block'}),site};
}

test('inspection preserves main asset metadata and observed URLs, without mixing related videos', () => {
  const current='https://cdn.pixabay.com/video/2025/06/24/287510_large.mp4';
  const video=url=>({currentSrc:url,src:url,videoWidth:0,videoHeight:0,duration:NaN,readyState:0,error:{code:4,message:'Unsupported source'},poster:'https://cdn.pixabay.com/video/287510.jpg',closest:()=>null,querySelector:()=>null,querySelectorAll:()=>[]});
  const schema={'@type':'VideoObject',url:'https://pixabay.com/videos/forest-287510/',name:'Forest',author:{name:'Creator'},contentUrl:current,width:3840,height:2160,duration:'PT16S',keywords:'Forest, Moss'};
  const other={...schema,url:'https://pixabay.com/videos/other-5/',name:'Other',contentUrl:'https://cdn.pixabay.com/video/other.mp4'};
  const env=sandbox({jsonld:[JSON.stringify({'@graph':[other,schema]}),'{invalid'],videos:[video(current),video(other.contentUrl)]});
  const result=vm.runInNewContext(brollInspectExpression('pixabay'),env);
  assert.equal(result.asset.title,'Forest');
  assert.equal(result.asset.creator[0].name,'Creator');
  assert.equal(result.asset.duration_seconds,16);
  assert.equal(result.asset.width,3840);
  assert.equal(result.variants.length,1);
  assert.equal(result.variants[0].url,current);
  assert.equal(result.playback[0].error.code,4);
  assert.equal(result.malformed_json_ld,1);
});

test('private URL parameters are never exported as observed media URLs', () => {
  const env=sandbox({jsonld:[JSON.stringify({'@type':'VideoObject',name:'Forest',contentUrl:'https://cdn.pixabay.com/video/287510.mp4?access_token=private'})]});
  const result=vm.runInNewContext(brollInspectExpression('pixabay'),env);
  assert.equal(result.variants.length,0);
});

function anchor(href,{alt='Forest',text='',className='',preview=null}={}) {
  const image={alt,currentSrc:'https://cdn.example.com/forest.jpg'};
  const video=preview?{currentSrc:preview,poster:'https://cdn.example.com/poster.jpg',getAttribute:()=>null}:null;
  const card={innerText:text,className,querySelector:q=>q==='img'?image:q==='video'?video:null};
  return {href,innerText:text,parentElement:card,getAttribute:()=>null,closest:()=>card,querySelector:()=>null,getClientRects:()=>[{}],getBoundingClientRect:()=>({top:10,bottom:200})};
}

test('result extraction deduplicates Openverse locale links and keeps image and video roles distinct', () => {
  const id='a3ac7a78-188b-4e96-8349-ae778b84d484';
  const env=sandbox({url:'https://openverse.org/fr/search/image?q=forest',anchors:[anchor(`https://openverse.org/fr/image/${id}?q=forest`),anchor(`https://openverse.org/fr/image/${id}?q=forest&p=2`)]});
  const result=vm.runInNewContext(brollResultsExpression('openverse',5),env);
  assert.equal(result.items.length,1);
  assert.equal(result.items[0].kind,'image');
  assert.equal(result.items[0].media_id,id);
  assert.equal(result.items[0].preview,null);
  assert.equal(result.items[0].url,`https://openverse.org/fr/image/${id}`);
});

test('collection skips signalled paid cards before applying its result limit', () => {
  const env=sandbox({url:'https://coverr.co/s?q=forest',anchors:[anchor('https://coverr.co/videos/premium-1',{className:'coverr-premium'}),anchor('https://coverr.co/videos/forest-2',{preview:'https://cdn.coverr.co/videos/forest/720p.mp4'})]});
  const result=vm.runInNewContext(brollResultsExpression('coverr',1,{freeOnly:true}),env);
  assert.equal(result.paid_items_skipped,1);
  assert.equal(result.items.length,1);
  assert.equal(result.items[0].url,'https://coverr.co/videos/forest-2');
  assert.equal(result.items[0].preview,'https://cdn.coverr.co/videos/forest/720p.mp4');
  assert.throws(()=>brollResultsExpression('unknown'));
  assert.throws(()=>brollResultsExpression('pixabay',51));
});

test('CDP uses one verified socket for multiple reads and routes responses by request ID', async () => {
  const original=globalThis.WebSocket;
  let connections=0;
  class FakeSocket extends EventTarget {
    constructor(url){super();connections++;assert.match(String(url),/^ws:\/\/127\.0\.0\.1/u);setTimeout(()=>this.dispatchEvent(new Event('open')),0);}
    send(raw){const {id,method}=JSON.parse(raw);setTimeout(()=>this.dispatchEvent(new MessageEvent('message',{data:JSON.stringify({id,result:{method}})})),id===1?10:0);}
    close(){queueMicrotask(()=>this.dispatchEvent(new Event('close')));}
  }
  globalThis.WebSocket=FakeSocket;
  let page;
  try{
    page=await connectPage('unused','chrome_sites','one',{surface:'chrome_sites',targets:[{id:'one',url:'https://pixabay.com/',webSocketDebuggerUrl:'ws://127.0.0.1:9000/devtools/page/one'}]});
    const [first,second]=await Promise.all([page.send('Runtime.evaluate'),page.send('Page.getLayoutMetrics')]);
    assert.equal(first.method,'Runtime.evaluate');assert.equal(second.method,'Page.getLayoutMetrics');assert.equal(connections,1);
    page.close();await assert.rejects(page.send('Runtime.evaluate'),/fermée/u);
    await assert.rejects(connectPage('unused','chrome_sites','one',{surface:'chrome_sites',targets:[{id:'one',webSocketDebuggerUrl:'ws://remote.example/devtools/one'}]}),/loopback/u);
  }finally{page?.close();globalThis.WebSocket=original;}
});

test('observation output is exclusive and preflight rejects a collision before browser work', async () => {
  const repo=fileURLToPath(new URL('../../../',import.meta.url));
  const directory=await mkdtemp(path.join(repo,'work/.broll-tests-'));
  try{
    const output=path.join(directory,'catalog.json');
    await runBrollCommand('unused','broll-catalog',[],{output});
    const first=await readFile(output,'utf8');
    await assert.rejects(runBrollCommand('unused','broll-search',['pixabay','forest'],{output}),/existe déjà/u);
    assert.equal(await readFile(output,'utf8'),first);
    await assert.rejects(runBrollCommand('unused','broll-catalog',[],{output:path.join(repo,'../outside.json')}),/dans le dépôt/u);
    const data=JSON.parse(first);assert.equal(data.format,'track-content-broll-observation-v1');assert.ok(data.timing.completed_at);
    await writeFile(path.join(directory,'unrelated.json'),'{}');
    await assert.rejects(runBrollCommand('unused','broll-resume',[path.join(directory,'unrelated.json')]),/observation B-roll/u);
  }finally{
    const relative=path.relative(path.join(repo,'work'),directory);
    assert.ok(relative.startsWith('.broll-tests-')&&!relative.includes(path.sep));
    await rm(directory,{recursive:true});
  }
});
