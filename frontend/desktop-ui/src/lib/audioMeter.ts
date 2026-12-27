/**
 * Mesures réelles du mix entendu dans l'aperçu — Vue 5 (`audio_workshop`).
 *
 * Le processus `--ui=v2` (`src/ui_v2/mod.rs`) n'héberge pas le moteur de
 * lecture natif : `Engine::meter_readout()` n'existe pas dans ce processus,
 * donc `studio.audio.meter` répond honnêtement « indisponible ». La seule
 * source réellement mesurable côté UI v2 est le média joué par l'aperçu
 * Chromium : ce module y branche un `AnalyserNode` (pondération K ITU-R
 * BS.1770) et produit des valeurs mesurées.
 *
 * Aucune valeur n'est simulée : hors lecture active, `reading()` renvoie
 * `null` et la console affiche « — ».
 */

const BS1770_OFFSET = -0.691;
const MOMENTARY_WINDOW_S = 0.4;
const SHORT_TERM_WINDOW_S = 3;
/** Porte absolue BS.1770 : les blocs sous −70 LUFS ne comptent pas. */
const ABSOLUTE_GATE_MEAN_SQUARE = 10 ** ((-70 + 0.691) / 10);

export interface PreviewMeterReading {
  peakLeft: number;
  peakRight: number;
  rms: number;
  momentaryLufs: number | null;
  shortTermLufs: number | null;
  integratedLufs: number | null;
  phaseCorrelation: number | null;
  sourceCount: number;
}

interface MeterChain {
  element: HTMLMediaElement;
  left: AnalyserNode;
  right: AnalyserNode;
  weighted: AnalyserNode;
}

interface LufsBlock {
  atSeconds: number;
  meanSquare: number;
}

function meanSquare(samples: Float32Array<ArrayBuffer>): number {
  if (samples.length === 0) return 0;
  let sum = 0;
  for (let index = 0; index < samples.length; index += 1) {
    const value = samples[index] ?? 0;
    sum += value * value;
  }
  return sum / samples.length;
}

function peak(samples: Float32Array<ArrayBuffer>): number {
  let maximum = 0;
  for (let index = 0; index < samples.length; index += 1) {
    const value = Math.abs(samples[index] ?? 0);
    if (value > maximum) maximum = value;
  }
  return maximum;
}

function toLufs(value: number | null): number | null {
  if (value === null || !Number.isFinite(value) || value <= 1e-10) return null;
  return BS1770_OFFSET + 10 * Math.log10(value);
}

/**
 * Mesure du mix d'aperçu : crée un `AudioContext` à la première lecture (geste
 * utilisateur), branche chaque élément média dans un graphe de mesure sans
 * altérer le son, puis expose des fenêtres LUFS momentary/short-term/intégrée.
 */
export class PreviewAudioMeter {
  private context: AudioContext | null = null;
  private chains: MeterChain[] = [];
  private buffers = new WeakMap<AnalyserNode, Float32Array<ArrayBuffer>>();
  private blocks: LufsBlock[] = [];
  private integratedSum = 0;
  private integratedCount = 0;

  /** Nombre d'éléments média réellement mesurés. */
  get sourceCount(): number {
    return this.chains.length;
  }

  /**
   * Branche tous les éléments média de `root` qui ne le sont pas encore.
   * Retourne le nombre d'éléments mesurés.
   */
  attach(root: ParentNode): number {
    const context = this.ensureContext();
    if (!context) return this.chains.length;
    const elements = Array.from(root.querySelectorAll<HTMLMediaElement>('video, audio'));
    for (const element of elements) {
      if (this.chains.some((chain) => chain.element === element)) continue;
      this.attachElement(context, element);
    }
    return this.chains.length;
  }

  /** Coupe la mesure : plus aucune valeur n'est produite ensuite. */
  detach(): void {
    for (const chain of this.chains) {
      try {
        chain.left.disconnect();
        chain.right.disconnect();
        chain.weighted.disconnect();
      } catch {
        // Un nœud déjà déconnecté ne doit pas interrompre le nettoyage.
      }
    }
    this.chains = [];
    this.blocks = [];
    this.integratedSum = 0;
    this.integratedCount = 0;
  }

  /** Libère l'AudioContext (démontage de la vue). */
  async dispose(): Promise<void> {
    this.detach();
    const context = this.context;
    this.context = null;
    if (!context) return;
    try {
      await context.close();
    } catch {
      // Le contexte peut déjà être fermé par le navigateur.
    }
  }

