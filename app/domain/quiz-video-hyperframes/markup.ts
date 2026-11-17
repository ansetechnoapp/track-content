import { getQuizVideoCountry, type QuizVideoDraft, type QuizVideoTemplate } from "../quiz-video.ts";

function esc(value: string): string {
  return value.replace(/[&<>"']/gu, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c] || c);
}

export function buildQuizVideoMarkup(draft: QuizVideoDraft, template: QuizVideoTemplate): string {
  const country = getQuizVideoCountry(draft.countryId);
  const pattern = country.flagPattern;
  const flagBackground = pattern === "ghana" ? "linear-gradient(#d64a51 0 33.33%,#f3c84b 33.33% 66.66%,#3caa6d 66.66%)"
    : pattern === "senegal" ? "linear-gradient(90deg,#158447 0 33.33%,#f4d83d 33.33% 66.66%,#d9474f 66.66%)"
      : "linear-gradient(90deg,#16834b 0 33.33%,#f7f7ef 33.33% 66.66%,#16834b 66.66%)";
  const starColor = pattern === "ghana" ? "#182033" : "#158447";
  const options = draft.options.slice(0, 3).map((option, index) =>
    "<div class=\"qvh-choice flex min-h-[108px] items-center gap-5 rounded-3xl border-2 px-6\" data-choice-index=\"" + index + "\" style=\"border-color:#f7fbff25;background:#101d2f;box-shadow:0 10px 24px rgba(0,0,0,.12);opacity:0;transform:translateY(26px) scale(.96)\">"
    + "<span class=\"qvh-choice-letter grid h-[58px] w-[58px] shrink-0 place-items-center rounded-2xl text-[29px] qvh-font-950\" style=\"background:#14263a;color:#f7fbff\">" + String.fromCharCode(65 + index) + "</span>"
    + "<span class=\"flex-1 text-[31px] qvh-font-850 qvh-letter-minus-04 text-[#f7fbff]\">" + esc(option) + "</span>"
    + "<span class=\"qvh-choice-check w-[42px] text-right text-[34px] font-black text-[#48d597]\"></span></div>").join("");
  return [
    "<div class=\"relative h-full w-full overflow-hidden\" style=\"font-family:Arial,Helvetica,sans-serif;background:", esc(template.backgroundColor), ";color:#f7fbff;--quiz-accent:", esc(template.accentColor), "\">",
    "<div data-qvh-grid class=\"qvh-grid absolute inset-0\" style=\"opacity:", template.animationVariant === "scanner-reveal" ? ".15" : ".1", ";transform:translate(12px,-12px)\"></div>",
    "<div class=\"absolute -right-[240px] -top-[280px] h-[720px] w-[720px] rounded-full\" style=\"background:radial-gradient(circle,", esc(template.accentColor), "22 0%,transparent 68%)\"></div>",
    "<div class=\"absolute -bottom-[300px] -left-[260px] h-[620px] w-[620px] rounded-full\" style=\"background:radial-gradient(circle,", esc(template.secondaryColor), "20 0%,transparent 68%)\"></div>",
    "<div class=\"absolute inset-0 flex flex-col px-[76px] pb-[64px] pt-[70px]\">",
    "<div data-qvh-header class=\"flex items-center justify-between\" style=\"opacity:0;transform:translateY(-18px)\"><div class=\"flex items-center gap-3\"><span class=\"h-4 w-4 rounded-full\" style=\"background:", esc(template.accentColor), ";box-shadow:0 0 0 7px ", esc(template.accentColor), "18\"></span><span class=\"text-[21px] qvh-font-950 tracking-[2.2px]\" style=\"color:", esc(template.accentColor), "\">QUIZ EXPRESS</span></div><span class=\"rounded-full border px-4 py-2 text-[17px] qvh-font-850 qvh-letter-1 text-[#9ab0c4]\" style=\"border-color:#f7fbff33\">01 / 01</span></div>",
    "<div data-qvh-question class=\"mt-[42px]\" style=\"opacity:0;transform:translateY(28px)\"><div class=\"text-[18px] font-black tracking-[1.8px]\" style=\"color:", esc(template.accentColor), "\">", esc(template.subjectLabel), "</div><div class=\"mt-[14px] max-w-[900px] text-[61px] qvh-font-950 leading-[1.03] tracking-[-2.2px]\">", esc(draft.question), "</div></div>",
    "<div data-qvh-flag-wrap class=\"mt-[38px] flex justify-center\" style=\"opacity:0;transform:translateY(24px)\"><div data-qvh-flag class=\"relative h-[430px] w-[820px] overflow-hidden rounded-[34px] border-2\" style=\"border-color:", esc(template.accentColor), "88;background:#f7f7f2;box-shadow:0 26px 70px rgba(0,0,0,.28),0 0 0 10px ", esc(template.accentColor), "0b;transform:scale(.96)\"><div class=\"absolute inset-0\" style=\"background:", flagBackground, "\"></div><div class=\"absolute inset-0\" style=\"background:linear-gradient(120deg,rgba(255,255,255,.24),transparent 38%,rgba(0,0,0,.13))\"></div>",
    pattern === "nigeria" ? "" : "<div class=\"qvh-star absolute left-1/2 top-1/2 h-[108px] w-[108px] -translate-x-1/2 -translate-y-1/2\" style=\"background:" + starColor + ";filter:drop-shadow(0 4px 4px rgba(0,0,0,.16))\"></div>",
    "<div class=\"absolute left-6 top-[22px] rounded-full bg-[#08111f]/80 px-[15px] py-[10px] text-[17px] font-black qvh-letter-15 text-[#f7fbff]\">INDICE VISUEL</div><div data-qvh-reveal-outline class=\"absolute inset-0 rounded-[34px] border-[6px]\" style=\"border-color:#48d597;box-shadow:inset 0 0 34px #48d59766;opacity:0\"></div></div></div>",
    "<div data-qvh-instruction class=\"mt-7 text-center text-[21px] qvh-font-750 text-[#9ab0c4]\" style=\"opacity:0\">Observe les couleurs et choisis une réponse</div>",
    "<div data-qvh-options class=\"mt-5 grid gap-4\" style=\"opacity:0\">", options, "</div>",
    "<div data-qvh-timer class=\"mt-7 flex items-center gap-[18px]\" style=\"opacity:0\"><div class=\"h-3 flex-1 overflow-hidden rounded-full bg-white/10\"><div data-qvh-timer-fill class=\"h-full rounded-full\" style=\"width:100%;background:linear-gradient(90deg,", esc(template.accentColor), ",", esc(template.secondaryColor), ")\"></div></div><span data-qvh-countdown class=\"text-[22px] qvh-font-950\" style=\"color:", esc(template.accentColor), "\">03</span></div>",
    "<div class=\"mt-auto min-h-[164px]\"><div data-qvh-wait-card class=\"flex items-center justify-between rounded-[26px] border-2 px-[26px] py-[22px]\" style=\"border-color:#f7fbff20;background:#101d2fcc;opacity:0;transform:translateY(24px)\"><span class=\"text-[22px] qvh-font-750 text-[#9ab0c4]\">Ta réponse&nbsp;?</span><span class=\"text-[20px] font-black\" style=\"color:", esc(template.accentColor), "\">Le résultat arrive ensuite</span></div>",
    "<div data-qvh-answer-card class=\"rounded-[26px] border-2 px-[26px] py-[22px]\" style=\"border-color:#48d597;background:#48d59712;box-shadow:0 0 0 8px #48d5970b;opacity:0;transform:translateY(24px)\"><div class=\"text-[20px] qvh-font-950 tracking-[1.6px] text-[#48d597]\">BONNE RÉPONSE · <span data-qvh-answer>", esc(draft.options[draft.correctIndex] || draft.options[0] || "Réponse").toUpperCase(), "</span></div><div data-qvh-explanation class=\"mt-[10px] text-[23px] font-bold leading-[1.25] text-[#f7fbff]\" style=\"transform:scale(.97);transform-origin:left center\">", esc(draft.explanation), "</div></div></div>",
    "<div data-qvh-cta class=\"mt-6 flex items-center gap-[14px]\" style=\"opacity:0\"><div class=\"h-[7px] flex-1 overflow-hidden rounded-full bg-white/10\"><div data-qvh-progress class=\"h-full rounded-full\" style=\"width:0;background:", esc(template.accentColor), "\"></div></div><span class=\"text-[20px] qvh-font-850 text-[#9ab0c4]\">Tu avais bon&nbsp;? Commente A, B ou C</span></div>",
    "</div></div>",
  ].join("");
}
