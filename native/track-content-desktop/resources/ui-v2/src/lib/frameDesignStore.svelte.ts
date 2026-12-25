import { bridge } from './ipc';

export interface FrameLayerGrade {
	brightness: number;
	contrast: number;
	saturation: number;
	blurPx: number;
}

export interface FrameTextSpec {
	content: string;
	fontFamily: string;
	fontSizePx: number;
	colorHex: string;
	backgroundHex?: string | null;
	fontWeight: number;
	align: string;
}

export interface FrameVectorSpec {
	shape: string;
	fillHex?: string | null;
	strokeHex?: string | null;
	strokeWidth: number;
	svgPath?: string | null;
}

export interface FrameComponentSpec {
	componentId: string;
	props: Record<string, unknown>;
	accentHex?: string | null;
	surfaceHex?: string | null;
	textHex?: string | null;
}

export interface FrameLayer {
	layerId: string;
	name: string;
	kind: string;
	role: string;
	zDepth: number;
	visible: boolean;
	locked: boolean;
	opacity: number;
	blendMode: string;
	clipToBelow: boolean;
	behindCharacters: boolean;
	xNorm: number;
	yNorm: number;
	wNorm: number;
	hNorm: number;
	scaleX: number;
	scaleY: number;
	rotationDeg: number;
	assetPath?: string | null;
	maskPath?: string | null;
	text?: FrameTextSpec | null;
	vector?: FrameVectorSpec | null;
	component?: FrameComponentSpec | null;
	grade: FrameLayerGrade;
}

export interface OverscanReport {
	requiredScale: number;
	appliedBackgroundScale: number;
	overscanSafe: boolean;
	maxParallaxShiftPx: number;
}

export interface FrameCanvasDocument {
	schemaVersion: string;
	docId: string;
	projectId: string;
	compositionId: string;
	timecodeUs: number;
	width: number;
	height: number;
	title: string;
	sourceFramePath: string;
	cleanPlatePath?: string | null;
	flowHandoffPath?: string | null;
	visionAnalysisSummary?: string | null;
	strategyUsed: string;
	layers: FrameLayer[];
	cameraPreview: {
		panX: number;
		panY: number;
		zoom: number;
		tiltDeg: number;
		aperture: number;
		focusLayerId?: string | null;
		cameraPreset: string;
	};
	overscan: OverscanReport;
	parallaxGridVerified: boolean;
	lastInspectPath?: string | null;
	materializedClipIds: string[];
	materializedSubprojectId?: string | null;
	revision: number;
}

export interface EditorialComponentInfo {
	id: string;
	labelFr: string;
	descriptionFr: string;
	defaultWNorm: number;
	defaultHNorm: number;
	defaultProps: Record<string, unknown>;
}

export interface FrameStudioProbe {
	zeroLocalAi: boolean;
	zeroCostPolicy: boolean;
	nativeRustReady: boolean;
	googleFlowCefReady: boolean;
	geminiVisionFreeReady: boolean;
	geminiImageApiFreeTierAvailable: boolean;
	recommendedFreeStrategy: string;
	poofCutoutReady: boolean;
	cfFluxReady: boolean;
	cfNeuronsRemainingForImages: number;
	cfSttReservedNeurons: number;
	cloudinaryReady: boolean;
	imagekitReady: boolean;
	cloudinaryTxRemaining: number;
	imagekitUnitsRemaining: number;
	commercialNoticeFr: string;
	summaryFr: string;
}

export interface CreativeCloudStatus {
	providers: {
		id: 'poof' | 'cloudinary' | 'imagekit' | 'cloudflare' | 'gemini';
		label: string;
		configured: boolean;
		source: string;
		maskedHint?: string | null;
	}[];
	quotas: {
		cfNeuronsRemainingForImages: number;
		cfImageMaxNeurons: number;
		cfSttReservedNeurons: number;
		poofCutoutsUsedThisMonth: number;
		poofMonthlyLimit: number;
		cloudinaryTxRemaining: number;
		cloudinarySafeTxLimit: number;
		imagekitUnitsRemaining: number;
		imagekitSafeUnitsLimit: number;
	};
}

