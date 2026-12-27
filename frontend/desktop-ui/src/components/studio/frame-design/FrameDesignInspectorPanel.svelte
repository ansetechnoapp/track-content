<script lang="ts">
	import { app } from '../../../lib/state.svelte';
	import { settingsStore } from '../../../lib/settings.svelte';
	import { connectionsHub } from '../../../lib/connectionsHub.svelte';
	import { frameDesign } from '../../../lib/frameDesignStore.svelte';
	import { CAMERA_PRESETS, SEMANTIC_PLACEMENTS } from './frameDesignHelpers';

	let cameraPreset = $state('parallax_push_in');
	let durationSec = $state(4.5);
	let asSubproject = $state(true);
	let cleanPlateInput = $state('');
	let extraLayerInput = $state('');
	let autoChromaKey = $state(false);
	let bgPrompt = $state('');
	let poofKey = $state('');

	const poof = $derived(frameDesign.cloud?.providers.find((p) => p.id === 'poof') ?? null);
	const cloudflare = $derived(frameDesign.cloud?.providers.find((p) => p.id === 'cloudflare') ?? null);
	const cloudinary = $derived(frameDesign.cloud?.providers.find((p) => p.id === 'cloudinary') ?? null);
	const imagekit = $derived(frameDesign.cloud?.providers.find((p) => p.id === 'imagekit') ?? null);
	const quotas = $derived(frameDesign.cloud?.quotas ?? null);

	function loadCloudStatus(event: Event) {
		if ((event.currentTarget as HTMLDetailsElement).open) void frameDesign.saveCloudConfig({});
	}

	/** Ouvre la carte du premier moteur éphémère à configurer. */
	function openConnections() {
		connectionsHub.setFocusService(cloudinary?.configured && !imagekit?.configured ? 'imagekit' : 'cloudinary');
		settingsStore.setTab('connections');
		app.openScreen('settings');
	}

	async function savePoofKey() {
		if (await frameDesign.saveCloudConfig({ provider: 'poof', apiKey: poofKey.trim() })) poofKey = '';
	}

	const selectedLayer = $derived(
		frameDesign.activeDoc?.layers.find((l) => l.layerId === frameDesign.selectedLayerId) ?? null
	);

	function patchSelected(patch: Record<string, unknown>) {
		if (!selectedLayer) return;
		void frameDesign.patch([{ op: 'update_layer', layer_id: selectedLayer.layerId, ...patch }]);
	}

	function applyPlacement(placement: string) {
		if (!selectedLayer) return;
		if (placement === 'behind_subject') {
			patchSelected({ behind_characters: true, z_depth: 0.2, x_norm: 0.12, y_norm: 0.16, w_norm: 0.76, h_norm: 0.24 });
		} else if (placement === 'centered') {
			patchSelected({ x_norm: (1 - selectedLayer.wNorm) * 0.5, y_norm: (1 - selectedLayer.hNorm) * 0.5 });
		} else if (placement === 'top_left_safe') {
			patchSelected({ x_norm: 0.06, y_norm: 0.06 });
		} else if (placement === 'top_right_safe') {
			patchSelected({ x_norm: Math.max(0, 0.94 - selectedLayer.wNorm), y_norm: 0.06 });
		} else if (placement === 'bottom_left_safe') {
			patchSelected({ x_norm: 0.06, y_norm: Math.max(0, 0.94 - selectedLayer.hNorm) });
		} else if (placement === 'bottom_right_safe') {
			patchSelected({ x_norm: Math.max(0, 0.94 - selectedLayer.wNorm), y_norm: Math.max(0, 0.94 - selectedLayer.hNorm) });
		}
	}

	function openGoogleFlowCef() {
		app.openScreen('browser');
	}

	function handleImportLayers() {
		const paths = extraLayerInput
			.split('\n')
			.map((s) => s.trim())
			.filter(Boolean);
		void frameDesign.importLayers(cleanPlateInput, paths, autoChromaKey);
	}

	function addEditorialComponent(compId: string, label: string, wNorm: number, hNorm: number, defaultProps: Record<string, unknown>) {
		void frameDesign.patch([
			{
				op: 'add_layer',
				placement: 'top_right_safe',
				layer: {
					layerId: '',
					name: label,
					kind: 'callout_component',
					role: 'title',
					zDepth: 0.72,
					visible: true,
					locked: false,
					opacity: 1,
					blendMode: 'normal',
					clipToBelow: false,
					behindCharacters: false,
					xNorm: 0.65,
					yNorm: 0.08,
					wNorm,
					hNorm,
					scaleX: 1,
					scaleY: 1,
					rotationDeg: 0,
					component: { componentId: compId, props: defaultProps },
					grade: { brightness: 0, contrast: 0, saturation: 0, blurPx: 0 }
				}
			}
		]);
	}
