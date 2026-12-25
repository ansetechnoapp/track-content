/** Feuille de style de la scène, injectée à l’identique dans l’aperçu et dans la page d’export. */
import { QUIZ_CSS } from './quizAndPatterns';

/** Une seule pile de polices : les métriques ne dépendent ni du thème ni de la surface. */
export const STAGE_FONT = "'TC Stage','Segoe UI',Arial,sans-serif";
/** Fond de la scène quand aucun plan ne la couvre. */
export const STAGE_BACKGROUND = '#0d0f14';

const face = (weights: string, local: string) =>
  `@font-face{font-family:'TC Stage';font-weight:${weights};font-style:normal;src:local('${local}'),local('Arial')}`;

export const STAGE_CSS = [
  face('100 450', 'Segoe UI'),
  face('451 650', 'Segoe UI Semibold'),
  face('651 850', 'Segoe UI Bold'),
  face('851 950', 'Segoe UI Black'),
  '.stage-logical-root{position:absolute;left:0;top:0;transform-origin:0 0;overflow:hidden;-webkit-font-smoothing:antialiased;text-rendering:geometricPrecision;text-transform:none;letter-spacing:normal;line-height:normal}',
  '.stage-logical-root .tc-media{position:absolute;inset:0;width:100%;height:100%;object-fit:contain;transform-origin:center center}',
  '.stage-logical-root .tc-media.cover{object-fit:cover}',
  '.stage-logical-root .tc-media-blur{position:absolute;left:-16px;top:-16px;width:calc(100% + 32px);height:calc(100% + 32px);object-fit:cover;filter:blur(22px) brightness(0.65)}',
  '.stage-logical-root canvas.stage-webgl-canvas{position:absolute;inset:0;width:100%;height:100%;pointer-events:none}',
  QUIZ_CSS,
].join('\n');

export function ensureStageCss(doc: Document): void {
  if (doc.getElementById('tc-stage-css')) return;
  const style = doc.createElement('style');
  style.id = 'tc-stage-css';
  style.textContent = STAGE_CSS;
  doc.head.appendChild(style);
}
