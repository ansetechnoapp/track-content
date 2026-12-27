<script lang="ts">
  import { textAudio } from '../../../lib/textAudio.svelte';
  import {
    ANIMATED_PROPERTY_LABELS,
    CURVE_KIND_LABELS,
    TEXT_ANIMATION_TARGET_LABELS,
    TEXT_RECIPE_LABELS,
    TEXT_ROLE_LABELS,
  } from '../../../lib/catalog';
  import type {
    TextAnimation,
    TextAnimationProperty,
    TextAnimationTarget,
    TextRecipe,
    TextRole,
    TextTreatment,
  } from '../../../lib/textAudioTypes';
  import type { TextClip } from '../../../lib/types';

  const clip = $derived(textAudio.selectedTextClip) as TextClip | null;
  const draft = $derived(textAudio.treatmentDraft);
  const animations = $derived(textAudio.animations);
  const decorations = $derived(textAudio.decorations);

  const RECIPES: TextRecipe[] = [
    'fade',
    'slide',
    'group_reveal',
    'word_reveal',
    'word_emphasis',
    'frame_reveal',
  ];
  const ROLES: TextRole[] = ['narration', 'subtitle', 'graphic'];
  const TARGETS: TextAnimationTarget[] = ['token', 'group', 'block'];
  const PROPERTIES: TextAnimationProperty[] = [
    'position_x',
    'position_y',
    'scale_x',
    'scale_y',
    'rotation_degrees',
    'opacity',
    'reveal_progress',
  ];

  let keyProperty = $state<TextAnimationProperty>('opacity');
  let keyFrame = $state(0);
  let keyValue = $state(1);
  let keyCurve = $state<'hold' | 'linear' | 'cubic_bezier'>('linear');
  let lastClipId = '';

  $effect(() => {
    const id = textAudio.selectedClipId ?? '';
    if (id === lastClipId) return;
    lastClipId = id;
    textAudio.syncTreatmentDraft();
  });

  function patchClip(patch: Partial<TextClip>): void {
    if (!clip) return;
    void textAudio.applyEdits([{ action: 'update_text_clip', clip: { ...clip, ...patch } }]);
  }

  function patchDraft(patch: Partial<TextTreatment>): void {
    textAudio.updateTreatmentDraft(patch);
  }

  function addKeyframe(): void {
    if (!clip) return;
    const existing = animations[0];
    const key = {
      property: keyProperty,
      frame: Math.max(0, Math.round(keyFrame)),
      value: keyValue,
      interpolation: keyCurve,
    };
    const animation: TextAnimation = existing
      ? { ...existing, keys: [...(existing.keys ?? []), key] }
      : {
          animation_id: `anim-${Date.now().toString(36)}`,
          clip_id: clip.clip_id,
          target: 'block',
          keys: [key],
        };
    void textAudio.setAnimation(animation);
  }
</script>

