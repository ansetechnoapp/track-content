type Ctx = CanvasRenderingContext2D;
const W=1920,H=1080;
const C={paper:'#f5f3ee',white:'#ffffff',ink:'#232321',soft:'#73746d',line:'#e6e4de',line2:'#d5d4ce',orange:'#d77b5c',orangeLight:'#e7a18b',olive:'#7f8c68',oliveLight:'#aebd90',red:'#d77969',green:'#8da178',blue:'#7fa6c6',bluePale:'#dce8ee',pink:'#c989a2',peach:'#efc1b2',terminal:'#20201e',terminal2:'#282825',terminalLine:'#393936',mono:'#d9d6cf'} as const;
const THEME={
  radius:[0,4,8,12,16,24,32,48],
  stroke:[1.5,2.25,3,4.5,6,9,12],
  type:[12,16,20,24,32,48,72,96],
  space:[4,8,12,16,24,32,48,64],
  opacity:[.12,.24,.36,.52,.72,1],
} as const;
const FONT={ui:'Segoe UI',display:'Georgia',code:'Consolas'} as const;
const SPACE={xs:THEME.space[0],sm:THEME.space[1],md:THEME.space[2],lg:THEME.space[3],xl:THEME.space[4],xxl:THEME.space[5],wide:THEME.space[6],full:THEME.space[7]} as const;
function nearestToken(value:number,scale:readonly number[]){return scale.reduce((best,current)=>Math.abs(current-value)<Math.abs(best-value)?current:best,scale[0]);}
function styleRadius(value:number){return Number.isInteger(value)?nearestToken(value,THEME.radius):value;}
function styleStroke(value:number){return Number.isInteger(value)&&value<=12?nearestToken(value,THEME.stroke):value;}
function styleType(value:number){return Number.isInteger(value)&&value<=100?nearestToken(value,THEME.type):value;}
const clamp=(n:number,a=0,b=1)=>Math.max(a,Math.min(b,n));
const smooth=(n:number)=>{const x=clamp(n);return x*x*(3-2*x);};
const easeOut=(n:number)=>{const x=clamp(n);return 1-Math.pow(1-x,3);};
const easeIn=(n:number)=>Math.pow(clamp(n),3);
const backOut=(n:number)=>{const x=clamp(n),s=1.70158;return 1+(s+1)*Math.pow(x-1,3)+s*Math.pow(x-1,2);};
const mix=(a:number,b:number,p:number)=>a+(b-a)*p;
const between=(t:number,a:number,b:number)=>smooth((t-a)/Math.max(.001,b-a));
function sampleCurve(t:number,keys:[number,number][]):number{
  const n=keys.length,segment=Math.max(0,Math.min(n-2,keys.findIndex(([x])=>t<=x)-1)),[x0,y0]=keys[segment],[x1,y1]=keys[segment+1],h=x1-x0,q=clamp((t-x0)/h),slopes=keys.slice(0,-1).map((k,i)=>(keys[i+1][1]-k[1])/(keys[i+1][0]-k[0]));
  const tangent=(i:number)=>i===0?slopes[0]:i===n-1?slopes[n-2]:slopes[i-1]*slopes[i]<=0?0:2*slopes[i-1]*slopes[i]/(slopes[i-1]+slopes[i]);
  const q2=q*q,q3=q2*q;return (2*q3-3*q2+1)*y0+(q3-2*q2+q)*h*tangent(segment)+(-2*q3+3*q2)*y1+(q3-q2)*h*tangent(segment+1);
}
function windowAlpha(t:number,a:number,b:number,fi=.14,fo=.16){return between(t,a,a+fi)*(1-between(t,b-fo,b));}
function rounded(c:Ctx,x:number,y:number,w:number,h:number,r:number,fill:string,stroke?:string,lw=1,shadow=false){
  c.beginPath();c.roundRect(x,y,w,h,styleRadius(r));
  if(shadow&&w>50&&h>30){c.shadowColor=`rgba(39,36,31,${THEME.opacity[0]})`;c.shadowBlur=Math.min(28,8+w*.012);c.shadowOffsetY=SPACE.xs;}
  c.fillStyle=fill;c.fill();c.shadowColor='transparent';c.shadowBlur=0;c.shadowOffsetY=0;
  if(stroke){c.lineWidth=styleStroke(lw);c.strokeStyle=stroke;c.stroke();}
  if(shadow&&w>100&&h>80){c.beginPath();c.roundRect(x+.8,y+.8,w-1.6,h-1.6,Math.max(1,styleRadius(r-1)));c.strokeStyle=`rgba(255,255,255,${THEME.opacity[4]})`;c.lineWidth=styleStroke(1);c.stroke();}
}
function textBaseline(c:Ctx,s:string,y:number,size:number){const m=c.measureText(s),a=m.actualBoundingBoxAscent||size*.74,d=m.actualBoundingBoxDescent||size*.26;return y+(a-d)/2;}
function txt(c:Ctx,s:string,x:number,y:number,size:number,font=FONT.ui,color=C.ink,align:CanvasTextAlign='center',weight='400',alpha=1){
  c.save();c.globalAlpha*=alpha;size=styleType(size);c.font=`${weight} ${size}px "${font}"`;c.textAlign=align;c.textBaseline='alphabetic';c.fillStyle=color;const m=c.measureText(s),anchor=align==='center'?x+((m.actualBoundingBoxLeft||0)-(m.actualBoundingBoxRight||0))/2:x;c.fillText(s,anchor,textBaseline(c,s,y,size));c.restore();
}
function textWidth(c:Ctx,s:string,size:number,font=FONT.ui,weight='400'){c.save();c.font=`${weight} ${styleType(size)}px "${font}"`;const v=c.measureText(s).width;c.restore();return v;}
function txtFit(c:Ctx,s:string,x:number,y:number,maxW:number,size:number,font=FONT.ui,color=C.ink,align:CanvasTextAlign='left',weight='400',alpha=1){
  const baseSize=styleType(size),measured=textWidth(c,s,baseSize,font,weight),actual=measured>maxW?baseSize*maxW/measured:baseSize;txt(c,s,x,y,actual,font,color,align,weight,alpha);return actual;
}
function tracked(c:Ctx,s:string,x:number,y:number,size:number,tracking:number,font=FONT.ui,color=C.soft,align:CanvasTextAlign='left',weight='500'){
  c.save();size=styleType(size);c.font=`${weight} ${size}px "${font}"`;const widths=Array.from(s,ch=>c.measureText(ch).width),full=widths.reduce((a,b)=>a+b,0)+Math.max(0,s.length-1)*tracking,m=c.measureText(s),optical=align==='center'?((m.actualBoundingBoxLeft||0)-(m.actualBoundingBoxRight||0))/2:0;let px=(align==='center'?x-full/2:align==='right'?x-full:x)+optical;c.textBaseline='alphabetic';c.fillStyle=color;const baseline=textBaseline(c,s,y,size);for(let i=0;i<s.length;i++){c.fillText(s[i],px,baseline);px+=widths[i]+tracking;}c.restore();return full;
}
function line(c:Ctx,x1:number,y1:number,x2:number,y2:number,color=C.line2,w=2){c.beginPath();c.moveTo(x1,y1);c.lineTo(x2,y2);c.strokeStyle=color;c.lineWidth=styleStroke(w);c.lineCap='round';c.stroke();}
function circle(c:Ctx,x:number,y:number,r:number,fill:string,stroke?:string,lw=1){c.beginPath();c.arc(x,y,r,0,Math.PI*2);c.fillStyle=fill;c.fill();if(stroke){c.lineWidth=styleStroke(lw);c.strokeStyle=stroke;c.stroke();}}
function shade(hex:string,factor:number){const n=parseInt(hex.slice(1),16),r=Math.min(255,Math.max(0,Math.round((n>>16)*factor))),g=Math.min(255,Math.max(0,Math.round(((n>>8)&255)*factor))),b=Math.min(255,Math.max(0,Math.round((n&255)*factor)));return `rgb(${r},${g},${b})`;}
function drawCheck(c:Ctx,x:number,y:number,s:number,color=C.white,w=3){c.beginPath();c.moveTo(x-s*.45,y);c.lineTo(x-s*.12,y+s*.34);c.lineTo(x+s*.48,y-s*.38);c.strokeStyle=color;c.lineWidth=styleStroke(w);c.lineCap='round';c.lineJoin='round';c.stroke();}
function drawArrowUp(c:Ctx,x:number,y:number,s:number,color=C.white,w=3){c.beginPath();c.moveTo(x,y+s*.38);c.lineTo(x,y-s*.38);c.moveTo(x-s*.3,y-s*.08);c.lineTo(x,y-s*.38);c.lineTo(x+s*.3,y-s*.08);c.strokeStyle=color;c.lineWidth=styleStroke(w);c.lineCap='round';c.lineJoin='round';c.stroke();}
function drawPlusMark(c:Ctx,x:number,y:number,s:number,color=C.ink,w=2){line(c,x-s/2,y,x+s/2,y,color,w);line(c,x,y-s/2,x,y+s/2,color,w);}
function drawPromptMark(c:Ctx,x:number,y:number,s:number,color=C.ink,w=2){line(c,x-s*.32,y-s*.48,x+s*.28,y,color,w);line(c,x+s*.28,y,x-s*.32,y+s*.48,color,w);}
function drawSearch(c:Ctx,x:number,y:number,r:number,color=C.soft,w=2.3){c.beginPath();c.arc(x,y,r*.62,0,Math.PI*2);c.strokeStyle=color;c.lineWidth=styleStroke(w);c.stroke();line(c,x+r*.42,y+r*.42,x+r*.95,y+r*.95,color,w);}
function drawPointer(c:Ctx,x:number,y:number,s=1,color=C.orange){c.save();c.translate(x,y);c.scale(s,s);c.beginPath();c.moveTo(0,0);c.lineTo(34,25);c.lineTo(19,28);c.lineTo(28,47);c.lineTo(21,51);c.lineTo(12,32);c.lineTo(4,43);c.closePath();c.fillStyle=color;c.strokeStyle=C.white;c.lineWidth=styleStroke(3);c.stroke();c.fill();c.restore();}
function drawBurst(c:Ctx,x:number,y:number,r:number,color=C.orange,w=8,alpha=1,phase=0){
  const angles=[-90,-63,-37,-11,16,43,69,96,123,151,178,205,231,258],lengths=[1,.76,.91,.69,1,.78,.94,.72,1,.74,.88,.68,.95,.78];
  c.save();c.globalAlpha*=alpha;c.strokeStyle=color;c.lineCap='round';c.lineWidth=styleStroke(w);
  for(let i=0;i<angles.length;i++){const a=(angles[i]+phase+Math.sin(phase*.04+i)*1.2)*Math.PI/180,ex=x+Math.cos(a)*r*lengths[i],ey=y+Math.sin(a)*r*lengths[i];c.beginPath();c.moveTo(x-Math.cos(a)*r*.05,y-Math.sin(a)*r*.05);c.quadraticCurveTo(x+Math.cos(a)*r*.43,y+Math.sin(a)*r*.43,ex,ey);c.stroke();}c.restore();
}
function drawBackdrop(c:Ctx,t:number,frame:number){
  if(t<1){c.fillStyle='#ffffff';c.fillRect(0,0,W,H);return;}
  const g=c.createRadialGradient(W*.5,H*.43,80,W*.5,H*.52,1250);g.addColorStop(0,'#faf9f6');g.addColorStop(.72,C.paper);g.addColorStop(1,'#f0eee8');c.fillStyle=g;c.fillRect(0,0,W,H);
  // Deterministic fine grain keeps the paper field alive while staying below the focal contrast.
  let seed=(frame*1664525+1013904223)>>>0;c.save();c.globalAlpha=.025;for(let i=0;i<2048;i++){seed=(seed*1664525+1013904223)>>>0;const x=seed%W;seed=(seed*1664525+1013904223)>>>0;const y=seed%H;c.fillStyle=(seed&1)?'#ffffff':'#807d72';c.fillRect(x,y,2,2);}c.restore();
}
function drawChromeDots(c:Ctx,x:number,y:number,r=6){[C.red,'#e3bd67',C.green].forEach((col,i)=>circle(c,x+i*r*3.6,y,r,col));}
function drawSurface(c:Ctx,x:number,y:number,w:number,h:number,r=16,fill=C.white){rounded(c,x,y,w,h,r,fill,`rgba(110,108,101,${THEME.opacity[0]})`,1,true);}
function drawAppGlyph(c:Ctx,x:number,y:number,k:number,kind:number){
  c.save();c.translate(x,y);if(kind===0){rounded(c,-k*.38,-k*.48,k*.76,k*.96,k*.1,'#5279a2');line(c,-k*.18,-k*.18,k*.18,-k*.18,C.white,k*.07);line(c,-k*.18,0,k*.18,0,C.white,k*.07);line(c,-k*.18,k*.18,k*.12,k*.18,C.white,k*.07);}
  else if(kind===1){rounded(c,-k*.42,-k*.38,k*.84,k*.76,k*.1,'#dc8a6a');c.fillStyle=C.white;c.beginPath();c.moveTo(-k*.23,k*.18);c.lineTo(k*.23,k*.18);c.lineTo(k*.02,-k*.2);c.closePath();c.fill();}
  else {rounded(c,-k*.42,-k*.38,k*.84,k*.76,k*.12,'#c27a94');circle(c,-k*.12,-k*.08,k*.12,'#f2d46f');rounded(c,k*.02,-k*.06,k*.24,k*.31,k*.06,'#82916c');}
  c.restore();
}
function drawPrompt(c:Ctx,t:number,alpha:number,compact=false){
  c.save();c.globalAlpha*=alpha;
  const open=between(t,1.0,1.18),settle=between(t,1.18,1.55);
  const collapse=between(t,2.95,3.4),baseW=t<1.18?mix(330,1300,open):mix(1300,1140,settle),baseH=t<1.18?mix(106,430,open):mix(430,265,settle),w=mix(baseW,110,collapse),h=mix(baseH,110,collapse),p=between(t,1.0,1.55),x=960-w/2,y=540-h/2,details=1-collapse;
  rounded(c,x,y,w,h,Math.min(32,h*.15),'#ffffff','#e6e3dc',2,true);
  if(collapse>0){c.save();c.globalAlpha*=between(t,3.0,3.18);rounded(c,x,y,w,h,Math.min(32,h*.15),C.orange);c.restore();}
  c.save();c.globalAlpha*=details;
  if(!compact){const tx=x+40,ty=y+mix(46,55,p),size=mix(114,38,p);txt(c,'hello',tx,ty,size,FONT.ui,C.ink,'left','400');if(t>1.08&&t<2.9&&Math.floor(t*2)%2===0){const tw=textWidth(c,'hello',size,FONT.ui);line(c,tx+tw+3,ty-size*.3,tx+tw+3,ty+size*.29,C.ink,1.4);}}
  if(p>.78){line(c,x,y+160,x+w,y+160,'#ecebe5',1.5);circle(c,x+34,y+199,12,'#9d9e97');line(c,x+26,y+199,x+42,y+199,C.white,1.4);line(c,x+34,y+191,x+34,y+207,C.white,1.4);tracked(c,'Fable 5.5',x+w-137,y+199,16,0,FONT.ui,C.soft,'center','500');c.beginPath();c.moveTo(x+w-73,y+197);c.lineTo(x+w-67,y+203);c.lineTo(x+w-61,y+197);c.strokeStyle=C.soft;c.lineWidth=styleStroke(1.5);c.stroke();}
  c.restore();
  const bs=mix(72,96,collapse),bx=mix(x+w-96,960-bs/2,collapse),by=mix(y+176,540-bs/2,collapse);
  if(p>.95||collapse>0){rounded(c,bx,by,bs,bs,11,C.orange);drawArrowUp(c,bx+bs/2,by+bs/2,mix(17,27,collapse),C.white,2.4);}
  c.restore();
}
function drawChart(c:Ctx,alpha:number,t:number){
  c.save();c.globalAlpha*=alpha;const handoff=between(t,11.10,11.44);c.translate(960,540);c.scale(1-.595*handoff,1-.4*handoff);c.translate(-960,-540);const x=540,y=240,w=840,h=600;drawSurface(c,x,y,w,h,20);
  rounded(c,x+40,y+35,152,12,6,'#d4d4ce');rounded(c,x+w-142,y+26,92,27,13,'#f5f4f0','#e8e7e2',1);
  const iconY=y+39,globeX=x+w-112,codeX=x+w-75;
  circle(c,globeX,iconY,7,'#fff','#72736c',1.3);c.beginPath();c.ellipse(globeX,iconY,3.2,7,0,0,Math.PI*2);c.strokeStyle='#72736c';c.lineWidth=styleStroke(1);c.stroke();line(c,globeX-6,iconY,globeX+6,iconY,'#72736c',1);
  line(c,codeX-7,iconY-4,codeX-3,iconY,'#72736c',1.2);line(c,codeX-3,iconY,codeX-7,iconY+4,'#72736c',1.2);
  line(c,codeX-1,iconY+4,codeX+2,iconY-4,'#72736c',1.2);
  line(c,codeX+5,iconY-4,codeX+9,iconY,'#72736c',1.2);line(c,codeX+9,iconY,codeX+5,iconY+4,'#72736c',1.2);
  const base=y+h-92,bx=x+112,barStep=133,barW=80,hs=[136,194,160,256,322],starts=[9.52,9.56,9.62,9.83,10.12];
  const axisAlpha=between(t,9.52,9.68);c.save();c.globalAlpha*=axisAlpha;line(c,x+44,base,x+w-46,base,'#e7e6e0',2);c.restore();
  const loading=1-between(t,9.48,9.72);
  if(loading>.001){c.save();c.globalAlpha*=loading*.82;rounded(c,x+40,y+236,670,36,16,'#d2d2cb');rounded(c,x+40,y+282,650,36,16,'#d2d2cb');rounded(c,x+40,y+354,450,36,16,'#d2d2cb');c.restore();}
  for(let i=0;i<5;i++){const p=easeOut((t-starts[i])/.54),h=hs[i]*p;rounded(c,bx+i*barStep,base-h,barW,h,9,i===4?C.orange:'#bfc1b8');}
  if(t>10.45){
    const xs=Array.from({length:5},(_,i)=>bx+i*barStep+barW/2),ys=[base-174,base-232,base-202,base-292,base-362],p=clamp((t-10.45)/.45),pts=xs.map((px,i)=>[px,ys[i]] as [number,number]);
    c.beginPath();c.moveTo(pts[0][0],pts[0][1]);for(let i=1;i<pts.length;i++){const progress=clamp(p*pts.length-i+1),[ax,ay]=pts[i-1],[px,py]=pts[i];c.lineTo(mix(ax,px,progress),mix(ay,py,progress));}c.strokeStyle='#444540';c.lineWidth=styleStroke(3);c.stroke();
    for(let i=0;i<pts.length;i++){const reveal=clamp(p*pts.length-i);if(reveal){c.save();c.globalAlpha*=reveal;const pulse=i===pts.length-1&&t>10.9?1+.08*Math.sin((t-10.9)*1.8):1;circle(c,pts[i][0],pts[i][1],10*reveal*pulse,'#fff','#444540',2.6*reveal);c.restore();}}
  }
  c.restore();
}
function drawSearchTransition(c:Ctx,alpha:number,t:number){
  c.save();c.globalAlpha*=alpha;const morph=between(t,13.10,13.42),baseW=mix(760,1050,between(t,12.36,12.62)),w=mix(baseW,136,morph),h=mix(82,136,morph),cy=mix(551,540,morph),x=960-w/2,y=cy-h/2;
  drawSurface(c,x,y,w,h,mix(41,68,morph),C.white);
  const textAlpha=1-between(t,13.1,13.38);if(textAlpha>.001){c.save();c.globalAlpha*=textAlpha;const query='how do octopuses dream?',count=Math.floor(clamp((t-12.72)/.4)*query.length),shown=query.slice(0,count),textX=x+82;drawSearch(c,x+44,cy,17);txtFit(c,shown,textX,cy,w-128,29,FONT.ui,C.ink,'left');if(t<13.38&&Math.floor(t*2)%2===0){const tw=textWidth(c,shown,29,FONT.ui);line(c,textX+tw,cy-21,textX+tw,cy+21,C.ink,1.7);}c.restore();}
  c.restore();
}
function drawApps(c:Ctx,alpha:number,t:number){
  c.save();c.globalAlpha*=alpha;const labels=['Docs','Slides','Design'],xs=[365,790,1215],y=359,w=340,h=360;
  for(let i=0;i<3;i++){const lag=[.1,0,.2][i],p=backOut((t-(11.16+lag))/.34),x=xs[i],yy=y+(1-p)*34+Math.sin(t*2+i*.7)*1.8; c.save();c.translate(x+w/2,yy+h/2);c.scale(.88+p*.12,.88+p*.12);drawSurface(c,-w/2,-h/2,w,h,18);drawAppGlyph(c,-w/2+58,-h/2+58,40,i);txt(c,labels[i],0,h/2-34,20,FONT.ui,'#61625c','center','500');
    if(i===0){rounded(c,-w/2+34,-h/2+116,208,13,6,'#393a37');for(let j=0;j<5;j++)rounded(c,-w/2+34,-h/2+151+j*30,210-j*24,8,4,j===2?'#dad9d4':'#c5c6bf');rounded(c,-w/2+36,h/2-94,118,28,14,'#f3f3ef');}
    if(i===1){for(let j=0;j<5;j++){const bh=52+(j%2)*28;rounded(c,-96+j*44,42-bh,26,bh,4,j===4?C.orange:'#c2c4bb');}line(c,-115,64,116,64,'#e7e6e1',1);}
    if(i===2){circle(c,-54,-18,44,'#c76f91');rounded(c,4,-53,72,84,12,'#8e9a73');c.beginPath();c.moveTo(-14,32);c.lineTo(13,-13);c.lineTo(39,32);c.closePath();c.fillStyle='#e0ad5f';c.fill();}
    c.restore();}
  c.restore();
}
function drawNetworkGlyph(c:Ctx,kind:number,x:number,y:number,size:number){
  const ink='#3f413c',w=size*.045;
  c.save();c.translate(x,y);c.strokeStyle=ink;c.lineWidth=w;c.lineCap='round';c.lineJoin='round';
  if(kind===0){c.beginPath();c.roundRect(-size*.28,-size*.2,size*.56,size*.4,size*.035);c.stroke();line(c,-size*.27,-size*.17,0,size*.015,ink,w);line(c,0,size*.015,size*.27,-size*.17,ink,w);}
  else if(kind===1){c.beginPath();c.roundRect(-size*.26,-size*.25,size*.52,size*.5,size*.05);c.stroke();line(c,-size*.25,-size*.07,size*.25,-size*.07,ink,w);line(c,-size*.13,-size*.31,-size*.13,-size*.18,ink,w);line(c,size*.13,-size*.31,size*.13,-size*.18,ink,w);}
  else if(kind===2){c.beginPath();c.ellipse(0,-size*.18,size*.26,size*.11,0,0,Math.PI*2);c.stroke();line(c,-size*.26,-size*.18,-size*.26,size*.18,ink,w);line(c,size*.26,-size*.18,size*.26,size*.18,ink,w);c.beginPath();c.ellipse(0,size*.18,size*.26,size*.11,0,0,Math.PI);c.stroke();c.beginPath();c.ellipse(0,0,size*.26,size*.11,0,Math.PI,Math.PI*2);c.stroke();}
  else if(kind===3){line(c,-size*.2,size*.25,-size*.2,-size*.12,ink,w);line(c,-size*.2,-size*.12,size*.2,-size*.12,ink,w);line(c,size*.2,-size*.12,size*.2,-size*.28,ink,w);circle(c,-size*.2,size*.25,size*.07,C.white,ink,w);circle(c,-size*.2,-size*.12,size*.07,C.white,ink,w);circle(c,size*.2,-size*.28,size*.07,C.white,ink,w);}
  else if(kind===4){c.beginPath();c.moveTo(-size*.29,-size*.2);c.lineTo(-size*.04,-size*.2);c.lineTo(size*.04,-size*.1);c.lineTo(size*.29,-size*.1);c.lineTo(size*.29,size*.24);c.lineTo(-size*.29,size*.24);c.closePath();c.stroke();}
  else if(kind===5){c.beginPath();c.roundRect(-size*.27,-size*.22,size*.54,size*.39,size*.07);c.stroke();c.beginPath();c.moveTo(-size*.12,size*.17);c.lineTo(-size*.22,size*.3);c.lineTo(size*.02,size*.17);c.stroke();}
  else if(kind===6){c.beginPath();c.moveTo(0,-size*.3);c.lineTo(size*.23,-size*.2);c.lineTo(size*.2,size*.09);c.quadraticCurveTo(size*.12,size*.27,0,size*.33);c.quadraticCurveTo(-size*.12,size*.27,-size*.2,size*.09);c.lineTo(-size*.23,-size*.2);c.closePath();c.stroke();c.beginPath();c.moveTo(-size*.1,size*.01);c.lineTo(-size*.02,size*.1);c.lineTo(size*.12,-size*.08);c.stroke();}
  else {line(c,-size*.13,-size*.3,-size*.13,-size*.12,ink,w);line(c,size*.13,-size*.3,size*.13,-size*.12,ink,w);c.beginPath();c.moveTo(-size*.13,-size*.12);c.lineTo(-size*.28,size*.18);c.quadraticCurveTo(0,size*.33,size*.28,size*.18);c.lineTo(size*.13,-size*.12);c.stroke();line(c,-size*.2,size*.08,size*.2,size*.08,ink,w);}
  c.restore();
}
function drawNetwork(c:Ctx,x:number,y:number,scale:number,alpha:number,t:number,mini=false){
  c.save();c.globalAlpha*=alpha;c.translate(x,y);c.scale(scale,scale);const n=8,r=mini?190:285,card=mini?82:78;
  const primaryColors=['#c5d7e5','#d4dfc3','#c989a2','#dfcbb3','#d2cce1','#bcd4d6','#d77969','#dedbd2'];
  const miniColors=['#e4e0d9','#c5dcd8','#d2cde1','#ead5b3','#c6d8e7','#e9c2c8','#d2ddc5','#e1c8df'];
  const start=mini?36.08:13.18,duration=mini?1.05:.7,reveal=clamp((t-start)/duration)*n,collapse=mini?0:(t<14.2?.48*between(t,14.1,14.2):.48+.52*between(t,14.2,14.25));
  for(let i=0;i<n;i++){const progress=clamp(reveal-i);if(progress===0)continue;const a=-Math.PI/2+i*Math.PI*2/n,rr=mix(r,0,collapse)*easeOut(progress)+Math.sin(t*1.3+i)*4*progress*(1-collapse),nx=Math.cos(a)*rr,ny=Math.sin(a)*rr;line(c,0,0,nx,ny,'#d0d0c9',2.8*progress*(1-collapse));const bob=Math.sin(t*1.7+i)*3*progress,size=card*easeOut(progress)*(1-collapse);
    if(mini){circle(c,nx,ny+bob,size/2,miniColors[i],'rgba(110,108,101,.10)',1.2);drawNetworkGlyph(c,i,nx,ny+bob,size*.66);}
    else {rounded(c,nx-size/2,ny-size/2+bob,size,size,12*progress,C.white,'#ebe9e3',1.3*progress,true);circle(c,nx,ny+bob-size*.12,size*.12,primaryColors[i]);line(c,nx-size*.2,ny+bob+size*.19,nx+size*.2,ny+bob+size*.19,'#a5a69f',2.5*progress);}
  }
  const hub=mini?1:1-between(t,14.04,14.14);circle(c,0,0,mini?62:68*hub,'#fff','#ece9e2',1);
  if(mini)drawBurst(c,0,0,37,C.orange,6,1,Math.sin(t)*2);
  else {const inherited=c.globalAlpha,globeFade=between(t,14.04,14.1),dotProgress=between(t,14.12,14.2);c.globalAlpha=inherited*(1-globeFade);c.beginPath();c.arc(0,0,22,0,Math.PI*2);c.strokeStyle='#353631';c.lineWidth=styleStroke(3);c.stroke();c.beginPath();c.ellipse(0,0,10,22,0,0,Math.PI*2);c.stroke();line(c,-20,0,20,0,'#353631',2.6);c.globalAlpha=inherited;circle(c,0,0,mix(3,20,dotProgress),C.orange,undefined,0);}
  c.restore();
}
function drawWave(c:Ctx,alpha:number,t:number){
  c.save();c.globalAlpha*=alpha;const x=960,y=540,envelope=[.62,.82,1,.82,.62];
  // The reference has a broad, center-heavy five-bar waveform rather than five equal columns.
  const bloom=between(t,14.42,14.78);
  for(let i=0;i<5;i++){const pulse=30+Math.abs(Math.sin(t*7.2+(i-2)*.58))*165,h=pulse*envelope[i]*bloom,xx=x+(i-2)*72;rounded(c,xx-20,y-h/2,40,h,20,C.orange);}
  c.restore();
}
function drawPhone(c:Ctx,alpha:number,t:number){
  c.save();c.globalAlpha*=alpha;const morph=between(t,17.1,17.4),toTerminal=between(t,17.58,17.84),w=mix(276,mix(900,960,toTerminal),morph),h=mix(524,mix(460,506,toTerminal),morph),r=mix(44,18,morph),bezel=1-between(t,17.02,17.16),frame=14*bezel;
  c.translate(960,540);const breathe=mix(1.4,1,morph)+Math.sin(t*2.4)*.004;c.scale(breathe,breathe);
  if(bezel>.001){c.save();c.globalAlpha*=bezel;drawSurface(c,-w/2,-h/2,w,h,r,'#262624');c.restore();}
  rounded(c,-w/2+frame,-h/2+frame,w-frame*2,h-frame*2,Math.max(12,r-frame*.7),C.white,'#e0ded8',Math.max(1,bezel*1.2),true);
  const phoneDetail=bezel;
  if(phoneDetail>.001){c.save();c.globalAlpha*=phoneDetail;rounded(c,-43,-231,86,12,7,'#3c3c39');rounded(c,-44,220,88,6,3,'#cbcbc5');c.restore();}
  const markFade=1-between(t,17.42,17.66),markSize=mix(94,20,morph);if(markFade>.001){rounded(c,-markSize/2,-markSize/2,markSize,markSize,mix(20,6,morph),C.orange);drawBurst(c,0,9*morph,mix(33,6,morph),'#fff8f1',mix(4.5,1.5,morph),markFade);}
  const chrome=between(t,17.34,17.52)*(1-between(t,17.68,17.82));if(chrome>.001){c.save();c.globalAlpha*=chrome;drawChromeDots(c,-w/2+31,-h/2+22,4);c.restore();}
  const loader=between(t,17.36,17.5)*(1-between(t,17.62,17.78));if(loader>.001){c.save();c.globalAlpha*=loader;for(let i=0;i<3;i++){const pulse=.5+.5*Math.sin(t*10-i*.9);circle(c,(i-1)*15,0,3+2*pulse,`rgba(215,123,92,${.18+.28*pulse})`);}c.restore();}
  c.restore();
}
function drawTerminal(c:Ctx,alpha:number,t:number,showTasks=false,exit=0){
  c.save();c.globalAlpha*=alpha;c.translate(960,540);c.scale(1-.3*exit,1-.3*exit);c.translate(-960,-540);const x=480,y=286,w=960,h=506;drawSurface(c,x,y,w,h,18,C.terminal);rounded(c,x+1,y+1,w-2,70,17,'#262624');drawChromeDots(c,x+SPACE.xxl,y+SPACE.xl,7);
  drawBurst(c,x+86,y+39,15,C.orange,3.2,1,Math.sin(t*2));txt(c,'Claude Code v2.1.289',x+126,y+36,23,FONT.code,'#ece9e2','left','600');txt(c,'Fable 5.5  ·  ~/acme/checkout',x+126,y+58,19,FONT.code,'#a6a49e','left');line(c,x+30,y+88,x+w-30,y+88,C.terminalLine,1.5);
  if(!showTasks){const typed='Fix the flaky checkout test',size=24,count=Math.floor(clamp((t-18.05)/.88)*typed.length),prompt=typed.slice(0,count);drawPromptMark(c,x+51,y+132,15,C.orange,2.4);txt(c,prompt,x+68,y+132,size,FONT.code,C.mono,'left');if(t<19.25&&Math.floor(t*3)%2===0)rounded(c,x+68+textWidth(c,prompt,size,FONT.code),y+115,9,34,1,C.orange);
    if(t>19.45){circle(c,x+49,y+178,5,C.orange);txt(c,'Cogitating…  (Esc to interrupt)',x+66,y+178,18,FONT.code,'#b9907e','left');}
    if(t>19.96){rounded(c,x+46,y+199,w-92,116,5,'#2c2e2a');const p=between(t,19.96,20.55);rounded(c,x+57,y+210,w-114,27,3,`rgba(215,121,105,${THEME.opacity[1]})`);line(c,x+70,y+224,x+80,y+224,'#e0a091',2);txt(c,'await sleep(2000)',x+88,y+224,19,FONT.code,'#e0a091','left');rounded(c,x+57,y+243,(w-114)*p,28,3,'rgba(139,166,119,.25)');drawPlusMark(c,x+75,y+257,10,'#c5d6ad',2);txt(c,'await order.settled()',x+88,y+257,19,FONT.code,'#c5d6ad','left');drawPlusMark(c,x+75,y+291,10,'#c5d6ad',2);txt(c,'expect(order.total).toBe(42)',x+88,y+291,19,FONT.code,'#c5d6ad','left');}
    if(t>20.62){const result='45 passed',size=19,rx=x+50,ry=y+353;txt(c,result,rx,ry,size,FONT.code,'#a9b89b','left');if(Math.floor(t*2)%2===0)rounded(c,rx+textWidth(c,result,size,FONT.code)+5,ry-10,8,20,1,C.orange);}
  } else {
    txt(c,'Tasks',x+58,y+131,19,FONT.code,'#aba9a2','left');const labels=['Reproduce the flake','Fix the race in checkout','Run the suite'];
    for(let i=0;i<3;i++){const yy=y+184+i*57,checked=clamp((t-(21.38+i*.2))/.12)>0;rounded(c,x+54,yy-12,18,18,4,checked?C.olive:C.terminal,'#85857e',1);if(checked)drawCheck(c,x+63,yy-3,11,C.white,1.7);txt(c,labels[i],x+88,yy-3,19,FONT.code,'#d7d4cd','left',checked?'400':'400');if(checked)line(c,x+88,yy+7,x+88+textWidth(c,labels[i],19,FONT.code),yy+7,'#88867f',1);}
  }
  c.restore();
}
function drawPixelOcto(c:Ctx,x:number,y:number,s=1,alpha=1){
  c.save();c.globalAlpha*=alpha;c.translate(x,y);c.scale(s,s);c.translate(0,-12);const a=C.orange;
  // Match the source sprite's tall head, shallow side arms, and short feet.
  // Use hard pixel edges; rounded corners made the previous redraw feel like UI glyphs.
  const block=(bx:number,by:number,bw:number,bh:number,color=a)=>{c.fillStyle=color;c.fillRect(bx,by,bw,bh);};
  block(-50,-40,100,80);block(-75,-24,25,22);block(50,-24,25,22);block(-48,-40,96,3,'#e58c70');
  for(let i=0;i<4;i++)block(-40+i*24,39,16,23+(i%2)*3);
  block(-34,-21,12,14,'#24221f');block(22,-21,12,14,'#24221f');
  c.restore();
}
function drawIsoOcto(c:Ctx,x:number,y:number,s=1,shadow=true,rotation=0,time=0,yaw=0,pitchOffset=0,faceScale=1){
  c.save();c.translate(x,y);c.rotate(rotation);c.scale(s*1.08,s);
  if(shadow){c.save();c.filter='blur(24px)';c.beginPath();c.ellipse(0,120,128,22,0,0,Math.PI*2);c.fillStyle='rgba(50,43,37,.17)';c.fill();c.filter='blur(6px)';c.beginPath();c.ellipse(0,116,82,11,0,0,Math.PI*2);c.fillStyle='rgba(50,43,37,.10)';c.fill();c.restore();}
  const cy=Math.cos(yaw),sy=Math.sin(yaw),pitch=.34+pitchOffset;
  const project=(X:number,Y:number,Z:number):[number,number]=>[100*(X*cy+Z*sy),-106*Y*Math.cos(pitch)+106*(Z*cy-X*sy)*Math.sin(pitch)];
  const poly=(pts:[number,number,number][],fill:string,stroke='rgba(93,58,46,.10)')=>{
    const q=pts.map(p=>project(p[0],p[1],p[2]));c.beginPath();
    q.forEach(([px,py],i)=>{
      const [ax,ay]=q[(i+q.length-1)%q.length],[bx,by]=q[(i+1)%q.length],vx=ax-px,vy=ay-py,wx=bx-px,wy=by-py;
      const al=Math.hypot(vx,vy),bl=Math.hypot(wx,wy),r=Math.min(7,al*.2,bl*.2),sx=px+vx/al*r,sy0=py+vy/al*r,ex=px+wx/bl*r,ey=py+wy/bl*r;
      if(i===0)c.moveTo(sx,sy0);else c.lineTo(sx,sy0);c.quadraticCurveTo(px,py,ex,ey);
    });
    c.closePath();const xs=q.map(v=>v[0]),ys=q.map(v=>v[1]),minX=Math.min(...xs),maxX=Math.max(...xs),minY=Math.min(...ys),maxY=Math.max(...ys),g=c.createLinearGradient((minX+maxX)/2,minY,(minX+maxX)/2,maxY);g.addColorStop(0,shade(fill,1.12));g.addColorStop(.44,fill);g.addColorStop(1,shade(fill,.88));c.fillStyle=g;c.fill();if(stroke){c.strokeStyle=stroke;c.lineWidth=styleStroke(1.5);c.stroke();}
  };
  const box=(cx:number,cy0:number,cz:number,hx:number,hy:number,hz:number,front:string,side:string,top:string)=>{
    const frontVisible=Math.cos(yaw)*Math.cos(pitch)>0,sideLeft=Math.sin(yaw)*Math.cos(pitch)>0;
    const frontZ=frontVisible?cz+hz:cz-hz,frontCol=frontVisible?front:(front==='#d98265'?'#bd684f':'#bd684f');
    if(Math.abs(Math.sin(yaw))>.035){const X=sideLeft?cx-hx:cx+hx,far=sideLeft?X-hz*0:X;void far;const z0=cz-hz,z1=cz+hz;
      poly([[X,cy0+hy,z0],[X,cy0+hy,z1],[X,cy0-hy,z1],[X,cy0-hy,z0]],side);}
    poly([[cx-hx,cy0+hy,frontZ],[cx+hx,cy0+hy,frontZ],[cx+hx,cy0-hy,frontZ],[cx-hx,cy0-hy,frontZ]],frontCol);
    poly([[cx-hx,cy0+hy,cz-hz],[cx-hx,cy0+hy,cz+hz],[cx+hx,cy0+hy,cz+hz],[cx+hx,cy0+hy,cz-hz]],top);
  };
  // Straight cuboid feet match the source mascot's pixel-block silhouette.
  // Four feet sit on each side of the body; yaw determines which set is visible.
  const legs=Array.from({length:8},(_,i)=>{
    const row=i<4?1:-1,slot=i%4,cx=[-.51,-.17,.17,.51][slot],cz=row*.34;
    return {cx,cz,depth:cz*cy-cx*sy};
  }).sort((a,b)=>a.depth-b.depth);
  const drawLeg=(leg:typeof legs[number])=>box(leg.cx,-.75,leg.cz,.105,.23,.14,'#d77b5c','#bd684f','#d98265');
  for(const leg of legs)if(leg.depth<-.015)drawLeg(leg);
  // Side tabs and the cube mantle turn in 3D, so the rear view has no accidental face.
  box(-.82,.02,0,.18,.25,.15,'#cc7053','#ad5e48','#df886a');
  box(.82,.02,0,.18,.25,.15,'#d77b5c','#b9634b','#e08a6d');
  const frontVisible=Math.cos(yaw)*Math.cos(pitch)>0;
  box(0,.06,0,.72,.58,.24,'#d77b5c','#bd684f','#df886a');
  for(const leg of legs)if(leg.depth>=-.015)drawLeg(leg);
  if(frontVisible){for(const ex of [-.29,.29]){const eye=[[-.052*faceScale,.115*faceScale,.255],[.052*faceScale,.115*faceScale,.255],[.052*faceScale,-.025*faceScale,.255],[-.052*faceScale,-.025*faceScale,.255]] as [number,number,number][],center=ex*faceScale;const pts=eye.map(([px,py,pz])=>project(px+center,py,pz));c.beginPath();pts.forEach(([px,py],i)=>i?c.lineTo(px,py):c.moveTo(px,py));c.closePath();c.fillStyle='#25221f';c.fill();}}
  c.restore();
}
function drawBrowser(c:Ctx,alpha:number,t:number){
  c.save();c.globalAlpha*=alpha;c.translate(960,540);c.scale(1.08,1.08);c.translate(-960,-540);const x=430,y=222,w=1060,h=636;drawSurface(c,x,y,w,h,19);line(c,x,y+54,x+w,y+54,'#eae9e3',2);drawChromeDots(c,x+28,y+27,5);rounded(c,x+142,y+18,330,17,9,'#f2f1ed');circle(c,x+w-48,y+27,8,'#f1f0eb');
  const side=x+w-260;line(c,side,y+54,side,y+h,'#e8e7e1',1.5);
  const title=between(t,27.86,28.04);if(title){c.save();c.globalAlpha*=title;rounded(c,x+64,y+118,250,18,9,'#3b3c39');c.restore();}
  for(let i=0;i<3;i++){const reveal=between(t,27.94+i*.035,28.10+i*.035);if(reveal){c.save();c.globalAlpha*=reveal;rounded(c,x+64,y+160+i*28,220-i*35,9,5,'#c6c7c0');c.restore();}}
  const media=between(t,27.98,28.22);if(media){c.save();c.globalAlpha*=media;rounded(c,x+360,y+106,365,360,16,'#f1f0e9');const image=between(t,28.04,28.22);if(image){c.save();c.globalAlpha*=image;circle(c,x+542,y+286,61,'#b9d3cf');c.restore();}const caption=between(t,28.16,28.32);if(caption){c.save();c.globalAlpha*=caption;rounded(c,x+382,y+492,300,14,7,'#f5f4ef');c.restore();}c.restore();}
  const button=between(t,28.16,28.38);if(button){c.save();c.globalAlpha*=button;rounded(c,x+65,y+h-118,224,56,28,'#fff','#242321',2);rounded(c,x+108,y+h-98,92,11,5,'#242321');c.restore();}
  const sideReveal=between(t,27.98,28.2);if(sideReveal){c.save();c.globalAlpha*=sideReveal;drawBurst(c,side+50,y+91,9,C.orange,2.2);txt(c,'Claude',side+74,y+91,20,FONT.display,C.ink,'left');for(let i=0;i<4;i++)rounded(c,side+34,y+138+i*30,171-i*18,8,4,i===1?'#d99b86':'#c5c7bf');c.restore();}
  const p=between(t,27.8,28.5),pointerX=mix(930,720,p),pointerY=mix(540,710,p);if(t>=27.72){c.save();const selection=between(t,28.12,28.42);if(selection){c.save();c.globalAlpha*=selection;c.strokeStyle='rgba(219,147,125,.86)';c.lineWidth=styleStroke(2.4);c.strokeRect(x+34,y+75,side-x-58,h-104);c.restore();}drawPointer(c,pointerX,pointerY,2.05);const tag=1-between(t,29.06,29.26),tagScale=mix(1,.69,p),tagW=320*tagScale,tagH=96*tagScale;if(tag){c.save();c.globalAlpha*=tag;rounded(c,pointerX+50,pointerY+60,tagW,tagH,24*tagScale,C.orange);txt(c,'Claude',pointerX+50+tagW/2,pointerY+60+tagH/2,mix(48,42,p),FONT.ui,C.white,'center','600');c.restore();}const click=between(t,28.9,29.02)*(1-between(t,29.02,29.28));if(click){const ripple=between(t,28.9,29.02);c.beginPath();c.arc(pointerX+14,pointerY+20,20+24*ripple,0,Math.PI*2);c.strokeStyle=`rgba(215,123,92,${.38*(1-ripple)})`;c.lineWidth=styleStroke(2);c.stroke();}c.restore();}
  c.restore();
}
function drawSpreadsheet(c:Ctx,alpha:number,t:number){
  c.save();c.globalAlpha*=alpha;const x=360,y=205,w=1200,h=670;drawSurface(c,x,y,w,h,16);line(c,x,y+56,x+w,y+56,'#e9e8e2',1.5);['#69745b','#6e7764','#7a8172','#a8aaa0','#c2c3bc'].forEach((col,i)=>rounded(c,x+72+i*112,y+22,78,12,6,col));const side=x+w-300;line(c,side,y+56,side,y+h,'#e8e7e1',1.5);
  line(c,x+26,y+94,x+w-26,y+94,'#eeede8',1);rounded(c,x+34,y+67,38,25,5,'#f8f7f3','#e8e6e0',1);txt(c,'fx',x+53,y+80,15,FONT.ui,'#777871','center','500');rounded(c,x+80,y+67,390,25,5,'#fbfaf7','#e8e6e0',1);const formula=between(t,29.64,29.82);if(formula){c.save();c.globalAlpha*=formula;txt(c,'=SUM(E2:E6)',x+94,y+80,14,FONT.code,'#5f6059','left','400');c.restore();}
  const cols=['Region','Q1','Q2','Q3','Q4'],letters=['A','B','C','D','E'],cw=[254,135,135,135,135],start=x+SPACE.xl,top=y+126;let xx=start;
  const headings=between(t,29.56,29.82);let lx=start;letters.forEach((v,i)=>{if(headings){c.save();c.globalAlpha*=headings;txt(c,v,lx+cw[i]/2,top-30,13,FONT.ui,'#9b9c95','center','400');c.restore();}lx+=cw[i];});
  cols.forEach((v,i)=>{if(headings){c.save();c.globalAlpha*=headings;txt(c,v,i===0?xx:xx+cw[i]/2,top,16,FONT.ui,'#74756f',i===0?'left':'center','600');c.restore();}xx+=cw[i];});
  const rows=[['North','1,204','1,318','1,402','1,566'],['South','860','912','1,004','1,090'],['East','1,031','971','1,148','1,236'],['West','742','805','881','953'],['Online','2,410','2,655','2,980','3,312'],['Total','6,247','6,661','7,415','8,157']];
  rows.forEach((row,r)=>{const yy=top+50+r*55;line(c,start-8,yy+20,side-28,yy+20,r===5?'#d9dbd1':'#eeede8',1);let xp=start;row.forEach((v,i)=>{const reveal=between(t,29.72+r*.12+i*.025,29.80+r*.12+i*.025);if(reveal){c.save();c.globalAlpha*=reveal;if(i===0)txt(c,String(r+1),start-13,yy,13,FONT.ui,'#a1a29b','right','400');txt(c,v,i===0?xp:xp+cw[i]-14,yy,i===0?16:15,FONT.ui,r===5?C.ink:'#50514b',i===0?'left':'right',r===5?'600':'400');c.restore();}xp+=cw[i];});});
  drawBurst(c,side+42,y+82,9,C.orange,2);txt(c,'Claude',side+63,y+82,19,FONT.display,C.ink,'left');for(let i=0;i<4;i++)rounded(c,side+SPACE.xl,y+125+i*28,170-i*21,8,4,'#c1c3bb');
  const heights=[33,48,61,88],base=y+h-74,p=between(t,30.35,30.95);for(let i=0;i<4;i++)rounded(c,side+42+i*37,base-heights[i]*p,23,heights[i]*p,5,C.olive);
  // Selection box follows the data entry and its cursor breathes during the spreadsheet hold.
  const pulse=.5+.5*Math.sin(t*4),travel=between(t,29.92,30.78),col=1+Math.round(travel*3),row=Math.round(travel*3);c.strokeStyle=`rgba(113,128,91,${.35+pulse*.35})`;c.lineWidth=styleStroke(2);c.strokeRect(start+cw[0]+(col-1)*cw[1],top+47+row*55,122,43);
  c.restore();
}
function drawSlides(c:Ctx,alpha:number,t:number){
  c.save();c.globalAlpha*=alpha;const exitScale=mix(1,.62,between(t,32.08,32.32));c.translate(960,540);c.scale(exitScale,exitScale);c.translate(-960,-540);const x=430,y=245,w=1060,h=590;drawSurface(c,x,y,w,h,16);c.save();c.globalAlpha*=1-between(t,32.08,32.26);line(c,x+144,y,x+144,y+h,'#e7e6e0',1.5);
  const active=t<31.98?1:2;for(let i=0;i<3;i++){const yy=y+55+i*104,selected=i===active;rounded(c,x+23,yy,99,76,8,selected?'#fff':'#f5f4ef',selected?C.orange:'#dfded8',2);if(i===0){rounded(c,x+36,yy+14,40,7,3,C.orange);for(let j=0;j<3;j++)rounded(c,x+36,yy+30+j*9,68-j*10,4,2,'#c5c6bf');}else if(i===1){rounded(c,x+37,yy+19,64,7,3,'#444541');rounded(c,x+39,yy+36,54,4,2,'#d3d2cc');}else{circle(c,x+56,yy+40,15,C.blue);circle(c,x+81,yy+40,10,C.olive);}}
  const sx=x+180,sy=y+188,sw=612,sh=344;rounded(c,sx,sy,sw,sh,5,'#fcfbf8','#e6e4de',1);const reveal=between(t,31.55,31.82),change=between(t,31.96,32.08),p=reveal*(1-change),holdPulse=1+.012*Math.sin((t-31.82)*Math.PI*1.4),size=224*p*holdPulse,signWidth=84*p*holdPulse,gap=6*p,groupX=sx+58;if(p>0){c.save();c.globalAlpha*=1-change;drawPlusMark(c,groupX+signWidth/2,sy+126,82*p*holdPulse,C.orange,7*p);txt(c,'31%',groupX+signWidth+gap,sy+126,size,FONT.display,C.orange,'left','400');rounded(c,sx+58,sy+236,245*p,12,6,'#c4c5bd');rounded(c,sx+58,sy+268,165*p,10,5,'#d5d5cf');c.restore();}
  if(change>0){c.save();c.globalAlpha*=change;const pulse=1+.008*Math.sin((t-32.08)*Math.PI*3);rounded(c,sx+14,sy+5,160,sh-10,15,C.blue);circle(c,sx+96,sy+sh/2,64*pulse,C.white);rounded(c,sx+300,sy+80,164,26,7,'#3b3c39');rounded(c,sx+300,sy+138,174,13,6,'#c6c7c0');rounded(c,sx+300,sy+169,139,13,6,'#c6c7c0');rounded(c,sx+300,sy+200,114,13,6,'#c6c7c0');c.restore();}
  const sweep=between(t,31.82,31.96),focus=.5+.5*Math.sin((t-31.82)*2.4);if(sweep>0)rounded(c,sx+112+sweep*170,sy+377,54,3,2,`rgba(215,123,92,${.12+focus*.16})`);
  const side=x+w-268;line(c,side,y,side,y+h,'#e8e7e1',1.5);drawBurst(c,side+42,y+74,9,C.orange,2);txt(c,'Claude',side+63,y+74,19,FONT.display,C.ink,'left');for(let i=0;i<4;i++)rounded(c,side+32,y+119+i*28,177-i*30,8,4,'#c1c3bb');
  c.restore();c.restore();
}
function drawChat(c:Ctx,alpha:number,t:number){
  c.save();c.globalAlpha*=alpha;const intro=between(t,32.42,32.8);c.translate(960,540);c.scale(mix(.72,1,intro),mix(.72,1,intro));c.translate(-960,-540);const x=480,y=300,w=960,h=480;drawSurface(c,x,y,w,h,22);c.save();c.globalAlpha*=between(t,32.68,32.82);
  // Maya's avatar and timestamp share one header row, matching the source layout.
  circle(c,562,390,31,'#c9cbd2');circle(c,562,381,8,'#f5f3ee');c.beginPath();c.ellipse(562,402,15,9,0,Math.PI,Math.PI*2);c.fillStyle='#f5f3ee';c.fill();
  txt(c,'Maya',620,372,28,FONT.ui,C.ink,'left','600');txt(c,'6:41',705,372,18,FONT.ui,'#85867f','left');
  const prompt='@Claude can you fix the flaky checkout test?',n=Math.floor(clamp((t-32.68)/.8)*prompt.length),shown=prompt.slice(0,n),mention='@Claude',mentionW=textWidth(c,mention,27,FONT.ui,'500')+14;
  if(n){const visibleMention=shown.startsWith(mention),visibleRest=visibleMention?shown.slice(mention.length):'';if(visibleMention){rounded(c,616,401,mentionW,38,8,'#e5edf2');txt(c,mention,623,421,27,FONT.ui,'#557a9d','left','500');}if(visibleRest)txt(c,visibleRest,616+mentionW,421,27,FONT.ui,C.ink,'left','400');else if(!visibleMention)txt(c,shown,616,421,27,FONT.ui,C.ink,'left','400');}
  if(t>33.48){rounded(c,528,492,68,68,17,C.orange);drawBurst(c,562,526,24,'#fff8f1',5);txt(c,'Claude',620,510,26,FONT.ui,C.ink,'left','600');rounded(c,736,494,48,22,6,'#f0efeb');txt(c,'APP',760,505,12,FONT.ui,'#777871','center','600');txt(c,'On it.',620,555,27,FONT.ui,C.ink,'left','400');}
  const tasks=['Reproduced the flake','Fixed race in checkout'];for(let i=0;i<tasks.length;i++){const start=33.55+i*.12,p=between(t,start,start+.1);if(p>0){c.save();c.globalAlpha*=p;circle(c,628,598+i*43,13,C.olive);drawCheck(c,628,598+i*43,14,C.white,2.2);txt(c,tasks[i],660,598+i*43,19,FONT.ui,'#65665f','left','400');c.restore();}}
  if(t>33.86){for(let i=0;i<3;i++){const pulse=.5+.5*Math.sin(t*7-i*.9),r=3+pulse*1.5;c.save();c.globalAlpha*=.45+pulse*.55;circle(c,1330+i*18,740,r,i===0?C.orange:i===1?'#e3b59f':'#deddd6');c.restore();}}
  c.restore();c.restore();
}
function drawJson(c:Ctx,alpha:number,t:number){
  c.save();c.globalAlpha*=alpha;const closing=between(t,35.56,35.92);c.translate(960,540);c.scale(1.15*(1-.94*closing),1.15*(1-.94*closing));c.translate(-960,-540);const x=630,y=360;txt(c,'{',x,y+176,335,FONT.display,C.ink);txt(c,'}',x+660,y+176,335,FONT.display,C.ink);
  const rows=[['POST /v1/messages','#a4a39c'],['model: "claude-fable-5-5"','#c97760'],['max_tokens: 1024','#6e7f91'],['messages: [{role:"user", content:"hello"}]','#8d9d79']];
  const count=Math.floor(clamp((t-34.44)/.75)*rows.length);for(let i=0;i<count;i++)txt(c,rows[i][0],x+95,y+76+i*53,i===0?22:25,FONT.code,rows[i][1],'left');const cursorRow=Math.min(count,rows.length-1),cursorSize=cursorRow===0?22:25,cursorX=x+95+textWidth(c,rows[cursorRow][0],cursorSize,FONT.code)+6,cursorY=y+76+cursorRow*53;if(Math.floor(t*2)%2===0)rounded(c,cursorX,cursorY-12,3,24,1,C.orange);
  c.restore();
}
function drawModelPicker(c:Ctx,alpha:number,t:number){
  c.save();c.globalAlpha*=alpha;const x=640,y=280,w=640,h=520;drawSurface(c,x,y,w,h,22);const labels=['Fable 5.5','Opus 5.5','Sonnet 5.5','Haiku 4.5'],selected=Math.max(0,Math.min(3,Math.floor((38.35-t)/.23)));
  for(let i=0;i<4;i++){const yy=y+72+i*100;if(i===selected){rounded(c,x+24,yy-31,w-48,68,16,'#f2f0e9');circle(c,x+56,yy,10,C.orange);}else circle(c,x+56,yy,8,'#c5c6bf');txt(c,labels[i],x+98,yy,26,FONT.ui,'#454640','left',i===selected?'600':'400');if(i===selected)drawCheck(c,x+w-60,yy,21,C.olive,2.7);else rounded(c,x+w-94,yy-12,36,24,12,'#f5f4ef');}
  c.restore();
}
function drawMatrix(c:Ctx,alpha:number,checks:boolean,t:number){
  c.save();c.globalAlpha*=alpha;
  // The source builds from a 3×3 family into a 5×5 field, with staged arrivals.
  const cols=5,rows=5,expand=between(t,40.42,41.06),collapse=between(t,41.98,42.62);
  const baseScale=mix(1.92,1.75,expand);
  for(let r=0;r<rows;r++)for(let col=0;col<cols;col++){
    const seed=(r*7+col*3)%9,core=(r>=1&&r<=3&&col>=1&&col<=3),lag=seed*.024;
    const reveal=core?between(t,40.12+lag,40.34+lag):between(t,40.54+lag,40.78+lag);
    if(reveal<=.001)continue;
    const x0=core?(col-2)*410:(col-2)*400,x1=(col-2)*400;
    const y0=core?(r-2)*330:(r-2)*265,y1=(r-2)*265;
    const gridX=mix(x0,x1,expand),gridY=mix(y0,y1,expand);
    const clusterX=core?(col-2)*550:(col-2)*420,clusterY=(r-2)*300;
    const x=960+mix(gridX,clusterX,collapse),y=540+mix(gridY,clusterY,collapse);
    const center=r===2&&col===2,foldScale=center?1.3:.52,satelliteScale=core?1:mix(.38,1,between(t,40.76,41.18)),sc=(core?mix(baseScale,foldScale,collapse):baseScale*satelliteScale*(1-collapse))*reveal;
    const bob=Math.sin(t*2.7+seed*.48)*1.2;
    if(sc>.04){drawPixelOcto(c,x,y+bob,sc*(1+Math.sin(t*2.1+seed*.37)*.012),core?1:1-collapse);
      // The reference marks each character with a small coral sparkle, revealed in a cascade.
      if(checks&&t>41.02+lag){const q=between(t,41.02+lag,41.18+lag);drawBurst(c,x,y-48*sc+bob,7*sc*q,C.orange,2.2*sc*q);}
    }
  }
  c.restore();
}
function drawLogoCard(c:Ctx,alpha:number,t:number){c.save();c.globalAlpha*=alpha;const grow=backOut(between(t,44.42,44.88)),s=mix(.18,.9,grow)-.05*between(t,44.82,45.08),w=420*s,reveal=between(t,44.72,44.92);rounded(c,960-w/2,540-w/2,w,w,62*s,C.orange);if(reveal>.001)drawBurst(c,960,540,126*s*reveal,'#fff7f0',17*s*reveal,reveal,Math.sin(t*1.2)*1.2);c.restore();}
function drawRayBurst(c:Ctx,t:number,alpha:number){
  const p=clamp((t-45.22)/2.05),radius=52+easeOut(p)*770,len=32+easeOut(p)*62,fade=1-between(t,47.35,47.82),colors=[C.orange,'#82a6c8','#87936d','#b889a3','#dfad68','#75a2a1','#d77b5c','#8f86b2','#99a878','#d99caf','#e2ad63','#7ca5cb','#8b9e71','#cf8f75','#b27f9d','#c5ad72'];
  c.save();c.globalAlpha*=alpha*fade;for(let i=0;i<colors.length;i++){const a=(-90+i*360/colors.length+Math.sin(t*1.2+i)*1.2)*Math.PI/180,phase=(i%3)*.07;line(c,960+Math.cos(a)*(radius+phase*80),540+Math.sin(a)*(radius+phase*80),960+Math.cos(a)*(radius+len+phase*80),540+Math.sin(a)*(radius+len+phase*80),colors[i],i%3===0?11:8);}c.restore();
}
function drawScene1(c:Ctx,t:number){
  if(t<1.01){const q=between(t,.92,1.08),size=mix(250,150,q),x=mix(960,690,q),y=mix(530,514,q);txt(c,'hello',x,y,size,FONT.ui,C.ink,'center','400');if(Math.floor(t*2)%2===0)line(c,x+textWidth(c,'hello',size,FONT.ui)/2+4,y-size*.25,x+textWidth(c,'hello',size,FONT.ui)/2+4,y+size*.28,C.ink,1.5);}
  if(t>=1.0&&t<3.42){drawPrompt(c,t,windowAlpha(t,1.0,3.46,.06,.12));}
  if(t>=3.32&&t<4.62){const a=windowAlpha(t,3.32,4.62,.05,.1),size=mix(120,0,between(t,4.38,4.62));c.save();c.globalAlpha*=a;rounded(c,960-size/2,540-size/2,size,size,Math.min(22,size*.23),C.orange);drawArrowUp(c,960,540,27,C.white,3);const ring=between(t,3.55,4.35);if(ring>0){c.beginPath();c.arc(960,540,mix(72,125,ring),0,Math.PI*2);c.strokeStyle=`rgba(215,123,92,${.34*(1-ring*.3)})`;c.lineWidth=styleStroke(2);c.stroke();}c.restore();}
  if(t>=4.48&&t<7.78){const grow=between(t,4.72,5.25),shrink=1-between(t,7.52,7.82),alpha=windowAlpha(t,4.48,7.84,.08,.12),r=(12+200*easeOut(grow))*shrink;drawBurst(c,960,540,r,C.orange,18*shrink,alpha,Math.sin(t*2)*1.2);if(t>5.9){const p=between(t,5.9,6.65),rr=246+110*p; c.save();c.globalAlpha*=windowAlpha(t,5.9,7.55,.18,.2);c.beginPath();c.arc(960,540,rr,0,Math.PI*2);c.strokeStyle='rgba(211,205,194,.7)';c.lineWidth=styleStroke(2);c.stroke();c.restore();}}
  if(t>=7.65&&t<8.78){const q=between(t,7.65,7.92),iconX=mix(960,470,q),size=72-20*q,a=windowAlpha(t,7.65,8.78,.12,.18);drawBurst(c,iconX,540,size,C.orange,9-3*q,a,Math.sin(t*2));const full='Hello! What shall we make?',font=102,n=Math.floor(clamp((t-7.82)/.58)*full.length),startX=570,shown=txtFit(c,full.slice(0,n),startX,540,1100,font,FONT.display,C.ink,'left','400',a);if(t<8.49&&Math.floor(t*2)%2===0){const w=textWidth(c,full.slice(0,n),shown,FONT.display);line(c,startX+w+3,540-shown*.3,startX+w+3,540+shown*.3,C.ink,1.6*a);}}
  if(t>=8.6&&t<9.35){const p=between(t,8.6,8.95),x=mix(390,350,p);for(let i=0;i<3;i++){const ww=[500,390,280][i],a=between(t,8.62+i*.08,8.78+i*.08);rounded(c,x,514+i*28,ww*a,11,5,i===0?'#b8bbb1':'#c6c8c1');}}
}
function drawScene2(c:Ctx,t:number){
  const chart=windowAlpha(t,9.38,11.34,.06,.12);if(chart)drawChart(c,chart,t);
  const apps=windowAlpha(t,11.16,12.28,.12,.12);if(apps)drawApps(c,apps,t);
  const search=windowAlpha(t,12.36,13.44,.08,.03);if(search)drawSearchTransition(c,search,t);
  const net=windowAlpha(t,13.18,14.4,.1,.04);if(net)drawNetwork(c,960,540,1.3,net,t,false);
  const wave=windowAlpha(t,14.42,15.72,.05,.12);if(wave)drawWave(c,wave,t);
  const seed=windowAlpha(t,15.64,16.12,.08,.04);if(seed){const r=mix(5,150,between(t,15.68,16.0));circle(c,960,540,r,C.orange);}
  const mark=windowAlpha(t,16.02,16.34,.05,.04);if(mark){const s=60+between(t,16.08,16.28)*20;rounded(c,960-s,540-s,s*2,s*2,18,C.orange);drawBurst(c,960,540,s*.56,C.white,3.6);}
  const ph=windowAlpha(t,16.16,17.84,.08,.12);if(ph)drawPhone(c,ph,t);
}
function drawScene3(c:Ctx,t:number){
  const exit=between(t,22.08,22.24),a=windowAlpha(t,17.62,22.35,.12,.16);if(a)drawTerminal(c,a*(1-exit),t,t>=21.12,exit);
  if(t>=22.0&&t<23.18){const collapse=between(t,22.08,22.42),dot=between(t,22.72,23.0),w=mix(960,170,collapse),h=mix(506,170,collapse),radius=mix(18,84,collapse),check=between(t,22.22,22.42),panel=between(t,22.08,22.16);c.save();c.globalAlpha*=panel*(1-dot);rounded(c,960-w/2,540-h/2,w,h,radius,C.olive);c.restore();if(check>0&&dot<1){c.save();c.globalAlpha*=check*(1-dot);drawCheck(c,960,540,60,C.white,8);c.restore();}if(dot>0)circle(c,960,540,10*dot,C.orange);}
}
function drawScene4(c:Ctx,t:number){
  if(t>=23.18&&t<24.46){const p=between(t,24.333,24.367),a=windowAlpha(t,23.18,24.52,.08,.05),grow=easeOut((t-23.2)/.42);drawPixelOcto(c,960,540,mix(.15,4.4,grow),a*(1-p));if(p>0){c.save();c.globalAlpha*=p;drawIsoOcto(c,960,540,mix(.75,2.5,easeOut(p)),true,Math.sin(t*1.4)*.025,t,.32+Math.sin(t*1.3)*.035,0,1.3);c.restore();}}
  if(t>=24.46&&t<26.02){const fade=1-between(t,25.72,25.8),scale=3.1+Math.sin(t*3)*.045,x=mix(960,835,between(t,24.5,24.92));c.save();c.globalAlpha*=fade;drawIsoOcto(c,x,553,scale,true,Math.sin(t*1.3)*.035,t,.32+Math.sin(t*1.1)*.045,0,1.3);if(t>24.72){const path=between(t,24.72,25.1),endX=x+190+300*path;c.beginPath();c.moveTo(x+190,575);c.lineTo(x+190+250*path,575);c.lineTo(endX,500+Math.sin(t*2)*3);c.strokeStyle='#242321';c.lineWidth=styleStroke(6);c.lineCap='round';c.stroke();if(path>.8)line(c,endX,500,x+565,500,'#242321',6);}c.restore();}
  if(t>=25.68&&t<26.8){const shrink=between(t,26.3,26.58),fadeIn=between(t,25.72,25.8),fadeOut=1-between(t,26.56,26.7),x=mix(960,900,shrink),y=mix(540,245,shrink),scale=mix(4.35,1,shrink);drawPixelOcto(c,x,y,scale,fadeIn*fadeOut);}
  if(t>=26.55&&t<27.78){const travel=between(t,26.55,26.9),x=mix(900,930,travel)+Math.sin(t*2.4)*1.5,y=mix(245,540,travel)+Math.sin(t*3.1)*1.2,scale=mix(1.25,2.25,travel),tag=between(t,26.82,27.08),pointerAlpha=between(t,26.55,26.9);c.save();c.globalAlpha*=pointerAlpha;drawPointer(c,x,y,scale,C.orange);c.restore();if(tag){const q=backOut(tag),w=340*q,h=102*q;rounded(c,x+50,y+60,w,h,24*q,C.orange);txt(c,'Claude',x+50+w/2,y+60+h/2,52*q,FONT.ui,C.white,'center','600');}}
  const web=windowAlpha(t,27.68,29.55,.1,.13);if(web)drawBrowser(c,web,t);
}
function drawScene5(c:Ctx,t:number){
  const browser=windowAlpha(t,27.72,29.55,.1,.12);if(browser)drawBrowser(c,browser,t);
  const sh=windowAlpha(t,29.48,31.25,.1,.12);if(sh)drawSpreadsheet(c,sh,t);
  const sl=windowAlpha(t,31.08,32.42,.1,.12);if(sl)drawSlides(c,sl,t);
  const chat=windowAlpha(t,32.42,34.02,.06,.16);if(chat)drawChat(c,chat,t);
  const peach=windowAlpha(t,33.92,34.38,.06,.04);if(peach){const s=1-.92*between(t,34.16,34.38);rounded(c,960-440*s,540-220*s,880*s,440*s,32*s,C.peach);}
  const dot=windowAlpha(t,34.28,34.48,.025,.03);if(dot)circle(c,960,540,7+12*between(t,34.28,34.43),C.orange);
  const json=windowAlpha(t,34.38,35.92,.03,.1);if(json)drawJson(c,json,t);
  const pin=windowAlpha(t,35.82,36.2,.04,.05);if(pin){circle(c,960,540,22,C.white,'#eeeae3',1);drawBurst(c,960,540,14,C.orange,3.2);}
  const net=windowAlpha(t,36.08,37.62,.08,.12);if(net)drawNetwork(c,960,540,1.6,net,t,true);
  const picker=windowAlpha(t,37.48,39.2,.1,.1);if(picker)drawModelPicker(c,picker,t);
}
function drawScene6(c:Ctx,t:number){
  const picker=windowAlpha(t,37.48,39.2,.1,.1);if(picker)drawModelPicker(c,picker,t);
  const dot=windowAlpha(t,39.12,39.42,.04,.03);if(dot)circle(c,960,540,8+22*between(t,39.12,39.36),C.orange);
  const single=windowAlpha(t,39.32,39.8,.05,.04);if(single)drawPixelOcto(c,960,540,between(t,39.32,39.62)*2.5,single);
  const row=windowAlpha(t,39.84,40.18,.05,.05);if(row){for(let i=0;i<3;i++){const p=backOut((t-(39.84+i*.09))/.2);drawPixelOcto(c,660+i*300,540,2.1*p,row);}}
  const grid=windowAlpha(t,40.12,42.72,.06,.1);if(grid)drawMatrix(c,grid,t>41.0,t);
  if(t>=42.4&&t<44.55){
      const formIn=between(t,42.86,42.96),formOut=1-between(t,43.98,44.12),form=formIn*formOut;
      const pixelScale=mix(1.4,4.3,easeOut((t-42.42)/.36)),pixelReveal=between(t,42.38,42.5),pixelExit=between(t,44.38,44.5);
    const heroAlpha=pixelReveal*(1-form)*(1-pixelExit),isoScale=3.4*easeOut(formIn),spinTime=clamp((t-42.96)/.84),spinProgress=sampleCurve(spinTime,[[0,0],[.25,.05],[.5,.38],[.75,.72],[1,1]]),turn=.25+Math.PI*2*spinProgress;
    drawPixelOcto(c,960,540,pixelScale*(1-.82*pixelExit),heroAlpha);
    if(form>0){c.save();c.globalAlpha*=form;drawIsoOcto(c,960,554,isoScale,true,Math.sin((t-43)*2)*.035,t,turn,0,1.35);c.restore();}
  }
  const logo=windowAlpha(t,44.42,45.38,.04,.08);if(logo)drawLogoCard(c,logo,t);
  const rays=windowAlpha(t,45.22,47.86,.08,.12);if(rays)drawRayBurst(c,t,rays);
}
function drawScene7(c:Ctx,t:number){
  const first=windowAlpha(t,47.9,50.95,.65,.7);if(first){const y=540+Math.sin(t*2.2)*1.6;txt(c,'Give people a thinking partner.',960,y,72,FONT.display,'#45443f','center','400',first*(.9+.04*Math.sin(t*1.8)));}
  const second=windowAlpha(t,51.2,54.25,.5,.45);if(second){const y=540+Math.sin(t*2.1+1)*1.6;txt(c,'And they’ll solve remarkable problems.',960,y,72,FONT.display,'#45443f','center','400',second*(.86+.04*Math.sin(t*1.7)));}
  const brand=between(t,54.42,54.86);if(brand){const p=between(t,54.42,54.86),alpha=brand,breath=1+.005*Math.sin((t-54.86)*1.7);c.save();c.translate(960,540);c.scale(breath,breath);c.translate(-960,-540);drawBurst(c,960-186*p,540,78*p,C.orange,12*p,alpha,Math.sin(t)*.7);txt(c,'Claude',960-38*p,540,112*p,FONT.display,C.ink,'left','400',alpha);c.restore();}
}
export function renderFrame(ctx:Ctx,frame:number,width:number,height:number):void{
  const t=frame/30;ctx.save();ctx.setTransform(width/W,0,0,height/H,0,0);ctx.globalAlpha=1;ctx.globalCompositeOperation='source-over';ctx.clearRect(0,0,W,H);drawBackdrop(ctx,t,frame);
  if(t<9.35)drawScene1(ctx,t);
  if(t>=8.72&&t<17.82)drawScene2(ctx,t);
  if(t>=17.72&&t<23.2)drawScene3(ctx,t);
  if(t>=23.18&&t<29.55)drawScene4(ctx,t);
  if(t>=27.68&&t<39.2)drawScene5(ctx,t);
  if(t>=37.48&&t<47.96)drawScene6(ctx,t);
  if(t>=47.96)drawScene7(ctx,t);
  ctx.restore();
}
