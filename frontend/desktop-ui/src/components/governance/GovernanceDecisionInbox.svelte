<script lang="ts">
	import Icon from '../Icon.svelte';
	import GovernanceAudioProof from './GovernanceAudioProof.svelte';
	import {
		autopilot,
		describeDecisionTarget,
		resolveDecisionStudioView,
		type AutopilotStage,
		type DecisionKind,
		type HumanDecisionCard,
	} from '../../lib/autopilot.svelte';
	import { bridge } from '../../lib/ipc';
	import { activePlanner, type ActivePlanStepRecord } from '../../lib/activePlanner.svelte';
	import { app } from '../../lib/state.svelte';
	import { workspaceHub } from '../../lib/workspaceHub.svelte';
	import { workspaceLeases } from '../../lib/workspaceLeases.svelte';
	import {
		isAltGrModified,
		isEditableKeyboardTarget,
		isImeComposing,
		resolveEventElement,
	} from '../../lib/keyboardTarget';

	let { onOpenRules, compact = false }: { onOpenRules?: () => void; compact?: boolean } = $props();

	type FilterKind = 'all' | 'blocking' | DecisionKind;

	const KIND_LABELS: Record<DecisionKind, string> = {
		choice: 'Choix',
		review_segment: 'Revue',
		provide_asset: 'Apport',
		unlock_gate: 'Déblocage',
	};

	const STAGE_LABELS: Record<AutopilotStage, string> = {
		ideation: 'Idéation',
		script: 'Script',
		audio: 'Audio',
		visuals: 'Visuels',
		assembly: 'Montage',
		benchmark_audit: 'Audit',
		delivery: 'Livraison',
	};

	let inboxEl = $state<HTMLElement | null>(null);
	let filterKind = $state<FilterKind>('all');
	let selectedDecisionId = $state('');
	let selectedOptionId = $state('');
	let responseText = $state('');
	let providedPath = $state('');
	let rememberDirective = $state(false);
	let saveAsProjectSkill = $state(false);
	let openingOrphanGate = $state(false);

	const sortedDecisions = $derived.by(() => {
		return [...autopilot.scopedPendingDecisions].sort((a, b) => {
			if (a.blocking !== b.blocking) return a.blocking ? -1 : 1;
			return a.createdAtMs - b.createdAtMs;
		});
	});

	const filteredDecisions = $derived.by(() => {
		if (filterKind === 'all') return sortedDecisions;
		if (filterKind === 'blocking') return sortedDecisions.filter((d) => d.blocking);
		return sortedDecisions.filter((d) => d.kind === filterKind);
	});

	const selectedCard = $derived(
		filteredDecisions.find((d) => d.decisionId === selectedDecisionId) ??
			filteredDecisions[0] ??
			null,
	);

	$effect(() => {
		const first = filteredDecisions[0];
		if (!first) {
			selectedDecisionId = '';
			return;
		}
		if (!filteredDecisions.some((d) => d.decisionId === selectedDecisionId)) {
			selectedDecisionId = first.decisionId;
		}
	});

	// Les pushs temps réel recréent l'objet carte : seul un changement de décision
	// réinitialise le brouillon.
	let lastResetDecisionId = '';

	$effect(() => {
		const card = selectedCard;
		if (!card || card.decisionId === lastResetDecisionId) return;
		lastResetDecisionId = card.decisionId;
		selectedOptionId = card.options[0]?.id ?? '';
		responseText = '';
		providedPath = '';
		rememberDirective = false;
		saveAsProjectSkill = false;
	});

	const proofSessionIds = $derived.by(() => {
		const card = selectedCard;
		if (!card) return [];
		const linked = card.options.flatMap((option) => option.voiceSessionId ?? []);
		return [...new Set([...linked, ...(card.audioSessionIds ?? [])])];
	});

	function selectOptionForSession(sessionId: string): void {
		const option = selectedCard?.options.find((item) => item.voiceSessionId === sessionId);
		if (option) selectedOptionId = option.id;
	}

	const planMatchesActiveProject = $derived(
		Boolean(
			app.activeProject.projectId &&
				activePlanner.plan?.projectId === app.activeProject.projectId,
		),
	);

	const activeOrphanHumanGate = $derived.by<ActivePlanStepRecord | null>(() => {
		if (!planMatchesActiveProject || autopilot.scopedPendingDecisions.length > 0) return null;
		return (
			activePlanner.steps.find(
				(s) =>
					s.requiresHumanGate &&
					(s.status === 'active' || s.status === 'waiting_human'),
			) ?? null
		);
	});

	const nextHumanGate = $derived(
		activePlanner.steps.find(
			(s) =>
				s.requiresHumanGate &&
				(s.status === 'pending' || s.status === 'active' || s.status === 'waiting_human'),
		) ?? null,
	);

	const activeAgentLeases = $derived(
		workspaceLeases.leases.filter((l) => l.ownerKind !== 'human_ui'),
	);

	function projectTitleFor(projectId: string): string {
		if (!projectId) return '';
		return app.activeProjects.find((p) => p.project_id === projectId)?.title ?? projectId;
	}

	function formatDate(ms: number): string {
		return new Intl.DateTimeFormat('fr-FR', {
			dateStyle: 'short',
			timeStyle: 'short',
		}).format(ms);
	}

	function hasContextJump(card: HumanDecisionCard): boolean {
		return (
			Boolean(card.targetStudioView) ||
			Boolean(card.targetScreen) ||
			card.targetTimecodeSec !== null ||
			card.kind === 'review_segment'
		);
	}

	function canSubmit(card: HumanDecisionCard): boolean {
		if (autopilot.busy || workspaceHub.locked) return false;
		if (card.kind === 'choice') return Boolean(selectedOptionId || responseText.trim());
		if (card.kind === 'provide_asset') return Boolean(providedPath.trim() || responseText.trim());
		return true;
	}

	async function openCardForOrphanGate(step: ActivePlanStepRecord): Promise<void> {
		const pid = step.projectId || app.activeProject.projectId;
		if (!pid || openingOrphanGate || workspaceHub.locked) return;
		openingOrphanGate = true;
		try {
			await bridge.call('active_planner.block', {
				projectId: pid,
				stepKey: step.stepKey,
				reason:
					step.objective?.trim() ||
					`Validation humaine requise pour l'étape « ${step.title} ».`,
				requestDecision: true,
			});
			await Promise.all([
				autopilot.loadForProject(pid, { quiet: true }),
				activePlanner.loadForContext(pid),
			]);
		} catch (error) {
			app.notify(
				'error',
				error instanceof Error ? error.message : 'Impossible de créer la carte de validation.',
			);
		} finally {
			openingOrphanGate = false;
		}
	}

	async function submitDecision(
		card: HumanDecisionCard,
		overrideText?: string,
		outcome: 'approved' | 'rejected' = 'approved',
	): Promise<void> {
		if (autopilot.busy || workspaceHub.locked) return;
		const note = (overrideText ?? responseText).trim();
		await autopilot.resolveDecision(card.decisionId, {
			...(card.kind === 'choice' && selectedOptionId ? { selectedOptionId } : {}),
			...(note ? { responseText: note } : {}),
			...(card.kind === 'review_segment' ? { outcome } : {}),
			...(card.kind === 'provide_asset' && providedPath.trim()
				? { providedPath: providedPath.trim() }
				: {}),
			...(card.kind === 'choice' || card.kind === 'review_segment'
				? {
						rememberDirective,
						...(saveAsProjectSkill
							? { saveAsProjectSkill: true, projectSkillScope: 'phase' as const }
							: {}),
					}
				: {}),
		});
	}

	async function pickAssetFile(): Promise<void> {
		if (autopilot.busy || workspaceHub.locked) return;
		try {
			const res = await bridge.call<string | { path?: string } | null>(
				'work_panel.pick_media_file',
				{},
			);
			const picked = typeof res === 'string' ? res : res?.path ?? '';
			if (picked) providedPath = picked;
		} catch {
			// Ignorer l'annulation du sélecteur de fichier
		}
	}

	function handleKeydown(event: KeyboardEvent, allowCompact = false): void {
		if (compact && !allowCompact) return;
		if (isImeComposing(event)) return;
		const card = selectedCard;
		if (!card) return;
		const targetEl = resolveEventElement(event.target);
		const inField = isEditableKeyboardTarget(event.target);
		const insideInbox = Boolean(targetEl && inboxEl?.contains(targetEl));

		if (
			(event.ctrlKey || event.metaKey) &&
			!event.altKey &&
			!isAltGrModified(event) &&
			event.key === 'Enter'
		) {
			if (inField && !insideInbox) return;
			if (canSubmit(card)) {
				event.preventDefault();
				void submitDecision(card);
			}
			return;
		}

		if (inField) return;

		if (
			!event.ctrlKey &&
			!event.metaKey &&
			!event.altKey &&
			(event.key === 'ArrowDown' || event.key === 'ArrowUp')
		) {
			if (filteredDecisions.length === 0) return;
			event.preventDefault();
			const idx = filteredDecisions.findIndex((d) => d.decisionId === card.decisionId);
			const delta = event.key === 'ArrowDown' ? 1 : -1;
			const nextIdx = (idx + delta + filteredDecisions.length) % filteredDecisions.length;
			selectedDecisionId = filteredDecisions[nextIdx].decisionId;
			return;
		}

		if (
			card.kind === 'choice' &&
			!event.ctrlKey &&
			!event.metaKey &&
			!event.altKey &&
			!isAltGrModified(event) &&
			/^[1-9]$/.test(event.key)
		) {
			const opt = card.options[Number(event.key) - 1];
			if (opt) {
				event.preventDefault();
				selectedOptionId = opt.id;
			}
		}
	}
