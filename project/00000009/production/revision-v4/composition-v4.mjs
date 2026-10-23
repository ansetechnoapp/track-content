// Une minute pour commencer — v4. Standalone, deterministic Canvas composition.
// Creative data, vector drawing and scene orchestration are separated below.
const W=1080,H=1920;
const C={paper:'#F2E9D9',ink:'#202824',orange:'#C87832',muted:'#A9AA97',white:'#FFF9EC',green:'#60766B'};
const TIMES=[0,5.3,9.2,14.375,19.5,24.6,27.746,32.4,38.909,43.3,49.755,54.4,60];
const SCENES=[
 {name:'Le moment parfait',layout:'film',title:['LE MOMENT','PARFAIT ?'],caption:'Et si tu commençais avant de te sentir prêt ?'},
 {name:'Ce qui attend',layout:'paper',title:['TOUT EST','EN ATTENTE.'],caption:'Un écran. Une paire de chaussures. Une première action.'},
 {name:'Réduire la montagne',layout:'ink',title:['TOUT FAIRE.','VRAIMENT ?'],caption:'La tâche paraît immense. Le premier geste peut être petit.'},
 {name:'Choisir une chose',layout:'film',title:['UNE SEULE','CHOSE.'],caption:'Regarde autour de toi. Choisis ce qui compte.'},
 {name:'Faire le geste',layout:'paper',title:['OUVRE.','ÉCRIS. AGIS.'],caption:'Une action devient quelque chose de concret.'},
 {name:'Commencer petit',layout:'ink',title:['PETIT.','MAIS RÉEL.'],caption:'Le premier pas existe dès que tu le fais.'},
 {name:'Une minute pour respirer',layout:'paper',title:['60 SECONDES.','POUR AGIR.'],caption:'Laisse le résultat. Reviens au geste.'},
 {name:'Sentir puis avancer',layout:'film',title:['UN GESTE.','PUIS LE SUIVANT.'],caption:'Les pieds au sol. Les épaules relâchées.'},
 {name:'Ce qui a changé',layout:'ink',title:['PAS SIX MOIS.','CETTE MINUTE.'],caption:'Observe le changement déjà présent devant toi.'},
 {name:'Choisir maintenant',layout:'paper',title:['CHOISIS','MAINTENANT.'],caption:'La prochaine minute est à ta portée.'},
 {name:'Un début',layout:'film',title:['QUELQUE CHOSE','A COMMENCÉ.'],caption:'Un début que l’attente ne pouvait pas t’offrir.'},
 {name:'Recommencer',layout:'ink',title:['TU AS DÉJÀ','COMMENCÉ.'],caption:'Demain, recommence.'},
];
const clamp=(v,a=0,b=1)=>Math.max(a,Math.min(b,v));
const mix=(a,b,p)=>a+(b-a)*p;
const prog=(t,a,d=1)=>clamp((t-a)/d);
const smooth=p=>{p=clamp(p);return p*p*(3-2*p);};
const out=p=>1-Math.pow(1-clamp(p),3);
const PI=Math.PI,TAU=PI*2;

