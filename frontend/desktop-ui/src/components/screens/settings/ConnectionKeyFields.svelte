<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { ConnectionServiceStatus } from '../../../lib/connectionsHub.svelte';

  interface KeyField {
    key: string;
    placeholder: string;
    type?: 'password' | 'text' | 'url';
  }

  const FIELDS: Record<string, KeyField[]> = {
    cloudflare: [
      { key: 'accountId', placeholder: 'Cloudflare Account ID (32 car. hex dans l’URL)' },
      { key: 'apiKey', placeholder: 'Cloudflare API Token (Workers AI)' },
      { key: 'edgeUrl', placeholder: 'URL Index Edge *.workers.dev (optionnel)', type: 'url' },
      { key: 'edgeToken', placeholder: 'EDGE_ADMIN_TOKEN (optionnel)' },
    ],
    b2: [
      { key: 'keyId', placeholder: 'Backblaze keyID' },
      { key: 'appKey', placeholder: 'Backblaze applicationKey (affichée 1 seule fois)' },
      { key: 'bucketId', placeholder: 'Backblaze Bucket ID (alphanumérique, pas le nom)' },
    ],
    cloudinary: [
      { key: 'cloudName', placeholder: 'Cloud Name (en minuscules, en haut d’API Keys)', type: 'text' },
      { key: 'apiKey', placeholder: 'API Key' },
      { key: 'apiSecret', placeholder: 'API Secret' },
    ],
    imagekit: [
      { key: 'urlEndpoint', placeholder: 'URL-endpoint https://ik.imagekit.io/<ImageKitID>', type: 'url' },
      { key: 'privateKey', placeholder: 'Private Key (private_...)' },
    ],
    hf: [{ key: 'token', placeholder: 'Jeton Fine-grained Hugging Face (hf_…)' }],
    github: [{ key: 'token', placeholder: 'Jeton Fine-grained GitHub (github_pat_…)' }],
  };
  const SINGLE_KEY: KeyField[] = [{ key: 'apiKey', placeholder: 'Coller la clé ou le jeton…' }];

  let {
    service,
    busy,
    onSave,
    actions,
  }: {
    service: ConnectionServiceStatus;
    busy: boolean;
    onSave: (values: Record<string, string>) => Promise<boolean>;
    actions?: Snippet;
  } = $props();

  let drafts = $state<Record<string, string>>({});

  const fields = $derived(FIELDS[service.id] ?? SINGLE_KEY);
  const filled = $derived(fields.filter((field) => drafts[field.key]?.trim()));
  /** Première saisie : ces services ne fonctionnent qu'avec tous leurs champs. */
  const needsAll = $derived(
    (service.id === 'cloudinary' || service.id === 'imagekit') && !service.extra?.keyStored,
  );
  const canSave = $derived(needsAll ? filled.length === fields.length : filled.length > 0);

  function placeholderOf(field: KeyField): string {
    return field.key === 'edgeUrl' && service.extra?.edgeUrl
      ? String(service.extra.edgeUrl)
      : field.placeholder;
  }

  async function save() {
    const values = Object.fromEntries(filled.map((field) => [field.key, drafts[field.key].trim()]));
    if (await onSave(values)) drafts = {};
  }
</script>

{#each fields as field (field.key)}
  <input
    type={field.type ?? 'password'}
    class="key-input"
    autocomplete="off"
    spellcheck="false"
    aria-label="{service.label} : {field.placeholder}"
    placeholder={placeholderOf(field)}
    bind:value={drafts[field.key]}
  />
{/each}
<div class="key-actions">
  <button type="button" class="key-save" disabled={busy || !canSave} onclick={() => void save()}>Enregistrer</button>
  {@render actions?.()}
</div>

<style>
  .key-input { width: 100%; padding: 6px 9px; border-radius: var(--radius-sm); border: 1px solid var(--border-strong); background: var(--bg-canvas); color: var(--text-primary); font-size: 12px; }
  .key-actions { display: flex; align-items: center; flex-wrap: wrap; gap: 6px; }
  .key-save { padding: 6px 11px; border-radius: var(--radius-sm); border: 1px solid var(--accent); background: var(--accent); color: var(--accent-fg); font-size: 12px; font-weight: 600; cursor: pointer; }
  .key-save:hover:not(:disabled) { background: var(--accent-hover); }
  .key-save:disabled { opacity: 0.55; cursor: not-allowed; }
</style>
