<script lang="ts">
	import { frameDesign, type FrameLayer } from '../../../lib/frameDesignStore.svelte';

	const layers = $derived(frameDesign.activeDoc?.layers ?? []);

	function toggleField(layer: FrameLayer, field: 'visible' | 'locked' | 'clip_to_below') {
		const current = field === 'visible' ? layer.visible : field === 'locked' ? layer.locked : layer.clipToBelow;
		void frameDesign.patch([{ op: 'update_layer', layer_id: layer.layerId, [field]: !current }]);
	}

	function moveLayer(layerId: string, delta: number) {
		const ids = layers.map((l) => l.layerId);
		const idx = ids.indexOf(layerId);
		const next = idx + delta;
		if (idx < 0 || next < 0 || next >= ids.length) return;
		const copy = [...ids];
		[copy[idx], copy[next]] = [copy[next], copy[idx]];
		void frameDesign.patch([{ op: 'reorder_layers', ordered_layer_ids: copy }]);
	}

	function removeLayer(layerId: string) {
		void frameDesign.patch([{ op: 'remove_layer', layer_id: layerId }]);
		if (frameDesign.selectedLayerId === layerId) {
			frameDesign.selectedLayerId = null;
		}
	}

	function addQuickLayer(kind: 'text' | 'rect' | 'arrow') {
		if (kind === 'text') {
			void frameDesign.patch([
				{
					op: 'add_layer',
					placement: 'behind_subject',
					layer: {
						layerId: '',
						name: 'Titre derrière sujet',
						kind: 'text_layer',
						role: 'title',
						zDepth: 0.2,
						visible: true,
						locked: false,
						opacity: 1,
						blendMode: 'normal',
						clipToBelow: false,
						behindCharacters: true,
						xNorm: 0.12,
						yNorm: 0.16,
						wNorm: 0.76,
						hNorm: 0.24,
						scaleX: 1,
						scaleY: 1,
						rotationDeg: 0,
						text: { content: 'TITRE CHOC', fontFamily: 'Inter', fontSizePx: 88, colorHex: '#f8fafc', fontWeight: 800, align: 'center' },
						grade: { brightness: 0, contrast: 0, saturation: 0, blurPx: 0 }
					}
				}
			]);
		} else {
			void frameDesign.patch([
				{
					op: 'add_layer',
					placement: 'centered',
					layer: {
						layerId: '',
						name: kind === 'arrow' ? 'Flèche' : 'Forme',
						kind: 'vector_shape',
						role: 'prop',
						zDepth: 0.65,
						visible: true,
						locked: false,
						opacity: 1,
						blendMode: 'normal',
						clipToBelow: false,
						behindCharacters: false,
						xNorm: 0.4,
						yNorm: 0.4,
						wNorm: 0.2,
						hNorm: kind === 'arrow' ? 0.12 : 0.18,
						scaleX: 1,
						scaleY: 1,
						rotationDeg: 0,
						vector: { shape: kind === 'arrow' ? 'arrow' : 'rect', fillHex: kind === 'arrow' ? 'none' : '#38bdf8', strokeHex: '#38bdf8', strokeWidth: 4 },
						grade: { brightness: 0, contrast: 0, saturation: 0, blurPx: 0 }
					}
				}
			]);
		}
	}
</script>

<aside class="fd-side">
	<div class="fd-section">
		<div class="fd-section-title">Calques ({layers.length})</div>
		<div class="fd-row">
			<button type="button" class="fd-btn" disabled={!frameDesign.activeDoc || frameDesign.busy} onclick={() => addQuickLayer('text')}>
				+ Texte
			</button>
			<button type="button" class="fd-btn" disabled={!frameDesign.activeDoc || frameDesign.busy} onclick={() => addQuickLayer('rect')}>
				+ Forme
			</button>
			<button type="button" class="fd-btn" disabled={!frameDesign.activeDoc || frameDesign.busy} onclick={() => addQuickLayer('arrow')}>
				+ Flèche
			</button>
		</div>
	</div>

	{#each [...layers].reverse() as layer (layer.layerId)}
		<div
			class="fd-layer-item"
			class:selected={frameDesign.selectedLayerId === layer.layerId}
			role="button"
			tabindex="0"
			onclick={() => (frameDesign.selectedLayerId = layer.layerId)}
			onkeydown={(e) => e.key === 'Enter' && (frameDesign.selectedLayerId = layer.layerId)}
		>
			<div style="min-width:0;flex:1;">
				<div style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">{layer.name}</div>
				<div class="fd-status">Z {layer.zDepth.toFixed(2)} · {layer.role}</div>
				<div class="fd-row" style="margin-top:4px;">
					<button type="button" class="fd-btn" title="Monter" onclick={(e) => { e.stopPropagation(); moveLayer(layer.layerId, 1); }}>↑</button>
					<button type="button" class="fd-btn" title="Descendre" onclick={(e) => { e.stopPropagation(); moveLayer(layer.layerId, -1); }}>↓</button>
					<button type="button" class="fd-btn" title="Verrouiller" onclick={(e) => { e.stopPropagation(); toggleField(layer, 'locked'); }}>
						{layer.locked ? 'L' : 'U'}
					</button>
					<button type="button" class="fd-btn" title="Écrêtage" onclick={(e) => { e.stopPropagation(); toggleField(layer, 'clip_to_below'); }}>
						{layer.clipToBelow ? 'C' : '-'}
					</button>
					<button type="button" class="fd-btn" title="Visibilité" onclick={(e) => { e.stopPropagation(); toggleField(layer, 'visible'); }}>
						{layer.visible ? 'ON' : 'OFF'}
					</button>
					<button type="button" class="fd-btn" title="Supprimer" onclick={(e) => { e.stopPropagation(); removeLayer(layer.layerId); }}>
						×
					</button>
				</div>
			</div>
		</div>
	{/each}
</aside>
