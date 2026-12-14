<script lang="ts">
  import TextCreativeSystemSection from './TextCreativeSystemSection.svelte';
  import TextMotionSection from './TextMotionSection.svelte';
  import { textAudio } from '../../../lib/textAudio.svelte';
  import { PASSAGE_REVIEW_LABELS } from '../../../lib/catalog';

  let open = $state({
    creative: true,
    comprehension: false,
    motion: true,
    review: false,
  });

  let lastPassageId = $state<string | null>(null);
  $effect(() => {
    const pid = textAudio.selectedPassageId;
    if (pid && pid !== lastPassageId) {
      open.comprehension = true;
    }
    lastPassageId = pid;
  });

  const passage = $derived(textAudio.selectedPassage);
  const diagnostics = $derived(textAudio.selectedDiagnostics);
  const records = $derived(textAudio.reviewRecords);
  const selectedTokenId = $derived(textAudio.selectedTokenId);
  const accentActive = $derived(
    Boolean(
      passage?.accents?.some((accent) =>
        selectedTokenId ? accent.token_ids.includes(selectedTokenId) : accent.token_ids.length > 0,
      ),
    ),
  );
  const boundsLocked = $derived(passage?.timing_source === 'imported');

  function toggleAccent(): void {
    if (!passage) return;
    const accents = passage.accents ?? [];
    if (accentActive) {
      const next = selectedTokenId
        ? accents
            .map((accent) => ({
              ...accent,
              token_ids: accent.token_ids.filter((id) => id !== selectedTokenId),
            }))
            .filter((accent) => accent.token_ids.length > 0)
        : [];
      void textAudio.applyEdits([
        { action: 'upsert_passage', passage: { ...passage, accents: next } },
      ]);
      return;
    }
    if (!selectedTokenId) return;
    void textAudio.applyEdits([
      {
        action: 'upsert_passage',
        passage: {
          ...passage,
          accents: [...accents, { token_ids: [selectedTokenId], reason: 'Accent sémantique' }],
        },
      },
    ]);
  }

  function updateBound(edge: 'start' | 'end', seconds: number): void {
    if (!passage) return;
    const micros = Math.round(seconds * 1_000_000);
    void textAudio.updatePassageBounds(
      passage,
      edge === 'start' ? micros : passage.start_us,
      edge === 'end' ? micros : passage.end_us,
    );
  }
</script>