export type DecomposeStrategy =
	| 'native_rust'
	| 'google_flow_cef'
	| 'gemini_vision_free'
	| 'auto_cloud_cutout'
	| 'cloudinary_cutout_free'
	| 'imagekit_cutout_free'
	| 'poof_cutout_free'
	| 'gemini_image_paid';

export type EnhanceMode =
	| 'auto_upscale'
	| 'imagekit_upscale'
	| 'imagekit_retouch'
	| 'cloudinary_enhance'
	| 'cloudinary_bg_replace';

class FrameDesignStore {
	probe = $state<FrameStudioProbe | null>(null);
	cloud = $state<CreativeCloudStatus | null>(null);
	documents = $state<FrameCanvasDocument[]>([]);
	activeDoc = $state<FrameCanvasDocument | null>(null);
	components = $state<EditorialComponentInfo[]>([]);
	selectedLayerId = $state<string | null>(null);
	activeTool = $state<'select' | 'wand' | 'eraser' | 'text' | 'rect' | 'arrow'>('select');
	parallaxPreview = $state(false);
	showGridModal = $state(false);
	lastGridReport = $state<{ exposedBorderRatio: number; overscanSafe: boolean; outputPath: string } | null>(null);
	busy = $state(false);
	message = $state<string | null>(null);
	error = $state<string | null>(null);
	private wsUnsub: (() => void) | null = null;

	subscribeEvents() {
		if (this.wsUnsub) return;
		this.wsUnsub = bridge.onEvent((event, payload) => {
			if (event !== 'studio.frame_studio.updated') return;
			const data = payload as { docId?: string; document?: FrameCanvasDocument };
			if (data?.document && (!this.activeDoc || this.activeDoc.docId === data.docId)) {
				this.activeDoc = data.document;
			}
		});
	}

	async selectDocument(docId: string) {
		this.busy = true;
		this.error = null;
		try {
			const res = await bridge.call<{ ok: boolean; document: FrameCanvasDocument }>('studio.frame_studio.get', {
				docId
			});
			if (res?.ok) {
				this.activeDoc = res.document;
				this.selectedLayerId = res.document.layers[0]?.layerId ?? null;
			}
		} catch (e) {
			this.error = String(e);
		} finally {
			this.busy = false;
		}
	}

	async importLayers(cleanPlatePath: string, layerPaths: string[], autoChromaKey = false) {
		if (!this.activeDoc) return;
		this.busy = true;
		this.error = null;
		try {
			const res = await bridge.call<{ ok: boolean; document: FrameCanvasDocument }>(
				'studio.frame_studio.import_layers',
				{
					docId: this.activeDoc.docId,
					cleanPlatePath: cleanPlatePath.trim() || undefined,
					autoChromaKey,
					layers: layerPaths
						.map((p) => p.trim())
						.filter(Boolean)
						.map((path, i) => ({ name: `Calque importé ${i + 1}`, path, role: 'character' }))
				}
			);
			if (res?.ok) {
				this.activeDoc = res.document;
				this.message = `Calques importés (${res.document.layers.length} calques).`;
			}
		} catch (e) {
			this.error = String(e);
		} finally {
			this.busy = false;
		}
	}

	async inspectSingleComposite(): Promise<string | null> {
		if (!this.activeDoc) return null;
		this.busy = true;
		this.error = null;
		try {
			const res = await bridge.call<{ ok: boolean; outputPath: string }>('studio.frame_studio.inspect', {
				docId: this.activeDoc.docId,
				parallaxTestGrid: false,
				width: 1280
			});
			if (res?.ok) {
				this.activeDoc = { ...this.activeDoc, lastInspectPath: res.outputPath };
				return res.outputPath;
			}
			return null;
		} catch (e) {
			this.error = String(e);
			return null;
		} finally {
			this.busy = false;
		}
	}