</script>

<aside class="fd-side right">
	{#if frameDesign.error}
		<div class="fd-status fd-notice err" role="alert">{frameDesign.error}</div>
	{:else if frameDesign.message}
		<div class="fd-status fd-notice" role="status">{frameDesign.message}</div>
	{/if}
	<div class="fd-section">
		<div class="fd-section-title">Moteur 0 € · Zéro IA Locale</div>
		<button type="button" class="fd-btn primary" disabled={!frameDesign.activeDoc || frameDesign.busy} onclick={() => frameDesign.decompose('gemini_vision_free')}>
			Analyser (Gemini Free)
		</button>
		<button type="button" class="fd-btn" disabled={!frameDesign.activeDoc || frameDesign.busy} onclick={() => frameDesign.decompose('google_flow_cef')}>
			Préparer Google Flow (CEF)
		</button>
		<button type="button" class="fd-btn" onclick={openGoogleFlowCef}>
			Ouvrir Google Flow (CEF)
		</button>
		<button type="button" class="fd-btn" disabled={!frameDesign.activeDoc || frameDesign.busy} onclick={() => frameDesign.decompose('native_rust')}>
			Découpage Pur Rust
		</button>
		<button
			type="button"
			class="fd-btn"
			disabled={!frameDesign.activeDoc || frameDesign.busy}
			title="Cascade éphémère : Cloudinary → ImageKit → Poof → Flow/Rust"
			onclick={() => frameDesign.decompose('auto_cloud_cutout')}
		>
			Détourage Cloud 0 € (Auto)
		</button>
		<button
			type="button"
			class="fd-btn"
			disabled={!frameDesign.activeDoc || frameDesign.busy}
			title="ImageKit e-upscale (130/mois) → Cloudinary e_enhance · 0 Mo stocké"
			onclick={() => void frameDesign.enhance('auto_upscale')}
		>
			Upscale / Restaurer Archive (0 €)
		</button>
		<button
			type="button"
			class="fd-btn"
			disabled={!frameDesign.activeDoc || frameDesign.busy}
			title="100/mois gratuits — vérifier les droits commerciaux. L’image est envoyée à Poof."
			onclick={() => frameDesign.decompose('poof_cutout_free')}
		>
			Détourage Poof (0 € opt-in)
		</button>
		<button type="button" class="fd-btn" disabled={true} title="Tier payant requis (verrouillé 0 € par défaut)">
			API Gemini Image (Tier payant)
		</button>
	</div>

	<details class="fd-section" ontoggle={loadCloudStatus}>
		<summary class="fd-section-title fd-summary">Fonds Flux & Outils Cloud 0 €</summary>
		<div class="fd-cloud">
			<textarea
				class="fd-btn fd-field"
				rows="3"
				maxlength="600"
				aria-label="Description du fond ou de la texture"
				placeholder="Texture ou fond (ex. papier sombre froissé)"
				bind:value={bgPrompt}
			></textarea>
			<button
				type="button"
				class="fd-btn primary"
				disabled={!frameDesign.activeDoc || frameDesign.busy || !cloudflare?.configured || bgPrompt.trim().length < 3}
				onclick={() => void frameDesign.generateBackground(bgPrompt)}
			>
				Générer fond Flux (0 €)
			</button>
			{#if quotas}
				<div class="fd-status">
					{Math.floor(quotas.cfNeuronsRemainingForImages).toLocaleString('fr-FR')} / {quotas.cfImageMaxNeurons.toLocaleString('fr-FR')} Neurons ·
					{quotas.cfSttReservedNeurons.toLocaleString('fr-FR')} réservés STT
				</div>
			{/if}
			<div class="fd-status">
				Cloudflare : {cloudflare?.configured ? (cloudflare.maskedHint ?? 'configuré') : 'non configuré'}. Clés partagées avec Légendes → Clés Cloud 0 €.
			</div>
			<div class="fd-status">
				Cloudinary : {cloudinary?.configured ? (cloudinary.maskedHint ?? 'configuré') : 'non configuré'}{quotas ? ` · ${quotas.cloudinaryTxRemaining.toLocaleString('fr-FR')} / ${quotas.cloudinarySafeTxLimit.toLocaleString('fr-FR')} tx sur 30 j` : ''}
			</div>
			<div class="fd-status">
				ImageKit : {imagekit?.configured ? (imagekit.maskedHint ?? 'configuré') : 'non configuré'}{quotas ? ` · ${quotas.imagekitUnitsRemaining} / ${quotas.imagekitSafeUnitsLimit} unités ce mois` : ''}
			</div>
			<button type="button" class="fd-btn" onclick={openConnections}>
				Tout gérer dans Paramètres →
			</button>
			<input
				class="fd-btn fd-field"
				type="password"
				autocomplete="off"
				aria-label="Clé Poof API"
				placeholder="Clé Poof API"
				bind:value={poofKey}
			/>
			<div class="fd-row">
				<button type="button" class="fd-btn" disabled={!poofKey.trim()} onclick={() => void savePoofKey()}>Enregistrer</button>
				{#if poof?.source === 'keyring'}
					<button type="button" class="fd-btn" onclick={() => void frameDesign.saveCloudConfig({ provider: 'poof', delete: true })}>Effacer</button>
				{/if}
			</div>
			<div class="fd-status">
				Poof : {poof?.configured ? (poof.maskedHint ?? 'configuré') : 'non configuré'}{quotas ? ` · ${quotas.poofCutoutsUsedThisMonth} / ${quotas.poofMonthlyLimit} ce mois` : ''}
			</div>
			{#if frameDesign.probe}
				<div class="fd-status">{frameDesign.probe.commercialNoticeFr}</div>
			{/if}
		</div>
	</details>

	<div class="fd-section">
		<div class="fd-section-title">Importer calques Flow / PNG</div>
		<input class="fd-btn" type="text" placeholder="Chemin clean_plate.png" bind:value={cleanPlateInput} />
		<textarea class="fd-btn" rows="2" placeholder="Calques RGBA (1 chemin/ligne)" bind:value={extraLayerInput}></textarea>
		<label class="fd-status">
			<input type="checkbox" bind:checked={autoChromaKey} /> Auto-chroma vert
		</label>
		<button type="button" class="fd-btn" disabled={!frameDesign.activeDoc || frameDesign.busy} onclick={handleImportLayers}>
			Importer calques PNG
		</button>
	</div>

	{#if selectedLayer}
		<div class="fd-section">
			<div class="fd-section-title">Calque sélectionné</div>
			<div class="fd-status">{selectedLayer.name}</div>
			<label class="fd-status">
				Z : {selectedLayer.zDepth.toFixed(2)}
				<input type="range" min="-1" max="1" step="0.05" value={selectedLayer.zDepth} onchange={(e) => patchSelected({ z_depth: Number((e.currentTarget as HTMLInputElement).value) })} />
			</label>
			<label class="fd-status">
				Opacité : {Math.round(selectedLayer.opacity * 100)}%
				<input type="range" min="0" max="1" step="0.05" value={selectedLayer.opacity} onchange={(e) => patchSelected({ opacity: Number((e.currentTarget as HTMLInputElement).value) })} />
			</label>
			<select class="fd-btn" value={selectedLayer.blendMode} onchange={(e) => patchSelected({ blend_mode: (e.currentTarget as HTMLSelectElement).value })}>
				<option value="normal">Normal</option>
				<option value="multiply">Multiply</option>
				<option value="screen">Screen</option>
				<option value="overlay">Overlay</option>
				<option value="soft_light">Soft Light</option>
			</select>
			<label class="fd-status">
				<input type="checkbox" checked={selectedLayer.behindCharacters} onchange={(e) => patchSelected({ behind_characters: (e.currentTarget as HTMLInputElement).checked })} />
				Derrière personnages
			</label>
			{#if selectedLayer.kind === 'text_layer' && selectedLayer.text}
				<input class="fd-btn" type="text" value={selectedLayer.text.content} onchange={(e) => patchSelected({ text: { ...selectedLayer.text, content: (e.currentTarget as HTMLInputElement).value } })} />
			{/if}
			<div class="fd-row">
				{#each SEMANTIC_PLACEMENTS as pl (pl.id)}
					<button type="button" class="fd-btn" onclick={() => applyPlacement(pl.id)}>{pl.label}</button>
				{/each}
			</div>
		</div>
	{/if}

	<div class="fd-section">
		<div class="fd-section-title">Composants ChannelDna ({frameDesign.components.length})</div>
		{#each frameDesign.components as comp (comp.id)}
			<button type="button" class="fd-btn" disabled={!frameDesign.activeDoc || frameDesign.busy} onclick={() => addEditorialComponent(comp.id, comp.labelFr, comp.defaultWNorm, comp.defaultHNorm, comp.defaultProps)}>
				+ {comp.labelFr}
			</button>
		{/each}
	</div>

	<div class="fd-section">
		<div class="fd-section-title">Parallaxe 2.5D & Validation</div>
		{#if frameDesign.activeDoc}
			<div class="fd-status">
				Overscan : {frameDesign.activeDoc.overscan.requiredScale.toFixed(2)}× ({frameDesign.activeDoc.overscan.overscanSafe ? 'OK' : 'Insuffisant'})
			</div>
		{/if}
		<select class="fd-btn" bind:value={cameraPreset}>
			{#each CAMERA_PRESETS as preset (preset.id)}
				<option value={preset.id}>{preset.label}</option>
			{/each}
		</select>
		<label class="fd-status">
			Durée : {durationSec.toFixed(1)}s
			<input type="range" min="1.5" max="12" step="0.5" bind:value={durationSec} />
		</label>
		<label class="fd-status">
			<input type="checkbox" bind:checked={asSubproject} /> Sous-projet
		</label>
		<button type="button" class="fd-btn" disabled={!frameDesign.activeDoc || frameDesign.busy} onclick={() => frameDesign.inspectGrid()}>
			Grille 3 vues (Anti-bords noirs)
		</button>
		<button type="button" class="fd-btn primary" disabled={!frameDesign.activeDoc || frameDesign.busy} onclick={() => frameDesign.materialize(cameraPreset, durationSec, asSubproject)}>
			Matérialiser 2.5D
		</button>
	</div>

</aside>

<style>
	.fd-notice {
		position: sticky;
		top: 0;
		z-index: 1;
		padding: 8px;
		border: 1px solid var(--border);
		border-radius: 8px;
		background: var(--bg-panel);
	}
	.fd-cloud {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 6px;
		margin-top: 6px;
	}
	.fd-summary {
		cursor: pointer;
	}
	.fd-field {
		width: 100%;
		min-width: 0;
		cursor: text;
		resize: vertical;
	}
	.fd-status {
		overflow-wrap: anywhere;
	}
</style>