// Drawing primitives. All coordinates are in the 1080 × 1920 design space.
function rect(c,x,y,w,h,fill,r=0){c.fillStyle=fill;c.beginPath();c.roundRect(x,y,Math.max(.01,w),Math.max(.01,h),r);c.fill();}
function line(c,pts,p=1,color=C.ink,width=5){
 c.save();c.strokeStyle=color;c.lineWidth=width;c.lineCap='round';c.lineJoin='round';
 let total=0;for(let i=1;i<pts.length;i++)total+=Math.hypot(pts[i][0]-pts[i-1][0],pts[i][1]-pts[i-1][1]);
 let left=total*clamp(p);c.beginPath();c.moveTo(...pts[0]);
 for(let i=1;i<pts.length&&left>0;i++){let a=pts[i-1],b=pts[i],d=Math.hypot(b[0]-a[0],b[1]-a[1]);let f=Math.min(1,left/(d||1));c.lineTo(mix(a[0],b[0],f),mix(a[1],b[1],f));left-=d;}
 c.stroke();c.restore();
}
function circle(c,x,y,r,p=1,color=C.orange,width=8,start=-PI/2){c.save();c.lineWidth=width;c.strokeStyle=color;c.lineCap='round';c.beginPath();c.arc(x,y,Math.max(.1,r),start,start+TAU*clamp(p));c.stroke();c.restore();}
function text(c,s,x,y,size=60,color=C.ink,font='Impact',max=920,align='left'){
 c.save();c.fillStyle=color;c.textBaseline='alphabetic';c.textAlign=align;c.font=`${font==='Arial'?'700 ':''}${size}px "${font}"`;
 const measured=c.measureText(s).width;if(measured>max){size*=max/measured;c.font=`${font==='Arial'?'700 ':''}${size}px "${font}"`;}
 c.fillText(s,x,y);c.restore();
}
function label(c,s,x,y,color=C.ink,max=800){text(c,s,x,y,28,color,'Arial',max);}
function check(c,x,y,p=1,color=C.orange,s=1){line(c,[[x-28*s,y],[x-6*s,y+24*s],[x+43*s,y-35*s]],p,color,9*s);}
function arrow(c,x1,y1,x2,y2,p=1,color=C.orange){line(c,[[x1,y1],[x2,y2]],p,color,7);if(p>.85){const a=Math.atan2(y2-y1,x2-x1);line(c,[[x2-23*Math.cos(a-.55),y2-23*Math.sin(a-.55)],[x2,y2],[x2-23*Math.cos(a+.55),y2-23*Math.sin(a+.55)]],prog(p,.85,.15),color,7);}}
function paper(c,x,y,w,h,angle=0,fill=C.paper){c.save();c.translate(x,y);c.rotate(angle);c.shadowColor='#00000036';c.shadowBlur=24;c.shadowOffsetY=15;rect(c,-w/2,-h/2,w,h,fill,3);c.shadowColor='transparent';c.restore();}
function rule(c,p=1,y=0,color=C.orange){line(c,[[-410,y],[-290,y],[-200,y-14],[-100,y],[70,y],[160,y+16],[410,y]],p,color,5);}
function drawClock(c,x,y,r,t,color=C.ink){circle(c,x,y,r,prog(t,0,.65),color,6);for(let i=0;i<12;i++){const a=i*TAU/12;line(c,[[x+Math.sin(a)*(r-14),y-Math.cos(a)*(r-14)],[x+Math.sin(a)*(r-4),y-Math.cos(a)*(r-4)]],prog(t,.1+i*.035,.25),color,3);}let a=-PI/2+out(prog(t,.3,1.6))*TAU;line(c,[[x,y],[x+Math.cos(a)*r*.65,y+Math.sin(a)*r*.65]],1,C.orange,7);}
function battery(c,x,y,p){rect(c,x-79,y-43,158,86,C.ink,8);rect(c,x+80,y-18,13,36,C.ink,3);rect(c,x-70,y-34,140*clamp(p),68,C.orange,3);}
function thought(c,x,y,t,color){for(let i=0;i<3;i++){const q=out(prog(t,.16*i,.8));circle(c,x+(i-1)*35,y-12-Math.sin(q*PI)*20,27,.85,color,4);}circle(c,x-50,y+45,10,1,color,4);}
function shoe(c,x,y,scale=1,angle=0,fill=C.orange){
 c.save();c.translate(x,y);c.rotate(angle);c.scale(scale,scale);c.fillStyle=fill;c.strokeStyle=C.ink;c.lineWidth=5;c.lineJoin='round';
 c.beginPath();c.moveTo(-142,18);c.lineTo(-118,-65);c.lineTo(-53,-47);c.lineTo(12,-1);c.quadraticCurveTo(32,25,100,28);c.quadraticCurveTo(150,28,148,67);c.lineTo(-145,67);c.closePath();c.fill();c.stroke();
 line(c,[[-135,49],[136,49]],1,C.paper,7);for(let i=0;i<4;i++)line(c,[[-62+i*21,-32+i*11],[-89+i*21,-11+i*11]],1,C.paper,7);c.restore();
}
function document(c,x,y,scale,t,words='PREMIÈRE PHRASE'){
 c.save();c.translate(x,y);c.scale(scale,scale);paper(c,0,0,390,430,-.025);rect(c,-172,-190,344,48,C.ink);label(c,words,-152,-157,C.paper,300);
 for(let i=0;i<5;i++){let p=out(prog(t,.25+i*.27,.75));line(c,[[-145,-100+i*52],[mix(-145,135,p),-100+i*52]],1,i===0?C.orange:'#788173',i===0?9:4);}
 let p=prog(t,1.6,.8);check(c,112,148,p,C.orange,.8);c.restore();
}
function torso(c,t,color){
 const lower=out(prog(t,1.0,1.5))*34;circle(c,0,-150,46,1,color,7);
 line(c,[[-145,120],[-120,-28+lower],[-55,-65+lower],[55,-65+lower],[120,-28+lower],[145,120]],1,color,7);
 line(c,[[-35,117],[-40,205],[-105,260]],1,color,7);line(c,[[35,117],[40,205],[105,260]],1,color,7);
 line(c,[[-135,275],[-65,275]],prog(t,0,.8),C.orange,13);line(c,[[65,275],[135,275]],prog(t,.4,.8),C.orange,13);
 arrow(c,-210,-95,-210,-15+lower,prog(t,.8,1),C.orange);arrow(c,210,-95,210,-15+lower,prog(t,1.2,1),C.orange);
}
function cube(c,x,y,size,angle){
 const verts=[[-1,-1,-1],[1,-1,-1],[1,1,-1],[-1,1,-1],[-1,-1,1],[1,-1,1],[1,1,1],[-1,1,1]].map(([a,b,d])=>{
  const xx=a*Math.cos(angle)+d*Math.sin(angle),zz=-a*Math.sin(angle)+d*Math.cos(angle);const yy=b*.94-zz*.34,z=b*.34+zz*.94;const p=700/(700+z*size);return {x:x+xx*size*p,y:y+yy*size*p,z};
 });
 const faces=[{v:[0,1,2,3],f:C.orange},{v:[4,7,6,5],f:'#CB7C39'},{v:[0,4,5,1],f:'#F4BA77'},{v:[3,2,6,7],f:'#8F522C'},{v:[1,5,6,2],f:'#AE6632'},{v:[0,3,7,4],f:'#E49B56'}];
 faces.sort((a,b)=>b.v.reduce((s,i)=>s+verts[i].z,0)-a.v.reduce((s,i)=>s+verts[i].z,0));
 for(const face of faces){c.fillStyle=face.f;c.strokeStyle=C.ink;c.lineWidth=3;c.beginPath();face.v.forEach((i,k)=>k?c.lineTo(verts[i].x,verts[i].y):c.moveTo(verts[i].x,verts[i].y));c.closePath();c.fill();c.stroke();}
}
function calendar(c,x,y,w,h,n,p=1,fill=C.paper){c.save();c.globalAlpha*=clamp(p);paper(c,x,y,w,h,0,fill);rect(c,x-w/2,y-h/2,w,42,C.orange);for(let j=0;j<2;j++)line(c,[[x+(j?1:-1)*w*.28,y-h/2-14],[x+(j?1:-1)*w*.28,y-h/2+15]],1,C.ink,7);text(c,String(n).padStart(2,'0'),x,y+47,h*.44,C.ink,'Impact',w*.8,'center');c.restore();}