	async loadProbe() {
		try {
			const res = await bridge.call<{ ok: boolean; probe: FrameStudioProbe }>('studio.frame_studio.probe', {});
			if (res?.ok) this.probe = res.probe;
		} catch (e) {
			this.error = String(e);
		}
	}

	async loadComponents() {
		try {
			const res = await bridge.call<{ ok: boolean; components: EditorialComponentInfo[] }>(
				'studio.frame_studio.components',
				{}
			);
			if (res?.ok) this.components = res.components;
		} catch (e) {
			this.error = String(e);
		}
	}

	async list(projectId?: string) {
		try {
			const res = await bridge.call<{ ok: boolean; documents: FrameCanvasDocument[] }>(
				'studio.frame_studio.list',
				projectId ? { projectId } : {}
			);
			if (res?.ok) this.documents = res.documents;
		} catch (e) {
			this.error = String(e);
		}
	}

	async openAtTimecode(projectId: string, compositionId: string, timecodeSec: number, sourcePath?: string) {
		this.busy = true;
		this.error = null;
		try {
			const res = await bridge.call<{ ok: boolean; document: FrameCanvasDocument }>('studio.frame_studio.open', {
				projectId,
				compositionId,
				timecodeSec,
				sourcePath: sourcePath || undefined
			});
			if (res?.ok) {
				this.activeDoc = res.document;
				this.selectedLayerId = res.document.layers[0]?.layerId ?? null;
				await this.list(projectId);
				this.message = `Instant t = ${timecodeSec.toFixed(1)}s ouvert dans l'Atelier.`;
			}
		} catch (e) {
			this.error = String(e);
		} finally {
			this.busy = false;
		}
	}

	async decompose(strategy: DecomposeStrategy) {
		if (!this.activeDoc) return;
		this.busy = true;
		this.error = null;
		this.message = 'Découpage en cours…';
		try {
			const res = await bridge.call<{
				ok: boolean;
				strategyUsed: string;
				fallbackReason?: string | null;
				document: FrameCanvasDocument;
			}>('studio.frame_studio.decompose', {
				docId: this.activeDoc.docId,
				strategy,
				allowNativePreview: true,
				allowPaidImageApi: false
			});
			if (res?.ok) {
				this.activeDoc = res.document;
				this.message = res.fallbackReason
					? `Stratégie ${res.strategyUsed} (${res.fallbackReason})`
					: `Décomposition ${res.strategyUsed} terminée.`;
				if (strategy.includes('cutout') && this.cloud) await this.saveCloudConfig({});
			}
		} catch (e) {
			this.message = null;
			this.error = String(e);
		} finally {
			this.busy = false;
		}
	}

	/** Traite le fond du document. L'image envoyée est supprimée du cloud aussitôt après. */
	async enhance(mode: EnhanceMode, prompt?: string): Promise<boolean> {
		if (!this.activeDoc || this.busy) return false;
		this.busy = true;
		this.error = null;
		this.message = 'Restauration en cours… (jusqu’à une minute)';
		try {
			const res = await bridge.call<{
				providerUsed: string;
				width: number;
				height: number;
				layerId: string;
				cleanedRemote: boolean;
				document: FrameCanvasDocument;
			}>('studio.frame_studio.enhance', { docId: this.activeDoc.docId, mode, prompt: prompt?.trim() || undefined });
			this.activeDoc = res.document;
			this.selectedLayerId = res.layerId;
			if (this.cloud) await this.saveCloudConfig({});
			this.message = `Image restaurée par ${res.providerUsed} (${res.width} × ${res.height}).${
				res.cleanedRemote ? '' : ' Suppression distante non confirmée : vérifiez les fichiers tc_tmp dans votre compte.'
			}`;
			return true;
		} catch (e) {
			this.message = null;
			this.error = String(e);
			return false;
		} finally {
			this.busy = false;
		}
	}