  /**
   * Lit les analyseurs et renvoie une mesure réelle, ou `null` si rien n'est
   * mesuré à cet instant.
   */
  reading(): PreviewMeterReading | null {
    if (this.chains.length === 0) return null;
    let peakLeft = 0;
    let peakRight = 0;
    let rmsLeft = 0;
    let rmsRight = 0;
    let weightedMean = 0;
    let active = 0;
    let correlated = 0;
    let leftEnergy = 0;
    let rightEnergy = 0;

    for (const chain of this.chains) {
      if (chain.element.paused || chain.element.ended) continue;
      const leftSamples = this.samples(chain.left);
      const rightSamples = this.samples(chain.right);
      const weightedSamples = this.samples(chain.weighted);
      const currentPeakLeft = peak(leftSamples);
      const currentPeakRight = peak(rightSamples);
      const currentRmsLeft = meanSquare(leftSamples);
      const currentRmsRight = meanSquare(rightSamples);
      peakLeft = Math.max(peakLeft, currentPeakLeft);
      peakRight = Math.max(peakRight, currentPeakRight);
      rmsLeft = Math.max(rmsLeft, currentRmsLeft);
      rmsRight = Math.max(rmsRight, currentRmsRight);
      weightedMean = Math.max(weightedMean, meanSquare(weightedSamples));
      active += 1;

      const length = Math.min(leftSamples.length, rightSamples.length);
      for (let index = 0; index < length; index += 1) {
        const left = leftSamples[index] ?? 0;
        const right = rightSamples[index] ?? 0;
        correlated += left * right;
        leftEnergy += left * left;
        rightEnergy += right * right;
      }
    }

    if (active === 0) return null;

    const nowSeconds = (this.context?.currentTime ?? 0) as number;
    this.blocks.push({ atSeconds: nowSeconds, meanSquare: weightedMean });
    this.blocks = this.blocks.filter(
      (block) => nowSeconds - block.atSeconds <= SHORT_TERM_WINDOW_S,
    );
    if (weightedMean >= ABSOLUTE_GATE_MEAN_SQUARE) {
      this.integratedSum += weightedMean;
      this.integratedCount += 1;
    }

    const momentary = this.windowMeanSquare(nowSeconds, MOMENTARY_WINDOW_S);
    const shortTerm = this.windowMeanSquare(nowSeconds, SHORT_TERM_WINDOW_S);
    const integrated = this.integratedCount > 0 ? this.integratedSum / this.integratedCount : null;
    const correlation =
      leftEnergy > 1e-12 && rightEnergy > 1e-12
        ? correlated / Math.sqrt(leftEnergy * rightEnergy)
        : null;

    return {
      peakLeft,
      peakRight,
      rms: Math.sqrt((rmsLeft + rmsRight) / 2),
      momentaryLufs: toLufs(momentary),
      shortTermLufs: toLufs(shortTerm),
      integratedLufs: toLufs(integrated),
      phaseCorrelation: correlation === null ? null : Math.max(-1, Math.min(1, correlation)),
      sourceCount: active,
    };
  }

  private windowMeanSquare(nowSeconds: number, windowSeconds: number): number | null {
    const window = this.blocks.filter(
      (block) => nowSeconds - block.atSeconds <= windowSeconds,
    );
    if (window.length === 0) return null;
    return window.reduce((total, block) => total + block.meanSquare, 0) / window.length;
  }

  private samples(node: AnalyserNode): Float32Array<ArrayBuffer> {
    let buffer = this.buffers.get(node);
    if (!buffer || buffer.length !== node.fftSize) {
      buffer = new Float32Array(node.fftSize);
      this.buffers.set(node, buffer);
    }
    node.getFloatTimeDomainData(buffer);
    return buffer;
  }

  private ensureContext(): AudioContext | null {
    if (this.context) {
      if (this.context.state === 'suspended') void this.context.resume();
      return this.context;
    }
    if (typeof window === 'undefined') return null;
    const Ctor: typeof AudioContext | undefined =
      window.AudioContext ??
      (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
    if (!Ctor) return null;
    this.context = new Ctor();
    return this.context;
  }

  private attachElement(context: AudioContext, element: HTMLMediaElement): void {
    let source: MediaElementAudioSourceNode;
    try {
      source = context.createMediaElementSource(element);
    } catch {
      // `createMediaElementSource` échoue si l'élément est déjà branché :
      // on ne mesure pas deux fois le même média.
      return;
    }
    const splitter = context.createChannelSplitter(2);
    const left = context.createAnalyser();
    const right = context.createAnalyser();
    left.fftSize = 2048;
    right.fftSize = 2048;

    // Pondération K (ITU-R BS.1770) : pré-filtre en plateau + filtre RLB.
    const shelf = context.createBiquadFilter();
    shelf.type = 'highshelf';
    shelf.frequency.value = 1681.97;
    shelf.gain.value = 3.999;
    shelf.Q.value = 0.7071;
    const highPass = context.createBiquadFilter();
    highPass.type = 'highpass';
    highPass.frequency.value = 38.13;
    highPass.Q.value = 0.5;
    const weighted = context.createAnalyser();
    weighted.fftSize = 2048;

    // Chemin silencieux : les analyseurs doivent être reliés à la destination
    // pour être tirés par le graphe, sans ajouter de son.
    const silent = context.createGain();
    silent.gain.value = 0;

    source.connect(context.destination);
    source.connect(splitter);
    splitter.connect(left, 0);
    splitter.connect(right, 1);
    source.connect(shelf);
    shelf.connect(highPass);
    highPass.connect(weighted);
    weighted.connect(silent);
    silent.connect(context.destination);

    this.chains.push({ element, left, right, weighted });
  }
}
