// Project-specific creative preparation; no video encoding or Studio approval.
import {readFile,writeFile,mkdir} from 'node:fs/promises';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
const dir=path.dirname(fileURLToPath(import.meta.url));
const root=path.resolve(dir,'../../../..');
const project=path.resolve(dir,'../..');
const sha=b=>createHash('sha256').update(b).digest('hex');
const voice=path.join(project,'production/revision-v2/narration-v2-shortened-approved.mp3');
const bytes=await readFile(voice);
if(sha(bytes)!=='bf6150172d79cf360a952ebe786195241de09d1cafcd83753c2b0646b329b157')throw new Error('La narration approuvée a changé.');
const approved=JSON.parse(await readFile(path.join(project,'production/revision-v2/narration-v2-shortened-approved-report.json'),'utf8'));
const sceneTimes=[0,5.3,9.2,14.375,19.5,24.6,27.746,32.4,38.909,43.3,49.755,54.4,60];
const frameTimes=[2.5,8.1,12.1,18.35,22.9,26.5,31.1,36.7,41.9,47.1,53.0,58.3];
const titles=['Le moment parfait','Ce qui attend','Réduire la montagne','Choisir une chose','Faire le geste','Commencer petit','Une minute pour respirer','Sentir puis avancer','Ce qui a changé','Choisir maintenant','Un début','Recommencer'];
const actions=[
 'Masques typographiques du titre; la première carte d’énergie monte dans le cadre.',
 'Les cartes temps et doute rejoignent l’énergie; la batterie commence à se remplir.',
 'Remplissage de batterie et rotation de l’aiguille; le doute se dessine en trois boucles.',
 'Les boucles se déploient; un crochet rassemble les trois conditions attendues.',
 'Le crochet se referme et conduit le regard vers la question de départ.',
 'Le bord oblique traverse le cadre et devient l’écran illustré du document vide.',
 'Le contour du portable et la ligne du socle se terminent; son écran glisse hors champ.',
 'Les chaussures en découpage entrent; une semelle se pose et la seconde se soulève.',
 'Les chaussures rejoignent leur ligne de sol; une flèche désigne le départ.',
 'L’axe de la flèche ouvre le raccord; un grand volume apparaît et commence à pivoter.',
 'La rotation du volume montre ses faces et le poids de la tâche globale.',
 'Le grand volume se fragmente en six blocs qui prennent des directions distinctes.',
 'Le mot PARFAIT reçoit un trait de refus; le groupe de blocs se disperse.',
 'Un seul bloc reste, se centre et grandit pour devenir l’action choisie.',
 'Le bord du bloc entraîne le masque vers six fiches d’idées.',
 'Les six fiches se déploient en grille, leurs libellés deviennent lisibles.',
 'Un cadre de sélection parcourt les fiches et réduit le champ de recherche.',
 'Le cadre rejoint UNE CHOSE; les autres fiches s’effacent et reculent.',
 'La fiche choisie rejoint le centre; son cercle et sa coche se construisent.',
 'La coche termine le choix; elle conduit au premier exemple concret par le raccord.',
 'Un document s’ouvre, ses lignes se tracent et une flèche accompagne l’ouverture.',
 'Le document passe aux chaussures; les deux pieds alternent leur mouvement de départ.',
 'Les chaussures laissent place au carnet; un crayon accompagne le premier trait.',
 'Les lignes du carnet se complètent; le geste se résout en coche et cercle.',
 'Le cercle achève CONCRET puis ouvre les trois marches du premier pas.',
 'La première marche se pose; la chaussure suit le tracé vers la suivante.',
 'Les deuxième et troisième marches se construisent; le trajet monte.',
 'Le petit pas se termine; son mouvement ouvre le cercle des soixante secondes.',
 'Le cercle se dessine autour de 60; les graduations arrivent successivement.',
 'Le cercle se ferme; le mot RÉSULTAT arrive sous le nombre.',
 'Le résultat est barré; le cercle commence à s’élargir pour la respiration.',
 'L’expansion du cercle accompagne RESPIRE; le mouvement guide vers le corps.',
 'La transition révèle la silhouette et ses deux appuis au sol.',
 'Les flèches descendent; la ligne des épaules se relâche.',
 'Les épaules terminent leur descente; la silhouette prépare son passage au trajet.',
 'La silhouette devient un chemin; le premier repère et le premier pas apparaissent.',
 'La chaussure passe au deuxième repère et la ligne révèle la relation suivante.',
 'Le troisième repère se construit; le pas suit le tracé vers le haut.',
 'Le dernier segment est révélé; le déplacement prépare le raccord vers les mois.',
 'Les six pages du calendrier se déploient dans un nouvel espace sombre.',
 'Le repère SIX MOIS est barré; les pages commencent à se replier.',
 'Le calendrier se retire au profit du document AVANT / APRÈS.',
 'Les lignes du document et sa coche montrent la première différence tangible.',
 'Le document prépare le raccord; trois options temporelles entrent dans le cadre.',
 'Les cartes APRÈS, DEMAIN et MAINTENANT se mettent en place.',
 'La sélection rapproche MAINTENANT et déplace les autres choix vers le fond.',
 'La carte active se centre; le cercle de la minute commence à se tracer.',
 'La coche confirme MAINTENANT; cercle et petits traits prolongent cette décision.',
 'Les traits passent à travers la scène; le cercle progresse vers sa fermeture.',
 'Le cercle se termine; le bord actif ouvre le trajet vers le début réalisé.',
 'Le compteur 60 se construit et sa ligne de liaison avance.',
 'La liaison rejoint la zone du résultat; le masque commence à révéler DÉBUT.',
 'Le mot DÉBUT se découvre; son soulignement prend le relais.',
 'Le soulignement traverse le résultat; une coche confirme le début.',
 'Le geste de confirmation entraîne le raccord vers les jours qui suivent.',
 'Les pages 01, 02 et 03 se révèlent successivement.',
 'Les pages achèvent leur pose; une liaison revient du premier jour au suivant.',
 'La flèche boucle et RECOMMENCE se révèle; le trait final s’amorce.',
 'Le trait se transforme en coche puis prolonge la direction de COMMENCÉ.',
 'La liaison termine sa course; la fermeture en encre conclut la vidéo.'
];
if(actions.length!==60)throw new Error('Partition incomplète.');
const palette=['B-roll réel','typographie par masques','illustration 2D','découpage de chaussures','volume 3D projeté','document illustré','schéma de trajet','calendrier animé','cercle de respiration','raccords obliques et continuités de traits'];
const cueTimes=[.28,2.0,3.25,4.3,5.35,6.9,7.5,9.25,11.1,12.2,13.35,14.4,16.5,18.3,19.55,20.0,21.0,22.2,23.65,24.65,25.35,26.1,27.8,29.65,30.9,32.45,34.4,35.25,36.0,37.1,38.95,40.1,41.4,43.35,45.4,46.6,48.2,49.8,51.6,53.2,54.45,55.15,56.1,57.25,58.4,59.3];
const cues=cueTimes.map((time,i)=>({time,kind:i%6===0?'paper':i%4===0?'sweep':i%5===0?'resolve':'mark',gain:i%6===0?.022:.017}));
const rows=actions.map((action,s)=>({start:s,end:s+1,scene:Math.min(12,sceneTimes.findIndex((t,i)=>i>0&&t>s)),narration:approved.word_cues.filter(w=>w.startUs/1e6>=s&&w.startUs/1e6<s+1).map(w=>w.text).join(' '),action,sound:cues.filter(c=>c.time>=s&&c.time<s+1).map(c=>`${c.kind} à ${c.time.toFixed(2)} s`).join('; ')||'Voix, continuité de l’action'}));
await mkdir(path.join(dir,'audio'),{recursive:true});
const sampleRate=48000,count=sampleRate*60,samples=new Float32Array(count);
const hashNoise=n=>{const a=Math.sin(n*12.9898+78.233)*43758.5453;return (a-Math.floor(a))*2-1;};
for(const [index,cue] of cues.entries()){
 const duration=cue.kind==='mark'?.11:cue.kind==='resolve'?.5:.33,start=Math.round(cue.time*sampleRate),length=Math.floor(duration*sampleRate);
 let low=0;
 for(let n=0;n<length&&start+n<count;n++){
  const t=n/sampleRate,p=n/length,noise=hashNoise(n+index*83477);low=.74*low+.26*noise;
  const env=Math.sin(Math.PI*p)**2;
  const value=cue.kind==='resolve'?Math.sin(t*2*Math.PI*660)*Math.exp(-t*8):cue.kind==='mark'?(Math.sin(t*2*Math.PI*950)*.4+low)*Math.exp(-t*45):cue.kind==='paper'?low*env:Math.sin(t*2*Math.PI*(560-420*p))*.4*env+low*env;
  samples[start+n]+=value*cue.gain;
 }
}
const wav=Buffer.alloc(44+count*2);wav.write('RIFF',0);wav.writeUInt32LE(36+count*2,4);wav.write('WAVEfmt ',8);wav.writeUInt32LE(16,16);wav.writeUInt16LE(1,20);wav.writeUInt16LE(1,22);wav.writeUInt32LE(sampleRate,24);wav.writeUInt32LE(sampleRate*2,28);wav.writeUInt16LE(2,32);wav.writeUInt16LE(16,34);wav.write('data',36);wav.writeUInt32LE(count*2,40);
for(let i=0;i<count;i++)wav.writeInt16LE(Math.round(Math.max(-1,Math.min(1,samples[i]))*32767),44+i*2);
const effects=path.join(dir,'audio/graphic-actions.wav'),mixed=path.join(dir,'audio/narration-and-motion.wav');await writeFile(effects,wav);
const result=spawnSync('ffmpeg',['-hide_banner','-loglevel','error','-y','-i',voice,'-i',effects,'-filter_complex','[0:a]aresample=48000,apad=whole_dur=60[v];[v][1:a]amix=inputs=2:duration=first:normalize=0[a]','-map','[a]','-t','60','-ar','48000','-ac','2','-c:a','pcm_s16le','-threads','2',mixed],{encoding:'utf8',windowsHide:true,timeout:60000});
if(result.status!==0)throw new Error(result.stderr||'Échec du mixage');
const manifest=JSON.parse(await readFile(path.join(project,'production/revision-v3/render-manifest.json'),'utf8'));
manifest.composition='production/revision-v4/composition-v4.mjs';manifest.audio='production/revision-v4/audio/narration-and-motion.wav';
await writeFile(path.join(dir,'render-manifest.json'),JSON.stringify(manifest,null,2)+'\n');
const data={version:4,duration:60,fps:30,direction:'Collage éditorial crème/encre/orange, typographie Impact/Arial et gestes illustrés reliés au B-roll',palette,sceneTimes,frameTimes,titles,seconds:rows,audio:{voiceSha256:sha(bytes),mixedSha256:sha(await readFile(mixed)),cues,timingStatus:'WordBoundary partiels utilisés comme repères de mise en scène, pas comme sous-titres; écoute du mix et du MP4 à effectuer'}};
await writeFile(path.join(dir,'partition.json'),JSON.stringify(data,null,2)+'\n');
const stamp=s=>`${Math.floor(s/60).toString().padStart(2,'0')}:${Math.floor(s%60).toString().padStart(2,'0')}`;
let md='# V4 — Une minute pour commencer\n\nProposition de refonte complète après rejet de la v3. Le B-roll et la voix approuvée sont repris; les illustrations, le découpage et les gestes sont nouveaux.\n\n## Direction\n\nCollage éditorial crème, encre et orange. Trois dispositions alternent : B-roll plein cadre avec feuille graphique, affiche claire avec fenêtre filmée, affiche sombre avec bande filmée. Les traits, cadres et objets transmettent le regard d’une action à la suivante. Les textes utiles restent lisibles pendant les gestes coordonnés. Impact et Arial sont constatées dans Windows/Fonts.\n\n## Scènes\n\n';
for(let i=0;i<12;i++)md+=`${i+1}. **${titles[i]}**, ${sceneTimes[i].toFixed(3)}–${sceneTimes[i+1].toFixed(3)} s; image de revue à ${frameTimes[i]} s.\n`;
md+='\n## Partition seconde par seconde\n\nLes repères de mots proviennent du rapport vocal partiel approuvé; ils servent au blocking. Aucune transcription complète ou synchronisation subjective n’est revendiquée.\n\n| Temps | Voix / repère | Action composée | Appui sonore prévu |\n|---|---|---|---|\n';
for(const row of rows)md+=`| ${stamp(row.start)}–${stamp(row.end)} | ${row.narration||'Pause / fin de phrase'} | ${row.action} | ${row.sound} |\n`;
md+='\n## Réalisation et revue\n\nLa composition autonome rend chaque frame depuis le temps absolu. Les illustrations de document, calendrier et chaussures sont des dessins explicites. Le volume est projeté en perspective; il n’est pas présenté comme une simulation physique. Les effets sonores sont synthétisés localement par le script créatif de ce dossier; la narration approuvée est reprise à gain inchangé.\n\nAvant MP4 : contrôler les frames du geste risqué, les douze images clés, leurs poses et les limites de cadre; déposer la nouvelle planche dans le Studio. La validation humaine de cette nouvelle planche reste requise par le moteur. Après cette décision : aperçu, lecture intégrale muette et sonore, corrections, puis définition finale.\n';
await writeFile(path.join(dir,'storyboard.md'),md);
console.log(JSON.stringify({status:'prepared',project:path.relative(root,project),scenes:12,seconds:rows.length,manifest:path.relative(root,path.join(dir,'render-manifest.json')),audio:mixed}));