</script>

<svelte:window onkeydown={handleKeydown} />

{#if autopilot.scopedPendingDecisions.length === 0}
	<div class="gov-inbox-zero" class:gov-compact={compact}>
		{#if activeOrphanHumanGate}
			<div class="gov-zero-card" role="status" aria-live="polite">
				<span class="gov-badge warn">Porte humaine active ◆</span>
				<h2 class="gov-detail-title">
					Validation humaine requise : {activeOrphanHumanGate.title}
				</h2>
				<p class="gov-muted">
					{activeOrphanHumanGate.objective ||
						"Une étape de validation humaine est active sur ce projet. Ouvrez l'espace dédié pour contrôler le travail puis ouvrez la carte de validation."}
				</p>
				<div class="gov-row-inline">
					<button
						type="button"
						class="btn primary sm"
						onclick={() => autopilot.openStepInspectionContext(activeOrphanHumanGate)}
					>
						Ouvrir l'espace à vérifier
					</button>
					<button
						type="button"
						class="btn sm"
						disabled={openingOrphanGate || workspaceHub.locked}
						onclick={() => void openCardForOrphanGate(activeOrphanHumanGate)}
					>
						{openingOrphanGate ? 'Ouverture…' : 'Ouvrir la carte de validation'}
					</button>
				</div>
			</div>
		{:else}
			<div class="gov-zero-card">
				<div class="gov-zero-icon">
					<Icon name="check" size={22} />
				</div>
				<h2 class="gov-detail-title">Aucune décision humaine en attente</h2>
				<p class="gov-muted">
					Les agents disposent de toutes les validations nécessaires pour avancer en autonomie.
				</p>
			</div>
		{/if}

		<div class="gov-zero-grid">
			<div class="gov-card">
				<h3 class="gov-card-title">Prochaine porte humaine prévue</h3>
				{#if nextHumanGate}
					<div class="gov-list-row">
						<div>
							<strong>{nextHumanGate.title}</strong>
							<div class="gov-muted">Étape : {nextHumanGate.stepKey}</div>
						</div>
						<div class="gov-row-inline">
							<button
								type="button"
								class="btn sm"
								onclick={() => autopilot.openStepInspectionContext(nextHumanGate)}
							>
								Ouvrir la vue
							</button>
							<button
								type="button"
								class="btn ghost sm"
								onclick={() => {
									activePlanner.setWorkspaceMode('plan');
									app.openScreen('planner_canvas');
								}}
							>
								Plan Projet
							</button>
						</div>
					</div>
				{:else}
					<div class="gov-muted">Aucune porte humaine planifiée sur les étapes restantes.</div>
				{/if}
			</div>

			<div class="gov-card">
				<h3 class="gov-card-title">Activité & baux agents en cours</h3>
				{#if activeAgentLeases.length > 0}
					<div class="gov-list-rows">
						{#each activeAgentLeases.slice(0, 3) as lease (lease.leaseId)}
							<div class="gov-list-row">
								<div>
									<strong>{lease.ownerId}</strong>
									<div class="gov-muted">{lease.taskSummary || lease.scopeKind}</div>
								</div>
								<span class="gov-badge accent">{lease.scopeKind}</span>
							</div>
						{/each}
					</div>
				{:else}
					<div class="gov-muted">Aucun agent n'occupe de zone actuellement.</div>
				{/if}
				<div>
					<button type="button" class="btn ghost sm" onclick={onOpenRules}>
						Ouvrir Règles & Cadence
					</button>
				</div>
			</div>
		</div>
	</div>
{:else}
	<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
	<div
		bind:this={inboxEl}
		class={compact ? 'gov-compact-inbox' : 'gov-split'}
		role="region"
		aria-label="Boîte de décisions"
		onkeydown={compact
			? (e) => {
					if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') handleKeydown(e, true);
				}
			: undefined}
	>
		{#if compact}
			{@const currentIdx = Math.max(0, sortedDecisions.findIndex((d) => d.decisionId === selectedCard?.decisionId))}
			<div class="gov-compact-nav">
				<button
					type="button"
					class="btn xs"
					aria-label="Décision précédente"
					disabled={sortedDecisions.length <= 1}
					onclick={() => {
						const prevIdx = (currentIdx - 1 + sortedDecisions.length) % sortedDecisions.length;
						selectedDecisionId = sortedDecisions[prevIdx].decisionId;
					}}
				>
					‹
				</button>
				<span class="gov-compact-counter">{currentIdx + 1}/{sortedDecisions.length}</span>
				<button
					type="button"
					class="btn xs"
					aria-label="Décision suivante"
					disabled={sortedDecisions.length <= 1}
					onclick={() => {
						const nextIdx = (currentIdx + 1) % sortedDecisions.length;
						selectedDecisionId = sortedDecisions[nextIdx].decisionId;
					}}
				>
					›
				</button>
				<select
					class="gov-compact-select"
					aria-label="Sélectionner une décision"
					value={selectedCard?.decisionId ?? ''}
					onchange={(e) => (selectedDecisionId = e.currentTarget.value)}
				>
					{#each sortedDecisions as item (item.decisionId)}
						<option value={item.decisionId}>
							{item.blocking ? '◆ ' : ''}{item.title}
						</option>
					{/each}
				</select>
			</div>
		{:else}
			<div class="gov-list-col">
				<div class="gov-filter-bar" role="group" aria-label="Filtrer les décisions">
					{#each [
						{ id: 'all', label: 'Toutes' },
						{ id: 'blocking', label: 'Bloquantes ◆' },
						{ id: 'choice', label: 'Choix' },
						{ id: 'review_segment', label: 'Revue' },
						{ id: 'provide_asset', label: 'Apports' },
						{ id: 'unlock_gate', label: 'Déblocages' },
					] as f (f.id)}
						<button
							type="button"
							class="gov-filter-chip"
							class:active={filterKind === f.id}
							onclick={() => (filterKind = f.id as FilterKind)}
						>
							{f.label}
						</button>
					{/each}
				</div>

				<div class="gov-queue-list">
					{#each filteredDecisions as item (item.decisionId)}
						<button
							type="button"
							class="gov-queue-item"
							class:selected={selectedCard?.decisionId === item.decisionId}
							onclick={() => (selectedDecisionId = item.decisionId)}
						>
							<div class="gov-queue-item-top">
								<span class="gov-badge">{KIND_LABELS[item.kind]}</span>
								{#if item.blocking}
									<span class="gov-badge warn">Bloquant</span>
								{/if}
								<span class="gov-muted">{STAGE_LABELS[item.stage]}</span>
							</div>
							<div class="gov-queue-item-title">{item.title}</div>
							<div class="gov-queue-item-meta">
								{#if autopilot.scopeMode === 'channel' && item.projectId}
									{projectTitleFor(item.projectId)} ·
								{/if}
								{item.requestedByAgent}
							</div>
						</button>
					{/each}
				</div>
			</div>
		{/if}

		{#if selectedCard}
			{@const targetView = resolveDecisionStudioView(selectedCard)}
			<div class="gov-detail-col">
				<div class="gov-detail-head">
					<div class="gov-detail-badges">
						<span class="gov-badge accent">{KIND_LABELS[selectedCard.kind]}</span>
						{#if selectedCard.blocking}
							<span class="gov-badge warn">Bloquant</span>
						{/if}
						<span class="gov-badge">{STAGE_LABELS[selectedCard.stage]}</span>
						{#if selectedCard.projectId}
							<span class="gov-badge">{projectTitleFor(selectedCard.projectId)}</span>
						{/if}
					</div>
					<h2 class="gov-detail-title">{selectedCard.title}</h2>
					<div class="gov-detail-author">
						Demandé par <strong>{selectedCard.requestedByAgent}</strong> ·
						{formatDate(selectedCard.createdAtMs)}
					</div>
				</div>

				<div class="gov-prompt-box">{selectedCard.prompt}</div>

				{#if hasContextJump(selectedCard)}
					<div class="gov-row-inline">
						<button
							type="button"
							class="btn sm"
							onclick={() => autopilot.openDecisionContext(selectedCard)}
						>
							{describeDecisionTarget(selectedCard)}
						</button>
						{#if selectedCard.kind === 'review_segment' && targetView === 'montage_video'}
							<button
								type="button"
								class="btn ghost sm"
								onclick={() => app.openStudioView('video_review')}
							>
								Lecteur vidéo
							</button>
							<button
								type="button"
								class="btn ghost sm"
								onclick={() => autopilot.openStoryboardView(selectedCard.projectId)}
							>
								Storyboard
							</button>
						{/if}
					</div>
				{/if}

				{#if proofSessionIds.length > 0}
					{#key selectedCard.decisionId}
						<GovernanceAudioProof
							sessionIds={proofSessionIds}
							selectedSessionId={selectedCard.kind === 'choice'
								? selectedCard.options.find((o) => o.id === selectedOptionId)?.voiceSessionId
								: undefined}
							{compact}
							onSelectSession={selectOptionForSession}
						/>
					{/key}
				{/if}

				{#if selectedCard.kind === 'choice'}
					<div class="gov-options-grid">
						{#each selectedCard.options as opt, idx (opt.id)}
							<button
								type="button"
								class="gov-option-card"
								class:selected={selectedOptionId === opt.id}
								onclick={() => (selectedOptionId = opt.id)}
							>
								<div class="gov-option-head">
									<span class="gov-kbd">{idx + 1}</span>
									<strong>{opt.label}</strong>
								</div>
								{#if opt.summary}
									<div class="gov-option-summary">{opt.summary}</div>
								{/if}
							</button>
						{/each}
					</div>
					<div class="gov-field">
						<label class="gov-label" for="gov-choice-note">Note facultative</label>
						<textarea
							id="gov-choice-note"
							class="gov-textarea"
							rows="2"
							bind:value={responseText}
							placeholder="Précision ou consigne complémentaire…"
						></textarea>
					</div>
				{:else if selectedCard.kind === 'review_segment'}
					<div class="gov-field">
						<label class="gov-label" for="gov-review-note">
							Votre retour / consignes de retouche
						</label>
						<textarea
							id="gov-review-note"
							class="gov-textarea"
							rows="4"
							bind:value={responseText}
							placeholder="Décrivez les ajustements souhaités ou validez directement…"
						></textarea>
					</div>
				{:else if selectedCard.kind === 'provide_asset'}
					<div class="gov-field">
						<div class="gov-label">
							Média attendu : <strong>{selectedCard.expectedAssetKind || 'Fichier'}</strong>
						</div>
						<div class="gov-row-inline">
							<button
								type="button"
								class="btn sm"
								disabled={autopilot.busy || workspaceHub.locked}
								onclick={() => void pickAssetFile()}
							>
								Choisir un fichier…
							</button>
							<input
								type="text"
								class="gov-input"
								bind:value={providedPath}
								placeholder="Chemin du fichier ou référence…"
							/>
						</div>
						<textarea
							class="gov-textarea"
							rows="2"
							bind:value={responseText}
							placeholder="Note facultative sur le média fourni…"
						></textarea>
					</div>
				{:else if selectedCard.kind === 'unlock_gate'}
					<div class="gov-banner notice">
						Cette porte bloque la suite de la phase <strong>{STAGE_LABELS[selectedCard.stage]}</strong>.
					</div>
				{/if}

				{#if selectedCard.kind === 'choice' || selectedCard.kind === 'review_segment'}
					<div class="gov-learning-box">
						<label class="gov-check-row">
							<input type="checkbox" bind:checked={rememberDirective} />
							<span>
								<strong>Mémoriser comme directive pour cette chaîne</strong>
								<span class="gov-check-hint">
									Les agents appliqueront ce choix automatiquement sur les prochains projets.
								</span>
							</span>
						</label>
						<label class="gov-check-row">
							<input type="checkbox" bind:checked={saveAsProjectSkill} />
							<span>
								<strong>Enregistrer en Skill Projet sur cette phase</strong>
								<span class="gov-check-hint">
									Réutilisable comme règle locale pour cette phase du projet.
								</span>
							</span>
						</label>
					</div>
				{/if}

				<div class="gov-detail-footer">
					<div class="gov-row-inline">
						{#if selectedCard.kind === 'review_segment'}
							<button
								type="button"
								class="btn primary sm"
								disabled={!canSubmit(selectedCard)}
								onclick={() => void submitDecision(selectedCard, responseText || 'Validé')}
							>
								Valider ce passage (Ctrl+Entrée)
							</button>
							<button
								type="button"
								class="btn sm"
								disabled={!canSubmit(selectedCard)}
								onclick={() =>
									void submitDecision(
										selectedCard,
										responseText.trim() || 'Retouche demandée',
										'rejected',
									)}
							>
								Demander une retouche
							</button>
						{:else if selectedCard.kind === 'unlock_gate'}
							<button
								type="button"
								class="btn primary sm"
								disabled={!canSubmit(selectedCard)}
								onclick={() => void submitDecision(selectedCard, 'Approuvé')}
							>
								Approuver & Débloquer (Ctrl+Entrée)
							</button>
						{:else}
							<button
								type="button"
								class="btn primary sm"
								disabled={!canSubmit(selectedCard)}
								onclick={() => void submitDecision(selectedCard)}
							>
								Valider la décision (Ctrl+Entrée)
							</button>
						{/if}
					</div>

					<button
						type="button"
						class="btn ghost sm"
						disabled={autopilot.busy || workspaceHub.locked}
						onclick={() => void autopilot.dismissDecision(selectedCard.decisionId)}
					>
						Ignorer cette demande
					</button>
				</div>
			</div>
		{/if}
	</div>
{/if}
