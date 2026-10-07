import { CODEX_TRAINING_COLORS, CODEX_TRAINING_SCENES, CODEX_HOOK_FILES } from "./data.ts";
import { codexTrainingSceneStartFrame } from "./timing.ts";
import { CODEX_TRAINING_HYPERFRAMES } from "./types.ts";

function esc(value: string): string {
  return value.replace(/[&<>"']/gu, (char) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", "\"": "&quot;", "'": "&#39;" })[char] ?? char);
}

function spanLabel(text: string, extra = ""): string {
  return `<div class="codex-label ${extra}">${esc(text)}</div>`;
}

function card(content: string, accent: string, classes: string, delay: number, extra = "", dataAttributes = ""): string {
  return `<div class="codex-card absolute overflow-hidden ${classes} ${extra}" style="--accent:${accent}" data-reveal="${delay}" ${dataAttributes}>${content}</div>`;
}

function hookArt(accent: string): string {
  const files = CODEX_HOOK_FILES.map((file, index) => card(
    `<div class="flex h-full items-center gap-[14px]"><div class="grid h-[50px] w-[42px] place-items-center rounded-[10px] border-2 text-[20px] font-black" style="border-color:${file.tint};color:${file.tint}">▤</div><div class="text-[24px] font-[750] text-[#F4F6FC]">${esc(file.name)}</div></div>`,
    file.tint,
    "left-0 top-0 h-[122px] w-[330px] px-[38px] py-[29px] codex-hook-file",
    file.delay,
    "",
    `data-x="${file.x}" data-y="${file.y}" data-rotate="${index % 2 ? 3 : -3}"`,
  )).join("");
  return `<div class="absolute left-[312px] top-[182px] h-[395px] w-[395px] rounded-full border-2" style="border-color:${accent}55;box-shadow:0 0 90px ${accent}20" data-hook-pulse></div>
    <div class="absolute left-[363px] top-[232px] h-[294px] w-[294px] rounded-full border-2 border-dashed" style="border-color:${accent}99" data-hook-orbit></div>
    ${files}
    ${card(`${spanLabel("OBJECTIF", "!text-[24px]")}<div class="mt-[23px] text-[36px] font-extrabold leading-[1.12] text-[#F4F6FC]">Faire avancer<br>le projet</div><div class="absolute bottom-[23px] right-[26px] grid h-[46px] w-[46px] place-items-center rounded-full text-[28px] font-black text-[#0A1020]" style="background:${accent}">↗</div>`, accent, "left-[340px] top-[278px] h-[235px] w-[345px] border-[color-mix(in_srgb,var(--accent)_53%,transparent)] bg-[linear-gradient(145deg,#172C41,#102033)] px-[39px] pb-[24px] pt-[34px]", 14, "codex-card-accent")}`;
}

