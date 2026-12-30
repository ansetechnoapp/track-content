<script lang="ts">
	import { bridge } from '../../../lib/ipc';
	import { frameDesign, type FrameLayer } from '../../../lib/frameDesignStore.svelte';
	import { computeGradeFilter, computeParallaxTransform, rgbToHex } from './frameDesignHelpers';

	let pointerX = $state(0);
	let pointerY = $state(0);
	let stageEl = $state<HTMLElement | null>(null);
	let eraserCanvas = $state<HTMLCanvasElement | null>(null);
	let eraserRadius = $state(18);
	let isErasing = $state(false);
	let hasEraserStroke = $state(false);
	let dragState = $state<{
		mode: 'move' | 'resize';
		corner?: 'nw' | 'ne' | 'sw' | 'se';
		layerId: string;
		startX: number;
		startY: number;
		origX: number;
		origY: number;
		origW: number;
		origH: number;
	} | null>(null);
	let liveBox = $state<{ layerId: string; xNorm: number; yNorm: number; wNorm: number; hNorm: number } | null>(null);
	let guideCenterX = $state(false);
	let guideCenterY = $state(false);

	function getBox(layer: FrameLayer) {
		if (liveBox && liveBox.layerId === layer.layerId) {
			return liveBox;
		}
		return layer;
	}

	function layerMediaUrl(layer: FrameLayer): string {
		if (!layer.assetPath) return '';
		const rev = frameDesign.activeDoc?.revision ?? 0;
		return `${bridge.mediaUrl(layer.assetPath)}&rev=${rev}`;
	}

	function handleStageMove(event: PointerEvent) {
		if (!stageEl) return;
		const rect = stageEl.getBoundingClientRect();
		if (rect.width <= 0 || rect.height <= 0) return;

		if (frameDesign.parallaxPreview) {
			pointerX = ((event.clientX - rect.left) / rect.width - 0.5) * 2;
			pointerY = ((event.clientY - rect.top) / rect.height - 0.5) * 2;
			return;
		}

		if (dragState) {
			const dx = (event.clientX - dragState.startX) / rect.width;
			const dy = (event.clientY - dragState.startY) / rect.height;
			let xNorm = dragState.origX;
			let yNorm = dragState.origY;
			let wNorm = dragState.origW;
			let hNorm = dragState.origH;
			if (dragState.mode === 'move') {
				xNorm = dragState.origX + dx;
				yNorm = dragState.origY + dy;
				const cx = xNorm + wNorm * 0.5;
				const cy = yNorm + hNorm * 0.5;
				guideCenterX = Math.abs(cx - 0.5) < 0.015;
				guideCenterY = Math.abs(cy - 0.5) < 0.015;
				if (guideCenterX) xNorm = 0.5 - wNorm * 0.5;
				if (guideCenterY) yNorm = 0.5 - hNorm * 0.5;
			} else {
				const c = dragState.corner ?? 'se';
				if (c.includes('e')) wNorm = Math.max(0.04, dragState.origW + dx);
				if (c.includes('s')) hNorm = Math.max(0.04, dragState.origH + dy);
				if (c.includes('w')) {
					const nextW = Math.max(0.04, dragState.origW - dx);
					xNorm = dragState.origX + (dragState.origW - nextW);
					wNorm = nextW;
				}
				if (c.includes('n')) {
					const nextH = Math.max(0.04, dragState.origH - dy);
					yNorm = dragState.origY + (dragState.origH - nextH);
					hNorm = nextH;
				}
			}
			liveBox = { layerId: dragState.layerId, xNorm, yNorm, wNorm, hNorm };
		}
	}

	function handleStageUp() {
		if (dragState && liveBox) {
			const box = liveBox;
			dragState = null;
			liveBox = null;
			guideCenterX = false;
			guideCenterY = false;
			void frameDesign.patch([
				{
					op: 'update_layer',
					layer_id: box.layerId,
					x_norm: box.xNorm,
					y_norm: box.yNorm,
					w_norm: box.wNorm,
					h_norm: box.hNorm
				}
			]);
		} else {
			dragState = null;
			guideCenterX = false;
			guideCenterY = false;
		}
	}

	function resetPointer() {
		pointerX = 0;
		pointerY = 0;
	}

	function startMove(event: PointerEvent, layer: FrameLayer) {
		if (frameDesign.parallaxPreview || layer.locked || frameDesign.activeTool !== 'select') return;
		event.stopPropagation();
		frameDesign.selectedLayerId = layer.layerId;
		dragState = {
			mode: 'move',
			layerId: layer.layerId,
			startX: event.clientX,
			startY: event.clientY,
			origX: layer.xNorm,
			origY: layer.yNorm,
			origW: layer.wNorm,
			origH: layer.hNorm
		};
		liveBox = { layerId: layer.layerId, xNorm: layer.xNorm, yNorm: layer.yNorm, wNorm: layer.wNorm, hNorm: layer.hNorm };
	}

	function startResize(event: PointerEvent, layer: FrameLayer, corner: 'nw' | 'ne' | 'sw' | 'se') {
		if (frameDesign.parallaxPreview || layer.locked) return;
		event.stopPropagation();
		dragState = {
			mode: 'resize',
			corner,
			layerId: layer.layerId,
			startX: event.clientX,
			startY: event.clientY,
			origX: layer.xNorm,
			origY: layer.yNorm,
			origW: layer.wNorm,
			origH: layer.hNorm
		};
		liveBox = { layerId: layer.layerId, xNorm: layer.xNorm, yNorm: layer.yNorm, wNorm: layer.wNorm, hNorm: layer.hNorm };
	}

	function handleLayerClick(event: MouseEvent, layer: FrameLayer) {
		if (frameDesign.parallaxPreview) return;
		if (frameDesign.activeTool === 'wand' && layer.assetPath) {
			event.stopPropagation();
			sampleAndChromaCutout(event, layer);
			return;
		}
		if (frameDesign.activeTool === 'select') {
			event.stopPropagation();
			frameDesign.selectedLayerId = layer.layerId;
		}
	}

	function sampleAndChromaCutout(event: MouseEvent, layer: FrameLayer) {
		const target = event.currentTarget as HTMLElement;
		const imgEl = target.querySelector('img');
		if (!imgEl || !imgEl.naturalWidth || !imgEl.naturalHeight) return;
		const rect = imgEl.getBoundingClientRect();
		const nx = Math.max(0, Math.min(1, (event.clientX - rect.left) / rect.width));
		const ny = Math.max(0, Math.min(1, (event.clientY - rect.top) / rect.height));
		const off = document.createElement('canvas');
		off.width = Math.min(512, imgEl.naturalWidth);
		off.height = Math.min(512, imgEl.naturalHeight);
		const ctx = off.getContext('2d');
		if (!ctx) return;
		try {
			ctx.drawImage(imgEl, 0, 0, off.width, off.height);
			const px = ctx.getImageData(
				Math.floor(nx * (off.width - 1)),
				Math.floor(ny * (off.height - 1)),
				1,
				1
			).data;
			const chromaHex = rgbToHex(px[0], px[1], px[2]);
			void frameDesign.patch([
				{ op: 'chroma_cutout_layer', layer_id: layer.layerId, chroma_hex: chromaHex, tolerance: 48 }
			]);
		} catch {
			// Ignore CORS taint if any
		}
	}

	function handleCanvasCreateClick(event: MouseEvent) {
		if (frameDesign.parallaxPreview || !stageEl || !frameDesign.activeDoc) return;
		const tool = frameDesign.activeTool;
		if (tool !== 'text' && tool !== 'rect' && tool !== 'arrow') return;
		const rect = stageEl.getBoundingClientRect();
		const x = Math.max(0.02, Math.min(0.85, (event.clientX - rect.left) / rect.width - 0.1));
		const y = Math.max(0.02, Math.min(0.85, (event.clientY - rect.top) / rect.height - 0.06));
		if (tool === 'text') {
			void frameDesign.patch([
				{
					op: 'add_layer',
					layer: {
						layerId: '',
						name: 'Nouveau texte',
						kind: 'text_layer',
						role: 'title',
						zDepth: 0.72,
						visible: true,
						locked: false,
						opacity: 1,
						blendMode: 'normal',
						clipToBelow: false,
						behindCharacters: false,
						xNorm: x,
						yNorm: y,
						wNorm: 0.36,
						hNorm: 0.14,
						scaleX: 1,
						scaleY: 1,
						rotationDeg: 0,
						text: { content: 'NOUVEAU TITRE', fontFamily: 'Inter', fontSizePx: 72, colorHex: '#f8fafc', fontWeight: 800, align: 'center' },
						grade: { brightness: 0, contrast: 0, saturation: 0, blurPx: 0 }
					}
				}
			]);
		} else {
			void frameDesign.patch([
				{
					op: 'add_layer',
					layer: {
						layerId: '',
						name: tool === 'arrow' ? 'Flèche' : 'Forme',
						kind: 'vector_shape',
						role: 'prop',
						zDepth: 0.65,
						visible: true,
						locked: false,
						opacity: 1,
						blendMode: 'normal',
						clipToBelow: false,
						behindCharacters: false,
						xNorm: x,
						yNorm: y,
						wNorm: 0.18,
						hNorm: tool === 'arrow' ? 0.1 : 0.16,
						scaleX: 1,
						scaleY: 1,
						rotationDeg: 0,
						vector: { shape: tool === 'arrow' ? 'arrow' : 'rect', fillHex: tool === 'arrow' ? 'none' : '#38bdf8', strokeHex: '#38bdf8', strokeWidth: 4 },
						grade: { brightness: 0, contrast: 0, saturation: 0, blurPx: 0 }
					}
				}
			]);
		}
		frameDesign.activeTool = 'select';
	}

	function drawEraserDot(event: PointerEvent) {
		if (!eraserCanvas) return;
		const rect = eraserCanvas.getBoundingClientRect();
		const ctx = eraserCanvas.getContext('2d');
		if (!ctx) return;
		const x = ((event.clientX - rect.left) / rect.width) * eraserCanvas.width;
		const y = ((event.clientY - rect.top) / rect.height) * eraserCanvas.height;
		ctx.fillStyle = 'rgba(239, 68, 68, 0.72)';
		ctx.beginPath();
		ctx.arc(x, y, eraserRadius, 0, Math.PI * 2);
		ctx.fill();
		hasEraserStroke = true;
	}

	function clearEraserMask() {
		if (!eraserCanvas) return;
		const ctx = eraserCanvas.getContext('2d');
		ctx?.clearRect(0, 0, eraserCanvas.width, eraserCanvas.height);
		hasEraserStroke = false;
	}

	async function applyEraserMask() {
		if (!eraserCanvas || !frameDesign.activeDoc) return;
		const targetId =
			frameDesign.selectedLayerId ??
			frameDesign.activeDoc.layers.find((l) => l.assetPath)?.layerId;
		if (!targetId) return;
		const b64 = eraserCanvas.toDataURL('image/png');
		await frameDesign.patch([
			{ op: 'remove_zone_inpaint', layer_id: targetId, mask_png_base64: b64, dilate_px: 4 }
		]);
		clearEraserMask();
	}