// Media and the three related visual layouts.
async function footage(c,assets,t,x,y,w,h){
 let k=t<14.375?0:t<49.755?1:2;
 const ids=['pexels-cottonbro-4769547','pexels-cottonbro-4769553','pexels-cottonbro-4769541'];
 const a=assets.find(a=>a.id===ids[k]);if(!a?.element)throw new Error('Plan filmé absent : '+ids[k]);
 const starts=[0,14.375,49.755],ends=[14.375,49.755,60];const p=clamp((t-starts[k])/(ends[k]-starts[k]));
 await a.seek(p*Math.min(a.durationSeconds-.05, k===2?10.245:a.durationSeconds-.05));
 const v=a.element,scale=Math.max(w/v.videoWidth,h/v.videoHeight)*(1+.025*p);const vw=v.videoWidth*scale,vh=v.videoHeight*scale;
 c.save();c.beginPath();c.rect(x,y,w,h);c.clip();c.drawImage(v,x+(w-vw)/2,y+(h-vh)*.42,vw,vh);c.restore();
}
async function base(c,i,t,assets){
 const s=SCENES[i],u=t-TIMES[i],light=s.layout==='paper';
 rect(c,0,0,W,H,light?C.paper:C.ink);
 if(s.layout==='film'){
  await footage(c,assets,t,0,0,W,H);const g=c.createLinearGradient(0,0,0,H);g.addColorStop(0,'#101A16D9');g.addColorStop(.38,'#101A1659');g.addColorStop(1,'#101A16E8');c.fillStyle=g;c.fillRect(0,0,W,H);
  paper(c,540,1315,970,760,-.012+out(prog(u,0,.7))*.012);
 } else if(light){
  c.save();c.translate(845,472);c.rotate(.035);rect(c,-175,-330,350,660,C.ink);await footage(c,assets,t,-166,-321,332,642);c.restore();
  line(c,[[80,850],[1000,850]],out(prog(u,.2,.9)),C.ink,2);
 } else {
  c.save();c.globalAlpha=.65;await footage(c,assets,t,80,1530,920,245);c.restore();
  line(c,[[80,1500],[1000,1500]],out(prog(u,.1,.9)),C.orange,3);
 }
 const ink=light?C.ink:C.paper;
 label(c,`${String(i+1).padStart(2,'0')}  /  UNE MINUTE POUR COMMENCER`,80,104,ink,920);
 const max=light?555:920,size=light?112:136,y=light?330:340;
 for(let j=0;j<s.title.length;j++){
  const p=out(prog(u,j*.14,.65));c.save();c.beginPath();c.rect(74,y-145+j*(size+16),max+20,160);c.clip();c.globalAlpha=p;
  text(c,s.title[j],80,y+j*(size+16)+(1-p)*145,size,j===1?C.orange:ink,'Impact',max);c.restore();
 }
 const capY=light?738:735;const words=s.caption.split(' ');let lines=[''];for(const word of words){const last=lines.length-1;if((lines[last]+' '+word).length>(light?29:48))lines.push(word);else lines[last]+=(lines[last]?' ':'')+word;}
 for(let j=0;j<lines.length;j++){c.save();c.globalAlpha=out(prog(u,.5+j*.1,.5));text(c,lines[j],80,capY+j*46,34,ink,'Arial',light?540:900);c.restore();}
 const guide=out(prog(u,.3,1));line(c,[[80,1880],[80+920*t/60,1880]],1,C.orange,5);
 for(let n=0;n<12;n++){c.fillStyle=n<=i?C.orange:(light?'#20282444':'#F2E9D944');c.beginPath();c.arc(80+n*28,1825,4,0,TAU);c.fill();}
 c.save();c.globalAlpha=.11;for(let n=0;n<110;n++){const xx=(n*173+41)%1080,yy=(n*317+90)%1920;c.fillStyle=light?C.ink:C.paper;c.fillRect(xx,yy,1,2);}c.restore();
 return {u,ink: s.layout==='ink'?C.paper:C.ink,y:s.layout==='ink'?1120:1290,guide};
}