function contextArt(accent: string): string {
  const files = ["src/", "app/page.tsx", "components/", "button.tsx", "package.json"];
  const code = ["export function SearchPanel() {", "  const [query, setQuery] = useState(\"\");", "  return <Panel title=\"Projects\">", "    <ProjectList filter={query} />", "  </Panel>;", "}"];
  return `<div class="codex-browser absolute left-[62px] top-[84px] h-[670px] w-[956px] overflow-hidden" data-reveal="8">
      <div class="flex h-[66px] items-center gap-[11px] border-b border-[rgba(222,232,255,0.14)] bg-[rgba(255,255,255,0.035)] px-[24px]"><i class="h-[12px] w-[12px] rounded-full bg-[#FF807F]"></i><i class="h-[12px] w-[12px] rounded-full bg-[#FFC861]"></i><i class="h-[12px] w-[12px] rounded-full bg-[#61DCA5]"></i><div class="ml-auto text-[17px] font-extrabold tracking-[2px] text-[#9EABC4]">ILLUSTRATION</div></div>
      <div class="flex h-[604px]"><div class="w-[338px] border-r border-[rgba(222,232,255,0.14)] p-[22px]"><div class="mb-[16px] ml-[5px] mt-[4px] text-[22px] font-extrabold text-[#9EABC4]">PROJET OUVERT</div>
      ${files.map((file, i) => `<div class="context-file mb-[6px] flex h-[68px] items-center rounded-[14px] border px-[15px] text-[22px] ${i === 0 ? "codex-active font-extrabold" : "border-transparent font-semibold text-[#9EABC4]"}" data-index="${i}" style="${i === 0 ? `--accent:${accent}` : ""}"><span class="mr-[13px] ${i === 0 ? "text-[#A792FF]" : "text-[#687793]"}">${i === 0 || i === 2 ? "▸" : "▤"}</span>${esc(file)}</div>`).join("")}</div>
      <div class="flex-1 px-[24px] pb-[25px] pt-[25px]"><div class="mb-[25px] flex items-center justify-between"><div class="text-[24px] font-extrabold text-[#F4F6FC]">app/page.tsx</div><div class="rounded-[30px] px-[15px] py-[9px] text-[16px] font-black tracking-[1.3px]" style="background:${accent}20;color:${accent}">DOSSIER SÉLECTIONNÉ</div></div>
      ${code.map((line, i) => `<div class="flex h-[62px] items-center gap-[19px] border-b border-[rgba(255,255,255,0.035)] font-mono text-[20px] ${i === 0 ? "text-[#A792FF]" : "text-[#B4C0D7]"}" data-code-line="${i}"><span class="w-[25px] text-right text-[#61708C]">${i + 1}</span>${esc(line)}</div>`).join("")}</div></div>
      <div class="absolute bottom-[-79px] left-[33px] text-[22px] text-[#9EABC4]">Le dossier donne à Codex un point de départ clair.</div></div>`;
}

function promptArt(accent: string): string {
  const cards = [
    { title: "OBJECTIF", text: "Ajouter une recherche", color: "#55E6D2", x: 57, delay: 5 },
    { title: "CONTEXTE", text: "Dans la liste des projets", color: "#A792FF", x: 370, delay: 17 },
    { title: "LIMITES", text: "Garder le style existant", color: "#D8FF5C", x: 683, delay: 29 },
  ];
  return `${cards.map((item) => card(`${spanLabel(item.title)}<div class="mt-[19px] text-[28px] font-extrabold leading-[1.18] text-[#F4F6FC]">${esc(item.text)}</div>`, item.color, "absolute left-0 top-[100px] h-[202px] w-[290px] px-[34px] pb-[20px] pt-[28px] codex-prompt-card", item.delay, "", `data-x="${item.x}"`)).join("")}
    <div class="absolute left-[195px] top-[331px] h-[113px] w-[690px] rounded-t-[28px] border-x-[3px] border-t-[3px]" style="border-color:${accent}66"></div>
    ${card(`${spanLabel("TA DEMANDE", "!text-[24px]")}<div class="mt-[21px] text-[34px] font-bold leading-[1.32] text-[#F4F6FC]">Ajoute une recherche à la liste des projets.<br><span class="text-[#C2CEE2]">Garde le style déjà en place.</span><span class="text-[#D8FF5C]" data-prompt-caret> ▍</span></div>`, accent, "left-[115px] top-[451px] h-[258px] w-[850px] px-[42px] pb-[25px] pt-[29px]", 39, "codex-card-accent")}
    <div class="absolute left-[440px] top-[722px] flex items-center gap-[14px] text-[20px] font-bold text-[#9EABC4]"><span class="text-[32px]" style="color:${accent}">✦</span>Une demande précise réduit les allers-retours.</div>`;
}

function planArt(accent: string): string {
  const steps = ["Comprendre le besoin", "Repérer les fichiers", "Proposer les étapes"];
  return `<div class="absolute left-[78px] top-[52px] flex h-[100px] w-[287px] items-center justify-center rounded-[28px] border bg-[rgba(85,230,210,0.09)] font-mono text-[36px] font-black" style="border-color:${accent}77;color:${accent}" data-reveal="6">/plan <span class="ml-[8px] text-[#F4F6FC]">↵</span></div>
    <div class="absolute left-[222px] top-[183px] h-[425px] w-[4px]" style="background:linear-gradient(${accent},rgba(85,230,210,.08))"></div>
    ${steps.map((step, i) => card(`<div class="absolute left-[-1px] top-[33px] grid h-[62px] w-[62px] place-items-center rounded-full border-[4px] border-[#10182A] bg-[#202D47] text-[25px] font-black text-[#9EABC4]" data-step-icon="${i}">0${i + 1}</div>${spanLabel(`ÉTAPE 0${i + 1}`)}<div class="mt-[10px] text-[30px] font-extrabold text-[#F4F6FC]">${esc(step)}</div><div class="absolute right-[28px] top-[53px] hidden text-[20px] font-extrabold" style="color:${accent}" data-step-ready="${i}">PRÊTE</div>`, "#667490", "absolute left-[98px] top-0 h-[132px] w-[876px] px-[79px] pb-[20px] pt-[24px] codex-plan-step", 16 + i * 18, "", `data-top="${184 + i * 171}" data-plan-index="${i}"`)).join("")}
    <div class="absolute right-[93px] top-[688px] text-[20px] font-bold text-[#9EABC4]">Tu peux corriger le plan avant de continuer.</div>`;
}

function workArt(accent: string): string {
  const files = ["app/page.tsx", "components/list.tsx", "styles.css"];
  return `${card(`${spanLabel("FICHIERS CONCERNÉS", "!text-[21px]")}${files.map((file, i) => `<div class="work-file mt-[15px] flex h-[72px] items-center rounded-[16px] border px-[16px] text-[20px] font-bold ${i === 0 ? "codex-active border-[rgba(85,230,210,0.4)]" : "border-[rgba(222,232,255,0.14)] bg-[rgba(255,255,255,0.025)] text-[#9EABC4]"}" data-index="${i}" style="${i === 0 ? `--accent:${accent}` : ""}"><span class="mr-[12px]" style="color:${i === 0 ? accent : "#667490"}">▤</span>${esc(file)}</div>`).join("")}`, accent, "left-[45px] top-[132px] h-[412px] w-[390px] px-[35px] pb-[20px] pt-[28px]", 9)}
    <div class="absolute left-[434px] top-[330px] text-[50px] font-black" style="color:${accent}" data-reveal="28">→</div>
    ${card(`${spanLabel("PROPOSITION DE CHANGEMENT", "!text-[21px] !text-[#73E5A3]")}<div class="codex-mono mt-[23px] text-[19px] leading-[1.8] text-[#9EABC4]"><div class="text-[#FF7F8C]">− const items = projects;</div><div class="text-[#73E5A3]">+ const visible = projects.filter(...);</div><div>  return visible.map(project =&gt;</div><div class="text-[#73E5A3]">+   &lt;ProjectCard key=... /&gt;</div><div>  );</div></div><div class="absolute bottom-[24px] left-[41px] right-[25px] flex h-[65px] items-center rounded-[16px] bg-[rgba(115,229,163,0.09)] pl-[19px] text-[19px] font-extrabold text-[#73E5A3]">Résumé clair · fichiers visibles</div>`, "#73E5A3", "left-[510px] top-[77px] h-[534px] w-[523px] px-[40px] pb-[25px] pt-[30px]", 31)}
    <div class="absolute left-[181px] top-[593px] w-[710px] text-center text-[26px] font-extrabold text-[#F4F6FC]">Les propositions restent lisibles et à relire.</div>`;
}

function adjustArt(accent: string): string {
  return `<div class="absolute left-[310px] top-[155px] h-[455px] w-[455px] rounded-full border-2 border-dashed" style="border-color:${accent}77" data-adjust-orbit></div><div class="absolute left-[459px] top-[17px] grid h-[156px] w-[156px] place-items-center rounded-full text-[69px] font-black text-[#0A1020]" style="background:${accent};box-shadow:0 0 70px ${accent}66">↻</div>
    ${card(`${spanLabel("CORRECTION CIBLÉE", "!text-[21px]")}<div class="mt-[21px] text-[30px] font-extrabold leading-[1.2] text-[#F4F6FC]">Réduis la taille du titre.</div><div class="mt-[11px] text-[22px] text-[#9EABC4]">Change une chose à la fois.</div>`, accent, "left-[67px] top-[113px] h-[207px] w-[590px] px-[39px] pb-[20px] pt-[27px]", 7)}
    ${card(`${spanLabel("À CONSERVER", "!text-[21px] !text-[#D8FF5C]")}<div class="mt-[21px] text-[29px] font-extrabold leading-[1.2] text-[#F4F6FC]">Garde la recherche telle quelle.</div><div class="mt-[11px] text-[22px] text-[#9EABC4]">Le comportement fonctionne déjà.</div>`, "#D8FF5C", "left-[430px] top-[319px] h-[203px] w-[564px] px-[39px] pb-[20px] pt-[27px]", 20)}
    <div class="absolute left-[267px] top-[580px] flex h-[76px] w-[546px] items-center justify-center gap-[16px] rounded-full border text-[24px] font-extrabold text-[#F4F6FC]" style="border-color:${accent}55;background:${accent}18" data-reveal="34"><span class="text-[31px]" style="color:${accent}">↗</span>Une instruction précise, un résultat plus net.</div>`;
}

function reviewArt(accent: string): string {
  const checks = ["Le résumé correspond à la demande", "Les fichiers modifiés sont attendus", "Le diff ne contient rien d’inutile"];
  const bars = [260, 215, 300, 180, 240];
  return `${card(`${spanLabel("AVANT", "!text-[#FF7F8C]")}${bars.map((width, i) => `<div class="mt-[27px] h-[28px] rounded-[6px]" style="width:${width}px;background:${i === 2 ? "rgba(255,127,140,.33)" : "rgba(230,237,255,.16)"}"></div>`).join("")}<div class="absolute bottom-[20px] left-[39px] text-[19px] font-extrabold text-[#FF7F8C]">UNE LIGNE À REVOIR</div>`, "#FF7F8C", "left-[48px] top-[114px] h-[412px] w-[432px] px-[36px] pb-[22px] pt-[27px]", 6)}
    <div class="absolute left-[484px] top-[281px] grid h-[87px] w-[107px] place-items-center text-[58px] font-black" style="color:${accent}">→</div>
    ${card(`${spanLabel("APRÈS · DIFF", "!text-[#73E5A3]")}${bars.map((width, i) => `<div class="mt-[27px] h-[28px] rounded-[6px]" style="width:${width}px;background:${i === 2 || i === 3 ? "rgba(115,229,163,.47)" : "rgba(230,237,255,.16)"}"></div>`).join("")}<div class="absolute bottom-[20px] left-[39px] text-[19px] font-extrabold text-[#73E5A3]">CHANGEMENTS VISIBLES</div>`, "#73E5A3", "left-[600px] top-[114px] h-[412px] w-[432px] px-[36px] pb-[22px] pt-[27px]", 18)}
    <div class="absolute left-[58px] right-[58px] top-[560px] flex h-[147px] gap-[12px]">${checks.map((text, i) => `<div class="review-check flex-1 rounded-[20px] border border-[rgba(222,232,255,0.14)] bg-[rgba(255,255,255,0.025)] px-[15px] py-[19px] text-center text-[19px] font-bold leading-[1.25] text-[#9EABC4]" data-check="${i}" data-reveal="${30 + i * 11}"><div class="mb-[10px] text-[29px] text-[#667490]" data-check-icon>○</div>${esc(text)}</div>`).join("")}</div>`;
}

function closeArt(accent: string): string {
  const steps = [
    { word: "VÉRIFIE", icon: "✓", x: 84, y: 164, color: "#55E6D2" },
    { word: "DÉCIDE", icon: "◆", x: 530, y: 57, color: "#A792FF" },
    { word: "AJUSTE", icon: "↻", x: 632, y: 535, color: "#D8FF5C" },
  ];
  return `<div class="absolute left-[280px] top-[121px] h-[509px] w-[509px] rounded-full border-[3px]" style="border-color:${accent}80;box-shadow:0 0 75px ${accent}20" data-close-pulse></div><div class="absolute left-[340px] top-[181px] h-[389px] w-[389px] rounded-full border-2 border-dashed" style="border-color:${accent}88" data-close-orbit></div>
    ${steps.map((step, i) => `<div class="absolute flex h-[127px] w-[325px] items-center gap-[17px] rounded-[25px] border bg-[#121D30] px-[26px] text-[25px] font-black text-[#F4F6FC] shadow-[0_20px_55px_rgba(0,0,0,.28)]" style="left:${step.x}px;top:${step.y}px;--accent:${step.color};border-color:${step.color}66" data-reveal="${8 + i * 13}"><span class="grid h-[55px] w-[55px] place-items-center rounded-full text-[28px] text-[#0A1020]" style="background:${step.color}">${step.icon}</span>${step.word}</div>`).join("")}
    <div class="absolute left-[269px] top-[279px] grid h-[208px] w-[543px] place-items-center rounded-[35px] border px-[18px] text-center text-[43px] font-black leading-[1.12] text-[#F4F6FC]" style="background:linear-gradient(145deg,#172944,#101B30);border-color:${accent}90;box-shadow:0 0 90px ${accent}24" data-reveal="4">Le prochain pas<br><span style="color:${accent}">reste le tien.</span></div>`;
}

function sceneArt(kind: string, accent: string): string {
  if (kind === "hook") return hookArt(accent);
  if (kind === "context") return contextArt(accent);
  if (kind === "prompt") return promptArt(accent);
  if (kind === "plan") return planArt(accent);
  if (kind === "work") return workArt(accent);
  if (kind === "adjust") return adjustArt(accent);
  if (kind === "review") return reviewArt(accent);
  return closeArt(accent);
}

export function buildCodexTrainingMarkup(): string {
  const sceneFrames = CODEX_TRAINING_HYPERFRAMES.sceneFrames;
  let startFrame = 0;
  const scenes = CODEX_TRAINING_SCENES.map((scene, index) => {
    const from = startFrame;
    startFrame += sceneFrames[index];
    const revealTitle = 3;
    const titleFont = scene.title.includes("\n") ? "text-[82px]" : "text-[69px]";
    return `<section class="codex-scene clip absolute inset-0 h-full w-full overflow-hidden ${index === 0 ? "" : "hidden"}" style="--accent:${scene.accent}" data-scene="${index}" data-from="${from}" data-start="${codexTrainingSceneStartFrame(index) / CODEX_TRAINING_HYPERFRAMES.fps}" data-duration="${sceneFrames[index] / CODEX_TRAINING_HYPERFRAMES.fps}">
      <div class="codex-grid absolute inset-0 opacity-[0.18]"></div><div class="absolute left-[-230px] top-[530px] h-[580px] w-[580px] rounded-full blur-[60px]" style="background:${scene.accent}12"></div><div class="absolute right-[-260px] top-[745px] h-[620px] w-[620px] rounded-full bg-[rgba(148,124,255,0.09)] blur-[70px]"></div>
      <div class="absolute left-[65px] top-[62px] flex items-center gap-[16px]"><div class="grid h-[45px] w-[45px] place-items-center rounded-[14px] text-[26px] font-black text-[#0A1020] shadow-[0_0_32px_rgba(85,230,210,0.27)]" style="background:${scene.accent}">✦</div><div class="text-[24px] font-black tracking-[2.4px] text-[#F4F6FC]">CODEX <span class="font-semibold text-[#9EABC4]">· GUIDE EXPRESS</span></div></div>
      <div class="absolute right-[66px] top-[75px] text-[20px] font-black tracking-[2px]" style="color:${scene.accent}" data-timecode>00:${String(index * 8).padStart(2, "0")}</div>
      <div class="absolute left-[65px] right-[65px] top-[147px] h-[8px] rounded-[8px] bg-[rgba(220,232,255,0.12)]"><div class="codex-progress relative w-0" data-progress></div><div class="codex-progress-dot absolute top-1/2 h-[18px] w-[18px] -translate-y-1/2 rounded-full" data-progress-dot></div></div>
      <div class="absolute left-[66px] right-[66px] top-[197px] h-[239px]" data-title data-reveal="${revealTitle}"><div class="mb-[18px] text-[20px] font-black tracking-[3px]" style="color:${scene.accent}">${esc(scene.kicker)}</div><div class="codex-title max-w-[965px] ${titleFont} font-black leading-[1.04] tracking-[-2.6px] text-[#F4F6FC]">${esc(scene.title)}</div></div>
      <div class="absolute left-[28px] right-[28px] top-[470px] h-[773px]" data-art>${sceneArt(scene.kind, scene.accent)}</div>
      <div class="codex-caption codex-reveal absolute bottom-[157px] left-[66px] right-[66px] flex min-h-[196px] items-center rounded-[25px] px-[33px] py-[22px]" data-reveal="9"><div class="absolute bottom-[24px] left-0 top-[24px] w-[6px] rounded-full" style="background:${scene.accent}"></div><div class="text-[35px] font-semibold leading-[1.25] text-[#F4F6FC]">${esc(scene.caption)}</div></div>
      <div class="absolute bottom-[62px] left-[68px] text-[19px] font-extrabold tracking-[2px] text-[#9EABC4]">FORMATION · PRISE EN MAIN</div><div class="absolute bottom-[61px] right-[68px] text-[20px] font-black tracking-[2px]" style="color:${scene.accent}">${String(index + 1).padStart(2, "0")} / 08</div>
    </section>`;
  }).join("");
  return `<main id="codex-stage" class="relative h-full w-full overflow-hidden codex-stage" style="width:${CODEX_TRAINING_HYPERFRAMES.width}px;height:${CODEX_TRAINING_HYPERFRAMES.height}px;color:${CODEX_TRAINING_COLORS.white}">${scenes}</main>`;
}