<div class="insp-wrap">
  <section class="insp-section">
    <button class="insp-head" onclick={() => (open.creative = !open.creative)}>
      {open.creative ? '▾' : '▸'} Système créatif
    </button>
    {#if open.creative}
      <div class="insp-body"><TextCreativeSystemSection /></div>
    {/if}
  </section>

  <section class="insp-section">
    <button class="insp-head" onclick={() => (open.comprehension = !open.comprehension)}>
      {open.comprehension ? '▾' : '▸'} Compréhension
    </button>
    {#if open.comprehension}
      <div class="insp-body">
        {#if passage}
          <label class="insp-check">
            <input
              type="checkbox"
              checked={accentActive}
              disabled={!selectedTokenId}
              onchange={toggleAccent}
            />
            Accent sémantique {selectedTokenId ? '' : '(sélectionne un mot-clé dans le passage)'}
          </label>
          <label class="insp-field">
            <span>Motif</span>
            <input
              class="text-input"
              value={passage.accents?.flatMap((accent) => accent.reason ?? []).join(', ') ?? ''}
              onchange={(event) => {
                const reason = event.currentTarget.value;
                void textAudio.applyEdits([
                  {
                    action: 'upsert_passage',
                    passage: {
                      ...passage,
                      accents: (passage.accents ?? []).map((accent) => ({ ...accent, reason })),
                    },
                  },
                ]);
              }}
            />
          </label>
          <label class="insp-field">
            <span>Intention</span>
            <input
              class="text-input"
              value={passage.intent ?? ''}
              onchange={(event) =>
                void textAudio.updatePassageNotes(passage, { intent: event.currentTarget.value })}
            />
          </label>
          <label class="insp-field">
            <span>Notes de placement</span>
            <textarea
              class="text-area"
              rows="2"
              value={passage.placement_notes ?? ''}
              onchange={(event) =>
                void textAudio.updatePassageNotes(passage, {
                  placement_notes: event.currentTarget.value,
                })}
            ></textarea>
          </label>
          <div class="insp-row">
            <label class="insp-field">
              <span>Début (s)</span>
              <input
                class="text-input"
                type="number"
                step="0.01"
                disabled={boundsLocked}
                value={(passage.start_us / 1_000_000).toFixed(2)}
                onchange={(event) => updateBound('start', Number(event.currentTarget.value))}
              />
            </label>
            <label class="insp-field">
              <span>Fin (s)</span>
              <input
                class="text-input"
                type="number"
                step="0.01"
                disabled={boundsLocked}
                value={(passage.end_us / 1_000_000).toFixed(2)}
                onchange={(event) => updateBound('end', Number(event.currentTarget.value))}
              />
            </label>
          </div>
          {#if boundsLocked}
            <div class="insp-note muted">Bornes verrouillées par la source importée.</div>
          {/if}
          <div class="insp-note muted">
            État : {PASSAGE_REVIEW_LABELS[passage.review_state]}
          </div>
        {:else}
          <div class="insp-note muted">Sélectionne un passage pour éditer sa compréhension.</div>
        {/if}
      </div>
    {/if}
  </section>

  <section class="insp-section">
    <button class="insp-head" onclick={() => (open.motion = !open.motion)}>
      {open.motion ? '▾' : '▸'} Texte &amp; mouvement
    </button>
    {#if open.motion}
      <div class="insp-body"><TextMotionSection /></div>
    {/if}
  </section>

  <section class="insp-section">
    <button class="insp-head" onclick={() => (open.review = !open.review)}>
      {open.review ? '▾' : '▸'} Revue
    </button>
    {#if open.review}
      <div class="insp-body">
        <div class="insp-block">
          <strong>{diagnostics.length} point(s) à contrôler</strong>
          {#each diagnostics as diagnostic, index (index)}
            <div class="insp-diag">
              <span class="insp-diag-sev">{diagnostic.severity ?? 'info'}</span>
              <span>{diagnostic.message ?? diagnostic.item_id ?? '—'}</span>
            </div>
          {/each}
          {#if diagnostics.length === 0}
            <div class="insp-note muted">Aucun diagnostic sur la sélection.</div>
          {/if}
        </div>

        <label class="insp-field">
          <span>Observation de revue</span>
          <textarea
            class="text-area"
            rows="2"
            bind:value={textAudio.newReviewDraft}
            placeholder="Décris ce qui doit être revu…"
          ></textarea>
        </label>
        <button
          class="btn sm"
          disabled={!textAudio.canAddReview}
          title={textAudio.reviewBlockedReason ?? 'Ajouter l’observation au montage actif'}
          onclick={() => void textAudio.addReview()}
        >
          Ajouter une observation
        </button>
        {#if textAudio.reviewBlockedReason}
          <div class="insp-note muted">{textAudio.reviewBlockedReason}</div>
        {/if}

        <div class="insp-block">
          <strong>Historique</strong>
          {#each records as record (record.review_id)}
            <div class="insp-review mono">
              Rév. {record.revision} · {record.author || 'Studio'} · {record.observation || '—'}
            </div>
          {/each}
          {#if records.length === 0}
            <div class="insp-note muted">Aucune observation enregistrée.</div>
          {/if}
        </div>
      </div>
    {/if}
  </section>
</div>

<style>
  .insp-wrap {
    display: flex;
    flex-direction: column;
    font-size: 12px;
    overflow: auto;
    height: 100%;
  }
  .insp-section {
    border-bottom: 1px solid var(--border-subtle, rgba(255, 255, 255, 0.08));
  }
  .insp-head {
    width: 100%;
    text-align: left;
    padding: 9px 10px;
    background: none;
    border: none;
    color: var(--text-primary);
    font-size: 11.5px;
    font-weight: 700;
    letter-spacing: 0.03em;
    cursor: pointer;
  }
  .insp-body {
    padding: 0 10px 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .insp-field {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 11px;
  }
  .insp-row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .insp-check {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
  }
  .insp-block {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 11.5px;
  }
  .insp-diag {
    display: flex;
    gap: 6px;
    font-size: 11px;
  }
  .insp-diag-sev {
    color: var(--warning);
    text-transform: uppercase;
    font-size: 9.5px;
    letter-spacing: 0.04em;
  }
  .insp-note {
    font-size: 10.5px;
  }
  .insp-review {
    font-size: 10.5px;
  }
</style>
