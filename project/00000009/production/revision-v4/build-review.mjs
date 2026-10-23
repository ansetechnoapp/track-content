// Build the project-specific review from registered Canvas frame receipts.
import {readFile,readdir,writeFile} from 'node:fs/promises';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
const dir=path.dirname(fileURLToPath(import.meta.url)),root=path.resolve(dir,'../../../..'),project=path.resolve(dir,'../..');
const hash=b=>createHash('sha256').update(b).digest('hex');
const compositionSha256=hash(await readFile(path.join(dir,'composition-v4.mjs')));
const manifestSha256=hash(await readFile(path.join(dir,'render-manifest.json')));
const partition=JSON.parse(await readFile(path.join(dir,'partition.json'),'utf8'));
const source=path.join(project,'production/design-frames/canvas-export');
const reports=[];
for(const name of await readdir(source)){
 if(!name.endsWith('.json'))continue;
 const r=JSON.parse(await readFile(path.join(source,name),'utf8'));
 if(r.compositionSha256===compositionSha256&&r.manifestSha256===manifestSha256)reports.push({...r,report:path.relative(root,path.join(source,name)).replaceAll('\\','/')});
}
const reasons=[
 'B-roll en plein cadre et feuille illustrée : batterie, cadran et boucle du doute ont chacun un geste lié à une condition de départ.',
 'Affiche claire et fenêtre filmée : le document vide passe aux chaussures découpées pour matérialiser l’attente.',
 'Affiche sombre avec bande filmée : un volume projeté en perspective se fragmente; un seul bloc reste après le refus de la perfection.',
 'Grille de fiches au-dessus du B-roll; le cadre parcourt les idées, sélectionne une fiche et rassemble le regard sur UNE CHOSE.',
 'Fenêtre filmée d’écriture et exemples vectoriels : document, chaussures puis carnet et crayon se succèdent selon les mots de la voix.',
 'Affiche sombre, chaussure découpée et marches : un tracé se construit et le petit pas le suit vers une réalisation tangible.',
 'Affiche claire, 60 monumental et cercle dessiné; le résultat est barré, puis le cercle s’ouvre à la respiration.',
 'B-roll et silhouette dessinée : appuis au sol, descente des épaules, puis transformation vers un trajet de pas numérotés.',
 'Six pages de calendrier sont repliées; deux documents illustrés AVANT et APRÈS montrent une zone vide puis les premiers traits et leur coche.',
 'Les cartes temporelles convergent vers MAINTENANT; le cercle et la coche construisent le choix de la minute.',
 'Le cercle 60 prolonge sa ligne vers DÉBUT; révélation, soulignement et coche matérialisent un résultat déjà présent.',
 'Trois jours se déploient au-dessus de la bande filmée; une flèche les relie et le trait final confirme la répétition du geste.'
];
const intents=[
 'Attendre de se sentir prêt : plus d’énergie, plus de temps, moins de doutes.',
 'L’écran reste vide; les chaussures attendent près de la porte.',
 'La tâche paraît immense et attendre la perfection peut immobiliser.',
 'Ne pas changer toute sa vie : regarder et choisir une seule chose qui compte.',
 'Ouvrir le document, mettre ses chaussures et écrire la première phrase : le geste devient concret.',
 'Commencer petit, mais commencer pour de vrai.',
 'Pendant soixante secondes, laisser le résultat et respirer.',
 'Sentir ses pieds, relâcher les épaules, faire un geste puis le suivant.',
 'Aucune promesse de six mois : observer ce qui a déjà changé.',
 'Choisir ce que l’on fait dans la minute qui vient, dès maintenant.',
 'Obtenir ce que l’attente ne donne jamais : un début.',
 'Recommencer demain parce que le premier geste a déjà été fait.'
];
const frames=[],scenes=[];
// Native scene identities and titles are immutable. Keep the five legacy labels;
// the current V4 shot title is explicit in its direction, image and motion plan.
const legacyTitles=['Attendre le moment parfait','Un premier geste','Respirer et avancer','Choisir la minute','Un début réel'];
for(let i=0;i<12;i++){
 const frameIndex=Math.round(partition.frameTimes[i]*30);
 const candidates=reports.filter(r=>r.frameIndex===frameIndex).sort((a,b)=>b.renderedAt.localeCompare(a.renderedAt));
 const r=candidates[0];if(!r)throw new Error('Frame courante absente : '+frameIndex);
 const absolute=path.join(root,r.output),sha256=hash(await readFile(absolute));if(sha256!==r.outputSha256)throw new Error('Empreinte PNG différente : '+frameIndex);
 const filename=path.relative(project,absolute).replaceAll('\\','/');
 frames.push({scene:i+1,frameIndex,time:r.timeSeconds,path:filename,sha256,report:r.report});
 const rows=partition.seconds.filter(r=>r.end>partition.sceneTimes[i]&&r.start<partition.sceneTimes[i+1]);
 scenes.push({order:i+1,title:'V4 · '+partition.titles[i],path:filename,sha256,intent:intents[i],visualRationale:reasons[i],motionPlan:`${partition.sceneTimes[i].toFixed(3)}–${partition.sceneTimes[i+1].toFixed(3)} s. `+rows.map(r=>`${r.start}–${r.end} s : ${r.action}`).join(' ')+' Repères sonores et partition complète dans production/revision-v4/storyboard.md; lecture temporelle à effectuer après validation de la planche et encodage.'});
}
for(let i=0;i<legacyTitles.length;i++){
 scenes[i].visualRationale='V4 — '+scenes[i].title+'. '+scenes[i].visualRationale;
 scenes[i].title=legacyTitles[i];
}
await writeFile(path.join(dir,'studio-review.json'),JSON.stringify({format:'track-content-studio-review-v1',schemaVersion:1,projectId:'projet-3f424433-6d23-4ac7-8b78-56d34be295d7',agentId:'codex',view:'design',scenes,videos:[]},null,2)+'\n');
await writeFile(path.join(dir,'review/frame-index.json'),JSON.stringify({compositionSha256,manifestSha256,frames},null,2)+'\n');
const args=['-hide_banner','-loglevel','error','-y'];for(const f of frames)args.push('-i',path.join(project,f.path));
let filter=frames.map((_,i)=>`[${i}:v]scale=270:480[s${i}]`).join(';')+';'+frames.map((_,i)=>`[s${i}]`).join('')+'xstack=inputs=12:layout='+frames.map((_,i)=>`${(i%4)*270}_${Math.floor(i/4)*480}`).join('|')+'[sheet]';
const sheet=path.join(dir,'review/contact-sheet.png');args.push('-filter_complex_threads','2','-filter_complex',filter,'-map','[sheet]','-frames:v','1','-threads','2',sheet);
const result=spawnSync('ffmpeg',args,{encoding:'utf8',windowsHide:true,timeout:60000});if(result.status!==0)throw new Error(result.stderr||'Échec de la planche contact');
console.log(JSON.stringify({status:'ready_for_review',scenes:scenes.length,compositionSha256,manifestSha256,sheet,manifest:path.relative(root,path.join(dir,'studio-review.json'))}));
