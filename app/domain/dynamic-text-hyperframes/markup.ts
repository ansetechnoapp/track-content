import type { DynamicTextDraft, DynamicTextTemplate } from "../dynamic-text.ts";
import { dynamicTextAccentColor, dynamicTextSafeColor } from "./timing.ts";
import type { DynamicTextCueWindow } from "./types.ts";

function escapeHtml(value: string): string {
  return value.replace(/[&<>"']/gu, (character) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[character] || character);
}

function zoneStyle(zone: DynamicTextTemplate["safeZone"]): string {
  if (zone === "upper") return "top:260px";
  if (zone === "center") return "top:50%;transform:translateY(-50%)";
  return "bottom:250px";
}

export function buildDynamicTextMarkup(draft: DynamicTextDraft, template: DynamicTextTemplate, cues: DynamicTextCueWindow[]): string {
  const textColor = dynamicTextSafeColor(template);
  const accentColor = dynamicTextAccentColor(draft.accentColor, template);
  const card = template.id === "advice-card";
  const badge = template.id === "cta-final";
  const cardBackground = card ? "#f4f8e9" : badge ? draft.accentColor + "24" : "rgba(7,10,18,.64)";
  const cardBorder = badge ? "2px solid " + draft.accentColor + "aa" : "1px solid rgba(255,255,255,.14)";
  const visibleCues = cues.length ? cues : [{ id: "empty", text: "Votre texte", startFrame: 0, endFrame: 1, role: "normal", emphasis: false }];
  const words = visibleCues.map((cue, index) => "<span class=\"dt-word\" data-cue-index=\"" + index + "\" data-emphasis=\"" + cue.emphasis + "\" data-role=\"" + escapeHtml(cue.role) + "\" hidden>" + escapeHtml(template.id === "hook-impact" ? cue.text.toUpperCase() : cue.text) + "</span>").join(" ");
  const parts = [
    "<div class=\"relative h-full w-full overflow-hidden\" style=\"font-family:Arial,sans-serif;background:radial-gradient(circle at 50% 32%,",
    escapeHtml(draft.accentColor), "42,transparent 38%),linear-gradient(145deg,", escapeHtml(draft.backgroundColor),
    " 0%,#090b12 100%);color:", textColor, "\">",
    "<div data-dt-shine data-layout-allow-overflow class=\"absolute inset-0 opacity-50\" style=\"background:linear-gradient(120deg,transparent 25%,",
    escapeHtml(draft.accentColor), "22 50%,transparent 75%);transform:translateX(-80px)\"></div>",
    "<div data-dt-header class=\"absolute left-[70px] right-[70px] top-[78px] flex items-center justify-between text-[20px] font-extrabold uppercase tracking-[3px] opacity-70\"><span>TRACK / TEXTE DYNAMIQUE</span><span><b data-dt-current>001</b> / <b data-dt-total>",
    String(visibleCues.length).padStart(3, "0"), "</b></span></div>",
    "<div data-dt-zone class=\"absolute left-[55px] right-[55px] flex justify-center px-[15px]\" style=\"", zoneStyle(template.safeZone), "\">",
    "<div data-dt-card class=\"relative grid w-full justify-items-center gap-[18px] px-[34px] py-[28px] shadow-2xl\" style=\"padding:",
    card ? "46px 48px" : "28px 34px", ";border-radius:", card ? "32" : badge ? "24" : "18", "px;background:", cardBackground,
    ";border:", cardBorder, ";box-shadow:", card ? "0 24px 80px rgba(0,0,0,.22)" : "0 18px 60px rgba(0,0,0,.28)",
    "\">",
    card ? "<div data-dt-advice class=\"justify-self-start text-[18px] font-black uppercase tracking-[3px]\" style=\"color:" + escapeHtml(accentColor) + "\">Conseil <span data-dt-advice-index>01</span></div>" : "",
    "<div data-dt-line class=\"max-w-[900px] text-center font-bold leading-[1.08] break-words\" style=\"color:", card ? escapeHtml(template.primaryColor) : textColor,
    ";font-size:", String(template.fontSize), "px;font-weight:", String(template.fontWeight), ";letter-spacing:", String(template.letterSpacing), "px;line-height:1.08\">", words, "</div>",
    template.id === "keyword-punch" ? "<div data-dt-keyword class=\"text-[20px] font-extrabold uppercase tracking-[4px]\" style=\"color:" + escapeHtml(draft.accentColor) + ";opacity:0\">mot important</div>" : "",
    badge ? "<div class=\"text-[18px] font-black uppercase tracking-[3px]\" style=\"color:" + escapeHtml(draft.accentColor) + "\">À toi de jouer</div>" : "",
    "</div></div>",
    draft.showProgress ? "<div class=\"absolute bottom-[96px] left-[70px] right-[70px] h-[8px] overflow-hidden rounded-lg bg-white/20\"><div data-dt-progress class=\"h-full origin-left rounded-lg\" style=\"width:100%;background:" + escapeHtml(draft.accentColor) + ";transform:scaleX(0)\"></div></div>" : "",
    "<div class=\"absolute bottom-[46px] left-[70px] right-[70px] flex justify-between text-[16px] text-white opacity-50\"><span>",
    escapeHtml(template.name), "</span><span>", String(draft.durationSeconds), "s</span></div></div>",
  ];
  return parts.join("");
}