</script>

<main class="fd-stage-wrap">
	{#if frameDesign.activeTool === 'eraser' && frameDesign.activeDoc}
		<div class="fd-eraser-bar">
			<label class="fd-status">
				Rayon : {eraserRadius}px
				<input type="range" min="6" max="48" bind:value={eraserRadius} />
			</label>
			<button type="button" class="fd-btn primary" disabled={!hasEraserStroke || frameDesign.busy} onclick={() => void applyEraserMask()}>
				Appliquer gomme
			</button>
			<button type="button" class="fd-btn" disabled={!hasEraserStroke} onclick={clearEraserMask}>
				Effacer trait
			</button>
		</div>
	{/if}

	<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
	<div
		class="fd-canvas"
		bind:this={stageEl}
		role="region"
		aria-label="Canevas Atelier Instant t"
		onpointermove={handleStageMove}
		onpointerup={handleStageUp}
		onpointerleave={() => {
			resetPointer();
			handleStageUp();
		}}
		onclick={handleCanvasCreateClick}
		onkeydown={(e) => e.key === 'Escape' && (frameDesign.activeTool = 'select')}
	>
		{#if !frameDesign.activeDoc}
			<div class="fd-empty">
				Ouvrez un instant t pour commencer.
			</div>
		{:else}
			{#each frameDesign.activeDoc.layers as layer (layer.layerId)}
				{#if layer.visible}
					{@const box = getBox(layer)}
					{@const selected = frameDesign.selectedLayerId === layer.layerId && !frameDesign.parallaxPreview}
					<div
						class="fd-stage-layer"
						class:selected
						style="left:{box.xNorm * 100}%;top:{box.yNorm * 100}%;width:{box.wNorm * 100}%;height:{box.hNorm * 100}%;opacity:{layer.opacity};mix-blend-mode:{layer.blendMode};filter:{computeGradeFilter(layer)};transform:{computeParallaxTransform(layer, pointerX, pointerY, frameDesign.parallaxPreview)};pointer-events:{frameDesign.parallaxPreview || frameDesign.activeTool === 'eraser' ? 'none' : 'auto'};"
						role="button"
						tabindex="0"
						onpointerdown={(e) => startMove(e, layer)}
						onclick={(e) => handleLayerClick(e, layer)}
						onkeydown={(e) => e.key === 'Enter' && (frameDesign.selectedLayerId = layer.layerId)}
					>
						{#if layer.assetPath && layer.kind !== 'text_layer'}
							<img
								src={layerMediaUrl(layer)}
								alt={layer.name}
								draggable="false"
								crossorigin="anonymous"
								style="width:100%;height:100%;object-fit:{layer.role === 'background' ? 'cover' : 'contain'};display:block;"
							/>
						{:else if layer.kind === 'text_layer' && layer.text}
							<span style="font-weight:{layer.text.fontWeight};font-size:clamp(16px,3.2vw,52px);color:{layer.text.colorHex};font-family:{layer.text.fontFamily};text-align:{layer.text.align};width:100%;display:block;line-height:1.05;">
								{layer.text.content}
							</span>
						{:else if layer.kind === 'vector_shape' && layer.vector}
							<svg viewBox="0 0 100 100" preserveAspectRatio="none" style="width:100%;height:100%;display:block;">
								{#if layer.vector.shape === 'ellipse' || layer.vector.shape === 'circle'}
									<ellipse cx="50" cy="50" rx="46" ry="46" fill={layer.vector.fillHex ?? 'none'} stroke={layer.vector.strokeHex ?? 'currentColor'} stroke-width={layer.vector.strokeWidth} />
								{:else if layer.vector.shape === 'arrow'}
									<path d="M 8 72 Q 50 10 88 50 M 72 34 L 88 50 L 68 58" fill="none" stroke={layer.vector.strokeHex ?? 'currentColor'} stroke-width={layer.vector.strokeWidth} stroke-linecap="round" stroke-linejoin="round" />
								{:else}
									<rect x="4" y="4" width="92" height="92" rx="10" fill={layer.vector.fillHex ?? 'none'} stroke={layer.vector.strokeHex ?? 'currentColor'} stroke-width={layer.vector.strokeWidth} />
								{/if}
							</svg>
						{:else if layer.kind === 'callout_component' && layer.component}
							<div class="fd-callout-card">
								<strong class="fd-callout-value">
									{String(layer.component.props?.value ?? layer.component.props?.index ?? layer.component.props?.sourceName ?? layer.name)}
								</strong>
								<span class="fd-callout-label">
									{String(layer.component.props?.label ?? layer.component.props?.title ?? layer.component.props?.excerpt ?? '')}
								</span>
							</div>
						{/if}

						{#if selected}
							<span class="fd-handle nw" role="presentation" onpointerdown={(e) => startResize(e, layer, 'nw')}></span>
							<span class="fd-handle ne" role="presentation" onpointerdown={(e) => startResize(e, layer, 'ne')}></span>
							<span class="fd-handle sw" role="presentation" onpointerdown={(e) => startResize(e, layer, 'sw')}></span>
							<span class="fd-handle se" role="presentation" onpointerdown={(e) => startResize(e, layer, 'se')}></span>
						{/if}
					</div>
				{/if}
			{/each}

			{#if guideCenterX}
				<div class="fd-guide-v"></div>
			{/if}
			{#if guideCenterY}
				<div class="fd-guide-h"></div>
			{/if}

			{#if frameDesign.parallaxPreview}
				<div class="fd-overscan-frame" class:unsafe={!frameDesign.activeDoc.overscan.overscanSafe}>
					<span>{frameDesign.activeDoc.overscan.overscanSafe ? 'Overscan OK' : 'Overscan insuffisant'}</span>
				</div>
			{/if}

			{#if frameDesign.activeTool === 'eraser'}
				<canvas
					class="fd-eraser-canvas"
					width="640"
					height="360"
					bind:this={eraserCanvas}
					onpointerdown={(e) => {
						isErasing = true;
						drawEraserDot(e);
					}}
					onpointermove={(e) => isErasing && drawEraserDot(e)}
					onpointerup={() => (isErasing = false)}
					onpointerleave={() => (isErasing = false)}
				></canvas>
			{/if}
		{/if}
	</div>
</main>