<div class="tm-wrap">
  {#if !clip}
    <div class="tm-note muted">Sélectionne un clip texte pour régler son traitement.</div>
  {:else}
    <label class="tm-field">
      <span>Contenu texte</span>
      <textarea
        class="text-area"
        rows="2"
        value={clip.text}
        onchange={(event) => patchClip({ text: event.currentTarget.value })}
      ></textarea>
    </label>
    <label class="tm-field">
      <span>Taille ({Math.round(clip.font_size_px)} px)</span>
      <input
        class="tm-range"
        type="range"
        min="8"
        max="240"
        step="1"
        value={clip.font_size_px}
        onchange={(event) => patchClip({ font_size_px: Number(event.currentTarget.value) })}
      />
    </label>

    <div class="tm-block">
      <strong>Traitement texte</strong>
      <label class="tm-field">
        <span>Rôle</span>
        <select
          class="text-input"
          value={draft?.role ?? 'graphic'}
          onchange={(event) => patchDraft({ role: event.currentTarget.value as TextRole })}
        >
          {#each ROLES as role (role)}
            <option value={role}>{TEXT_ROLE_LABELS[role]}</option>
          {/each}
        </select>
      </label>
      <label class="tm-field">
        <span>Famille de police</span>
        <input
          class="text-input"
          value={draft?.font_family ?? ''}
          placeholder="Inter"
          onchange={(event) => patchDraft({ font_family: event.currentTarget.value || null })}
        />
      </label>
      <div class="tm-grid">
        <label class="tm-field">
          <span>Graisse</span>
          <input
            class="text-input"
            type="number"
            min="100"
            max="900"
            step="100"
            value={draft?.font_weight ?? 700}
            onchange={(event) => patchDraft({ font_weight: Number(event.currentTarget.value) })}
          />
        </label>
        <label class="tm-field">
          <span>Interligne</span>
          <input
            class="text-input"
            type="number"
            min="0.7"
            max="2.2"
            step="0.01"
            value={draft?.line_height ?? 1.08}
            onchange={(event) => patchDraft({ line_height: Number(event.currentTarget.value) })}
          />
        </label>
        <label class="tm-field">
          <span>Interlettrage</span>
          <input
            class="text-input"
            type="number"
            min="-8"
            max="24"
            step="0.5"
            value={draft?.letter_spacing_px ?? 0}
            onchange={(event) =>
              patchDraft({ letter_spacing_px: Number(event.currentTarget.value) })}
          />
        </label>
        <label class="tm-field">
          <span>Largeur max (%)</span>
          <input
            class="text-input"
            type="number"
            min="20"
            max="100"
            step="1"
            value={draft?.max_width_percent ?? 84}
            onchange={(event) =>
              patchDraft({ max_width_percent: Number(event.currentTarget.value) })}
          />
        </label>
      </div>
      <label class="tm-check">
        <input
          type="checkbox"
          checked={draft?.wrap ?? true}
          onchange={(event) => patchDraft({ wrap: event.currentTarget.checked })}
        />
        Retour à la ligne
      </label>
      <div class="tm-grid">
        <label class="tm-check">
          <input
            type="checkbox"
            checked={Boolean(draft?.outline)}
            onchange={(event) =>
              patchDraft({
                outline: event.currentTarget.checked
                  ? { color_hex: '#000000', width_px: 3 }
                  : null,
              })}
          />
          Contour
        </label>
        <label class="tm-check">
          <input
            type="checkbox"
            checked={Boolean(draft?.background)}
            onchange={(event) =>
              patchDraft({
                background: event.currentTarget.checked
                  ? { color_hex: '#000000CC', padding_x_px: 18, padding_y_px: 10, radius_px: 10 }
                  : null,
              })}
          />
          Arrière-plan
        </label>
        <label class="tm-check">
          <input
            type="checkbox"
            checked={Boolean(draft?.frame)}
            onchange={(event) =>
              patchDraft({
                frame: event.currentTarget.checked
                  ? { color_hex: '#FFFFFF', width_px: 2, padding_px: 18, radius_px: 10 }
                  : null,
              })}
          />
          Cadre
        </label>
        <label class="tm-check">
          <input
            type="checkbox"
            checked={Boolean(draft?.shadow)}
            onchange={(event) =>
              patchDraft({
                shadow: event.currentTarget.checked
                  ? { color_hex: '#000000', blur_px: 5, offset_x_px: 2, offset_y_px: 2 }
                  : null,
              })}
          />
          Ombre
        </label>
      </div>
      <button
        class="btn sm"
        disabled={!textAudio.treatmentDirty}
        onclick={() => void textAudio.saveTreatment()}
      >
        Enregistrer le traitement
      </button>
    </div>

    <div class="tm-grid">
      <label class="tm-field">
        <span>Couleur</span>
        <input
          class="text-input"
          type="color"
          value={clip.color_hex}
          onchange={(event) => patchClip({ color_hex: event.currentTarget.value })}
        />
      </label>
      <label class="tm-field">
        <span>Alignement</span>
        <select
          class="text-input"
          value={clip.alignment}
          onchange={(event) => patchClip({ alignment: event.currentTarget.value })}
        >
          <option value="left">Gauche</option>
          <option value="center">Centré</option>
          <option value="right">Droite</option>
        </select>
      </label>
      <label class="tm-field">
        <span>X (%)</span>
        <input
          class="text-input"
          type="number"
          step="1"
          value={Math.round(clip.x_percent)}
          onchange={(event) => patchClip({ x_percent: Number(event.currentTarget.value) })}
        />
      </label>
      <label class="tm-field">
        <span>Y (%)</span>
        <input
          class="text-input"
          type="number"
          step="1"
          value={Math.round(clip.y_percent)}
          onchange={(event) => patchClip({ y_percent: Number(event.currentTarget.value) })}
        />
      </label>
    </div>

    <div class="tm-block">
      <strong>Recettes d’animation</strong>
      <label class="tm-field">
        <span>Recette</span>
        <select
          class="text-input"
          value={textAudio.selectedRecipe}
          onchange={(event) => (textAudio.selectedRecipe = event.currentTarget.value as TextRecipe)}
        >
          {#each RECIPES as recipe (recipe)}
            <option value={recipe}>{TEXT_RECIPE_LABELS[recipe]}</option>
          {/each}
        </select>
      </label>
      <div class="tm-grid">
        <label class="tm-field">
          <span>Durée (images)</span>
          <input
            class="text-input"
            type="number"
            min="2"
            max="90"
            value={textAudio.recipeDurationFrames}
            onchange={(event) => (textAudio.recipeDurationFrames = Number(event.currentTarget.value))}
          />
        </label>
        <label class="tm-field">
          <span>Cible</span>
          <select
            class="text-input"
            value={textAudio.selectedTarget}
            onchange={(event) =>
              (textAudio.selectedTarget = event.currentTarget.value as TextAnimationTarget)}
          >
            {#each TARGETS as target (target)}
              <option value={target}>{TEXT_ANIMATION_TARGET_LABELS[target]}</option>
            {/each}
          </select>
        </label>
      </div>
      <button class="btn sm" onclick={() => void textAudio.applyRecipe()}>Appliquer</button>
    </div>

    <div class="tm-block">
      <button class="tm-collapse" onclick={() => (textAudio.keyframeEditorOpen = !textAudio.keyframeEditorOpen)}>
        {textAudio.keyframeEditorOpen ? '▾' : '▸'} Images clés ({animations.reduce((total, animation) => total + (animation.keys?.length ?? 0), 0)})
      </button>
      {#if textAudio.keyframeEditorOpen}
        <div class="tm-grid">
          <label class="tm-field">
            <span>Propriété</span>
            <select
              class="text-input"
              value={keyProperty}
              onchange={(event) =>
                (keyProperty = event.currentTarget.value as TextAnimationProperty)}
            >
              {#each PROPERTIES as property (property)}
                <option value={property}>{ANIMATED_PROPERTY_LABELS[property]}</option>
              {/each}
            </select>
          </label>
          <label class="tm-field">
            <span>Courbe</span>
            <select
              class="text-input"
              value={keyCurve}
              onchange={(event) =>
                (keyCurve = event.currentTarget.value as 'hold' | 'linear' | 'cubic_bezier')}
            >
              <option value="hold">{CURVE_KIND_LABELS.hold}</option>
              <option value="linear">{CURVE_KIND_LABELS.linear}</option>
              <option value="cubic_bezier">{CURVE_KIND_LABELS.cubic_bezier}</option>
            </select>
          </label>
          <label class="tm-field">
            <span>Image</span>
            <input
              class="text-input"
              type="number"
              min="0"
              value={keyFrame}
              onchange={(event) => (keyFrame = Number(event.currentTarget.value))}
            />
          </label>
          <label class="tm-field">
            <span>Valeur</span>
            <input
              class="text-input"
              type="number"
              step="0.05"
              value={keyValue}
              onchange={(event) => (keyValue = Number(event.currentTarget.value))}
            />
          </label>
        </div>
        <button class="btn sm" onclick={addKeyframe}>Ajouter la clé</button>
        {#each animations as animation (animation.animation_id)}
          <div class="tm-anim">
            <span class="mono">{animation.recipe ?? animation.target}</span>
            <span class="muted">{(animation.keys ?? []).length} clé(s)</span>
            <button
              class="btn xs"
              title="Supprimer cette animation"
              onclick={() => void textAudio.removeAnimation(animation.animation_id)}
            >
              ×
            </button>
          </div>
        {/each}
      {/if}
    </div>

    <div class="tm-block">
      <strong>Décorations sur mot</strong>
      <label class="tm-check">
        <input
          type="checkbox"
          checked={decorations.some((decoration) => decoration.kind === 'underline')}
          onchange={() => void textAudio.toggleDecoration('underline')}
        />
        Souligner le mot
      </label>
      <label class="tm-check">
        <input
          type="checkbox"
          checked={decorations.some((decoration) => decoration.kind === 'arrow')}
          onchange={() => void textAudio.toggleDecoration('arrow')}
        />
        Flèche vers le mot
      </label>
    </div>
  {/if}
</div>

<style>
  .tm-wrap {
    display: flex;
    flex-direction: column;
    gap: 8px;
    font-size: 11.5px;
  }
  .tm-field {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 11px;
  }
  .tm-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .tm-block {
    display: flex;
    flex-direction: column;
    gap: 6px;
    border-top: 1px solid var(--border-subtle, rgba(255, 255, 255, 0.08));
    padding-top: 7px;
  }
  .tm-check {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
  }
  .tm-range {
    width: 100%;
  }
  .tm-collapse {
    align-self: flex-start;
    background: none;
    border: none;
    color: var(--text-secondary);
    font-size: 11px;
    cursor: pointer;
    padding: 0;
  }
  .tm-anim {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
  }
  .tm-note {
    font-size: 11px;
  }
</style>
