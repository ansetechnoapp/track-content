import { FLOW_HOSTS } from './flow-page.mjs';

export function buildFlowBatchPlan(job) {
  if(!job||job.schema_version!==1||!Array.isArray(job.images)||job.images.length<1||job.images.length>24)throw new Error('Un lot contient de 1 à 24 images explicites.');
  const url=new URL(job.flow_project_url);
  if(url.protocol!=='https:'||!FLOW_HOSTS.includes(url.hostname)||url.username||url.password||url.search||url.hash||!/\/(?:project|projects)\/[^/]+\/?$/u.test(url.pathname))throw new Error('URL de projet Flow exacte requise.');
  if(!['16:9','4:3','1:1','3:4','9:16'].includes(job.aspect_ratio))throw new Error('Ratio Flow reconnu requis.');
  if(typeof job.job_id!=='string'||!job.job_id.trim()||typeof job.desktop_project_id!=='string'||!job.desktop_project_id.trim())throw new Error('job_id et desktop_project_id (ou qualification) requis.');
  const text=(value,name,max=12000)=>{if(typeof value!=='string'||!value.trim()||value.length>max)throw new Error(`${name} doit être un texte complet et borné.`);return value.trim();};
  const style=text(job.global_direction,'global_direction');
  const ids=new Set();
  const images=job.images.map((image,index)=>{
    if(!image||typeof image!=='object'||Array.isArray(image))throw new Error('Chaque image doit avoir une instruction structurée.');
    const id=image.id||`IMG-${String(index+1).padStart(2,'0')}`;
    if(!/^[A-Za-z0-9][A-Za-z0-9_-]{0,39}$/u.test(id)||ids.has(id))throw new Error('Identifiants d’images distincts et simples requis.');ids.add(id);
    return {id,prompt:text(image.prompt,`images[${index}].prompt`,6000)};
  });
  if(job.reference_instructions!==undefined&&!Array.isArray(job.reference_instructions))throw new Error('reference_instructions doit être une liste.');
  const references=(job.reference_instructions||[]).map((value,index)=>text(value,`reference_instructions[${index}]`,2000));
  if(references.length>12)throw new Error('Références trop nombreuses; préciser au plus douze rôles.');
  const prompt=[
    `TRAVAIL ${text(job.job_id,'job_id',100)} — LOT DE ${images.length} IMAGES`,
    `Créer exactement ${images.length} images distinctes, chacune dans un fichier séparé, au format ${job.aspect_ratio}. Génération d’images uniquement.`,
    'Ne pas assembler les images en planche contact ou en collage. Les identifiants ci-dessous sont des noms de résultat, jamais du texte à dessiner dans les images.',
    `DIRECTION COMMUNE\n${style}`,
    references.length?`RÉFÉRENCES À JOINDRE ET RÔLES\n${references.map((r,i)=>`${i+1}. ${r}`).join('\n')}`:'RÉFÉRENCES\nAucune référence jointe pour ce lot.',
    `IMAGES À PRODUIRE\n${images.map(image=>`${image.id}\n${image.prompt}`).join('\n\n')}`,
    `CONTRÔLE\nConserver le ratio et la direction commune. Produire une sortie pour chaque identifiant : ${images.map(i=>i.id).join(', ')}. Signaler un résultat manquant ou une limite au lieu de prétendre avoir livré le lot complet.`,
  ].join('\n\n');
  return {schema_version:1,format:'track-content-flow-batch-plan-v1',job_id:job.job_id,desktop_project_id:job.desktop_project_id,flow_project_url:url.origin+url.pathname,count:images.length,expected_ids:images.map(i=>i.id),aspect_ratio:job.aspect_ratio,requires_agent_mode:images.length>1,reference_roles_to_verify:references,generation_submitted:false,prompt};
}