// Each scene has a distinct internal action. Time is local; no accumulated state.
function waiting(c,u,k){
 const labels=['ÉNERGIE','TEMPS','DOUTES'];
 for(let n=0;n<3;n++){const p=out(prog(u,.4+n*.75,.75)),x=(n-1)*285;c.save();c.translate(x,(1-p)*160);c.globalAlpha=p;
  if(n===0)battery(c,0,-60,prog(u,1.5,1.4));if(n===1)drawClock(c,0,-60,75,u-1.5,k);if(n===2)thought(c,0,-65,u-2.5,k);
  text(c,labels[n],0,100,41,k,'Impact',255,'center');c.restore();}
 const p=out(prog(u,3.5,1.4));line(c,[[-380,160],[-380,210],[0,210],[380,210],[380,160]],p,k,4);
 text(c,'ET SI TU COMMENÇAIS ?',0,295,49,C.orange,'Impact',850,'center');
}
function idleObjects(c,u,k){
 const swap=out(prog(u,1.45,.65));c.save();c.translate(-swap*650,0);c.globalAlpha=1-swap;
 rect(c,-285,-210,570,340,C.ink,10);rect(c,-267,-192,534,302,C.white);line(c,[[-330,145],[330,145]],out(prog(u,0,.6)),k,15);
 text(c,'VIDE',0,-18,94,C.ink,'Impact',440,'center');line(c,[[130,-65],[130,10]],1,C.orange,5);c.restore();
 c.save();c.translate((1-swap)*650,0);c.globalAlpha=swap;const step=out(prog(u,2.1,.85));shoe(c,-145,20-step*45,.9,-.1);shoe(c,150,115,.9,.12);line(c,[[-365,235],[365,235]],prog(u,2.7,.7),k,5);arrow(c,240,-230,240,-110,prog(u,3.0,.6));c.restore();
}
function mountain(c,u,k){
 const split=out(prog(u,1.8,1.5)),gather=out(prog(u,3.7,1.1));
 if(split<.995)cube(c,0,0,190*(1-split),.25+out(prog(u,.1,1.6))*.5);
 for(let n=0;n<6;n++){let a=n*TAU/6;let x=Math.cos(a)*255*split,y=Math.sin(a)*170*split;const is=n===0;x=mix(x,is?0:Math.sign(x||1)*620,gather);y=mix(y,is?40:y,gather);
  const size=68*split*(is?mix(1,1.4,gather):1-gather);if(size>.2)cube(c,x,y,size,.25+out(prog(u,.1,1.4))*.5+n*.11);}
 let p=prog(u,2.6,.7);text(c,'PARFAIT',0,-270,86,k,'Impact',720,'center');line(c,[[-230,-310],[235,-263]],p,C.orange,12);
 text(c,'COMMENCE PAR UN GESTE',0,310,42,k,'Impact',850,'center');
}
function choose(c,u,k){
 const names=['PROJETS','IDÉES','ENVIES','TRAVAIL','DEMAIN','UNE CHOSE'];const selected=out(prog(u,3.0,1.1));
 for(let n=0;n<6;n++){const x=(n%3-1)*270,y=(Math.floor(n/3)-.5)*220,hero=n===5;const p=out(prog(u,.18+n*.14,.6));
  c.save();c.globalAlpha=p*(hero?1:1-selected*.94);const xx=hero?mix(x,0,selected):x,yy=hero?mix(y,-5,selected):y+selected*140;
  paper(c,xx,yy,240*(hero?1+selected*.9:1),170*(hero?1+selected*.55:1),(n-2.5)*.025*(1-selected),hero?C.orange:C.white);text(c,names[n],xx,yy+16,hero?42:30,C.ink,'Impact',hero?400:210,'center');c.restore();}
 c.save();c.globalAlpha=1-selected;const scan=smooth(prog(u,1.0,2.0));const sx=mix(-270,270,scan),sy=mix(-110,110,scan);line(c,[[sx-128,sy-90],[sx+128,sy-90],[sx+128,sy+90],[sx-128,sy+90],[sx-128,sy-90]],1,C.orange,6);c.restore();
 circle(c,0,0,265,prog(u,3.7,1),C.orange,6);check(c,315,0,prog(u,4.0,.7),C.orange,.9);
}
function action(c,u,k){
 const phase=u<1.4?0:u<2.65?1:u<4?2:3;
 if(phase===0){document(c,0,0,1.2,u,'OUVRE LE DOCUMENT');arrow(c,320,200,320,-90,prog(u,.5,.7));}
 if(phase===1){const q=out(prog(u,1.4,1.1));shoe(c,-145,-70+q*65,1.15,-.1);shoe(c,155,150-q*100,1.15,.08);label(c,'METS TES CHAUSSURES',-250,-250,k,600);}
 if(phase===2){document(c,-60,0,1.25,u-2.6,'ÉCRIS LA PREMIÈRE PHRASE');const q=out(prog(u,2.8,1));c.save();c.translate(-160+q*290,-70+q*52);c.rotate(-.65);rect(c,-10,-90,20,180,C.orange,3);c.beginPath();c.moveTo(-10,90);c.lineTo(0,116);c.lineTo(10,90);c.fillStyle=C.ink;c.fill();c.restore();}
 if(phase===3){circle(c,0,-20,155,prog(u,4,.7),C.orange,13);check(c,0,-20,prog(u,4.25,.65),C.orange,2);text(c,'CONCRET.',0,250,88,k,'Impact',800,'center');}
}
function smallStep(c,u,k){
 for(let n=0;n<3;n++){let p=out(prog(u,n*.65,.75)),x=-285+n*285,y=145-n*85;rect(c,x-115,y+(1-p)*180,230,100,C.orange,2);text(c,String(n+1),x,y+72+(1-p)*180,62,C.ink,'Impact',200,'center');}
 const p=out(prog(u,.2,2.7));line(c,[[-370,90],[-250,90],[-250,-15],[20,-15],[20,-105],[300,-105]],p,k,7);shoe(c,mix(-330,290,p),-125-Math.sin(p*PI*3)**2*55,.53,-.07);
 text(c,'LE PREMIER PAS EST RÉEL.',0,330,52,k,'Impact',860,'center');
}
function minute(c,u,k){
 const breathe=prog(u,3.1,1.4),r=190+breathe*65;
 circle(c,0,-15,r,out(prog(u,0,1.9)),C.orange,20);text(c,'60',0,85,250,k,'Impact',480,'center');
 for(let n=0;n<12;n++){const a=n*TAU/12;line(c,[[Math.sin(a)*(r+25),-15-Math.cos(a)*(r+25)],[Math.sin(a)*(r+44),-15-Math.cos(a)*(r+44)]],prog(u,.1+n*.1,.5),k,4);}
 const q=out(prog(u,1.25,1));c.save();c.globalAlpha=1-smooth(prog(u,2.7,.45));text(c,'LE RÉSULTAT',0,295-q*15,44,k,'Impact',750,'center');line(c,[[-185,260],[185,292]],prog(u,1.8,.8),C.orange,7);c.restore();
 c.save();c.globalAlpha=out(prog(u,3.1,.5));text(c,'RESPIRE.',0,345,68,C.ink,'Impact',480,'center');c.restore();
}
function grounded(c,u,k){
 const path=out(prog(u,2.7,1));c.save();c.globalAlpha=1-path;c.translate(-path*300,-35);torso(c,u,k);c.restore();
 c.save();c.globalAlpha=path;const pts=[[-365,170],[-165,30],[50,120],[300,-140]];line(c,pts,prog(u,2.7,3.5),k,7);
 for(let n=0;n<4;n++){const p=out(prog(u,2.8+n*.7,.6));circle(c,pts[n][0],pts[n][1],43,p,C.orange,8);text(c,String(n+1),pts[n][0],pts[n][1]+16,47,k,'Impact',70,'center');}
 const p=prog(u,3.0,3.4),idx=Math.min(2,Math.floor(p*3)),f=p*3-idx;let a=pts[idx],b=pts[idx+1];shoe(c,mix(a[0],b[0],f),mix(a[1],b[1],f)-70,.37,-.1);c.restore();
 const words=u<2.7?'LES PIEDS AU SOL.':u<4.5?'UN GESTE.':'LE SUIVANT.';text(c,words,0,330,60,k,'Impact',850,'center');
}
function months(c,u,k){
 const shrink=out(prog(u,1.65,1.25));
 for(let n=0;n<6;n++){let x=(n%3-1)*265,y=(Math.floor(n/3)-.5)*205;let p=out(prog(u,n*.1,.6));c.save();c.translate(x+shrink*480,y-shrink*480);c.scale(Math.max(.01,1-shrink),Math.max(.01,1-shrink));calendar(c,0,0,215,165,n+1,p);c.restore();}
 const reveal=out(prog(u,2.0,.85));c.save();c.beginPath();c.rect(-360,-240,720*reveal,580);c.clip();
 for(let j=0;j<2;j++){const x=j?190:-190;paper(c,x,25,280,340,0,C.paper);rect(c,x-140,-145,280,49,j?C.orange:C.muted);text(c,j?'APRÈS':'AVANT',x,-109,36,C.ink,'Impact',235,'center');
  if(j){for(let n=0;n<3;n++)line(c,[[x-95,-40+n*58],[x+90,-40+n*58]],prog(u,2.25+n*.19,.55),n===0?C.orange:C.green,n===0?9:5);check(c,x,164,prog(u,2.8,.65),C.orange,.8);}else{line(c,[[x-92,-40],[x-40,-40]],1,C.muted,4);}}
 arrow(c,-30,25,30,25,prog(u,2.4,.65),C.orange);c.restore();
 text(c,'6 MOIS',0,-290,91,k,'Impact',800,'center');line(c,[[-185,-330],[190,-282]],prog(u,.9,.6),C.orange,9);
}
function now(c,u,k){
 const options=['APRÈS','DEMAIN','MAINTENANT'];
 const select=out(prog(u,2.0,1.35));for(let n=0;n<3;n++){const offset=n-2;const y=offset*135+80;const p=out(prog(u,n*.25,.7));c.save();c.globalAlpha=p*(n===2?1:1-select*.8);paper(c,mix(-90,0,select),y,650,108,(1-select)*offset*.022,n===2?C.orange:C.white);text(c,options[n],0,y+25,n===2?66:49,C.ink,'Impact',600,'center');c.restore();}
 circle(c,0,10,320,prog(u,3.0,3.1),k,4);check(c,355,80,prog(u,3.1,.7),C.orange,1);
 for(let n=0;n<5;n++){let p=out(prog(u,3.65+n*.35,.65));line(c,[[mix(-300,300,p),240+n*10],[mix(-270,330,p),240+n*10]],1,C.orange,3);}
 text(c,'CETTE MINUTE EST À TOI.',0,390,46,k,'Impact',880,'center');
}
function beginning(c,u,k){
 const p=out(prog(u,.1,1.9));circle(c,-300,-60,82,p,C.orange,10);text(c,'60',-300,-30,70,k,'Impact',140,'center');
 line(c,[[-215,-60],[-95,-60],[-20,20],[210,20]],prog(u,.8,1.3),k,6);
 const q=out(prog(u,1.7,1));c.save();c.beginPath();c.rect(-130,-175,600*q,330);c.clip();text(c,'DÉBUT',145,90,166,k,'Impact',590,'center');c.restore();
 line(c,[[-75,160],[370,160]],prog(u,2.6,1.1),C.orange,12);check(c,370,-105,prog(u,3.4,.8),C.orange,.9);
 text(c,'LE PREMIER TRAIT EXISTE.',0,330,46,k,'Impact',880,'center');
}
function again(c,u,k){
 for(let n=0;n<3;n++){const p=out(prog(u,n*.65,.85)),x=(n-1)*265;calendar(c,x,-25+(1-p)*80,225,260,n+1,p,n===2?C.orange:C.paper);}
 const p=out(prog(u,1.5,1.2));line(c,[[-270,165],[-270,235],[265,235],[265,165]],p,C.orange,6);arrow(c,265,165,265,115,prog(u,2.4,.5));
 c.save();c.globalAlpha=prog(u,2.5,.8);text(c,'RECOMMENCE.',0,-270,94,k,'Impact',880,'center');c.restore();
 const q=out(prog(u,3.5,1.4));line(c,[[-405,335],[-150,335],[-120,300],[-85,335],[405,335]],q,C.orange,8);
}
const DRAW=[waiting,idleObjects,mountain,choose,action,smallStep,minute,grounded,months,now,beginning,again];
async function drawScene(c,i,t,assets){const b=await base(c,i,t,assets);c.save();c.translate(540,b.y);const p=out(prog(b.u,0,.5));c.globalAlpha=p;c.translate(0,(1-p)*70);DRAW[i](c,b.u,b.ink);c.restore();}

export async function renderFrame(c,frameIndex,timeSeconds,assets,config){
 const t=clamp(timeSeconds,0,59.9999),i=Math.min(11,TIMES.findIndex((v,n)=>n>0&&v>t)-1);
 c.reset();c.setTransform(config.width/W,0,0,config.height/H,0,0);
 const u=t-TIMES[i];
 if(i>0&&u<.48){
  await drawScene(c,i-1,TIMES[i]-.001,assets);const p=smooth(u/.48),edge=mix(-180,1260,p);
  c.save();c.beginPath();c.moveTo(0,0);c.lineTo(edge+150,0);c.lineTo(edge-150,H);c.lineTo(0,H);c.closePath();c.clip();await drawScene(c,i,t,assets);c.restore();
  c.fillStyle=C.orange;c.beginPath();c.moveTo(edge+130,0);c.lineTo(edge+155,0);c.lineTo(edge-145,H);c.lineTo(edge-170,H);c.closePath();c.fill();
 }else await drawScene(c,i,t,assets);
 const fade=1-smooth(prog(t,59.65,.35));if(fade<1){c.globalAlpha=1-fade;rect(c,0,0,W,H,C.ink);c.globalAlpha=1;}
}