	/** Sans argument, relit seulement l'état masqué et les quotas. */
	async saveCloudConfig(input: { provider?: 'poof'; apiKey?: string; delete?: boolean }): Promise<boolean> {
		this.error = null;
		try {
			this.cloud = await bridge.call<CreativeCloudStatus>('studio.frame_studio.cloud_config', { ...input });
			if (input.provider) this.message = input.delete ? 'Clé Poof effacée.' : 'Clé Poof enregistrée.';
			return true;
		} catch (e) {
			this.error = String(e);
			return false;
		}
	}

	async generateBackground(prompt: string): Promise<boolean> {
		if (!this.activeDoc || this.busy) return false;
		this.busy = true;
		this.error = null;
		this.message = 'Génération du fond en cours…';
		try {
			const res = await bridge.call<{ layerId: string; estimatedNeurons: number; document: FrameCanvasDocument }>(
				'studio.frame_studio.generate_bg',
				{ docId: this.activeDoc.docId, prompt: prompt.trim() }
			);
			this.activeDoc = res.document;
			this.selectedLayerId = res.layerId;
			await this.saveCloudConfig({});
			this.message = `Fond Flux ajouté (${res.estimatedNeurons} Neurons).`;
			return true;
		} catch (e) {
			this.message = null;
			this.error = String(e);
			return false;
		} finally {
			this.busy = false;
		}
	}

	async patch(ops: Record<string, unknown>[], dryRun = false) {
		if (!this.activeDoc) return;
		this.busy = true;
		this.error = null;
		try {
			const res = await bridge.call<{ ok: boolean; document: FrameCanvasDocument }>('studio.frame_studio.patch', {
				docId: this.activeDoc.docId,
				dryRun,
				ops
			});
			if (res?.ok && !dryRun) {
				this.activeDoc = res.document;
			}
		} catch (e) {
			this.error = String(e);
		} finally {
			this.busy = false;
		}
	}

	async inspectGrid() {
		if (!this.activeDoc) return;
		this.busy = true;
		this.error = null;
		try {
			const res = await bridge.call<{
				ok: boolean;
				outputPath: string;
				parallaxGridVerified: boolean;
				exposedBorderRatio: number;
				overscan: OverscanReport;
			}>('studio.frame_studio.inspect', {
				docId: this.activeDoc.docId,
				parallaxTestGrid: true,
				width: 1280
			});
			if (res?.ok) {
				this.activeDoc = {
					...this.activeDoc,
					parallaxGridVerified: res.parallaxGridVerified,
					lastInspectPath: res.outputPath,
					overscan: res.overscan
				};
				this.lastGridReport = {
					exposedBorderRatio: res.exposedBorderRatio,
					overscanSafe: res.overscan.overscanSafe,
					outputPath: res.outputPath
				};
				this.showGridModal = true;
				this.message = res.parallaxGridVerified
					? 'Grille 3 vues validée (0 bord noir).'
					: `Attention : bord exposé ${(res.exposedBorderRatio * 100).toFixed(2)}%.`;
			}
		} catch (e) {
			this.error = String(e);
		} finally {
			this.busy = false;
		}
	}

	async materialize(cameraPreset = 'parallax_push_in', durationSec = 4.5, asSubproject = true) {
		if (!this.activeDoc) return;
		this.busy = true;
		this.error = null;
		try {
			const res = await bridge.call<{ ok: boolean; createdClipIds: string[] }>('studio.frame_studio.materialize', {
				docId: this.activeDoc.docId,
				cameraPreset,
				durationSec,
				asSubproject
			});
			if (res?.ok) {
				this.message = `Plan 2.5D matérialisé (${res.createdClipIds.length} calques).`;
			}
		} catch (e) {
			this.error = String(e);
		} finally {
			this.busy = false;
		}
	}
}

export const frameDesign = new FrameDesignStore();
