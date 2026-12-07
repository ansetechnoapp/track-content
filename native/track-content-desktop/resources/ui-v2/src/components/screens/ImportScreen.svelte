<script lang="ts">
  import { rpc } from '../../lib/ipc';

  let d1Path = $state('');
  let d1Preview = $state<unknown>(null);
  let d1Receipt = $state<unknown>(null);
  let d1Busy = $state(false);
  let d1Error = $state<string | null>(null);

  let browserPath = $state('');
  let browserPreview = $state<unknown>(null);
  let browserReceipt = $state<unknown>(null);
  let browserBusy = $state(false);
  let browserError = $state<string | null>(null);

  async function previewD1() {
    d1Busy = true;
    d1Error = null;
    try {
      d1Preview = await rpc('import.d1.preview', { path: d1Path.trim() });
    } catch (e) {
      d1Error = e instanceof Error ? e.message : String(e);
    } finally {
      d1Busy = false;
    }
  }

  async function applyD1() {
    d1Busy = true;
    d1Error = null;
    try {
      d1Receipt = await rpc('import.d1.apply', { path: d1Path.trim() });
    } catch (e) {
      d1Error = e instanceof Error ? e.message : String(e);
    } finally {
      d1Busy = false;
    }
  }

  async function previewBrowser() {
    browserBusy = true;
    browserError = null;
    try {
      browserPreview = await rpc('import.browser.preview', { path: browserPath.trim() });
    } catch (e) {
      browserError = e instanceof Error ? e.message : String(e);
    } finally {
      browserBusy = false;
    }
  }

  async function applyBrowser() {
    browserBusy = true;
    browserError = null;
    try {
      browserReceipt = await rpc('import.browser.apply', { path: browserPath.trim() });
    } catch (e) {
      browserError = e instanceof Error ? e.message : String(e);
    } finally {
      browserBusy = false;
    }
  }
</script>

<div class="page-header">
  <div>
    <div class="panel-eyebrow">Migration &amp; Sauvegarde</div>
    <h1 class="page-title">Importer des projets</h1>
    <p class="page-sub">Import lecture seule puis confirmation sécurisée (SQLite D1 &amp; export navigateur JSON).</p>
  </div>
</div>

<div style="display:grid; grid-template-columns:1fr 1fr; gap:14px;">
  <section class="card">
    <h2 style="margin:0 0 6px; font-size:15px;">Base SQLite D1 (<code>*.sqlite</code>)</h2>
    <p class="sec" style="margin:0 0 10px; font-size:12px;">
      Prévisualisation lecture seule avec empreinte SHA-256 avant fusion.
    </p>
    <div style="display:flex; gap:8px; margin-bottom:10px;">
      <input class="text-input" style="flex:1;" placeholder="Chemin vers *.sqlite…" bind:value={d1Path} />
      <button type="button" class="btn sm" disabled={d1Busy || !d1Path.trim()} onclick={() => void previewD1()}>
        Prévisualiser
      </button>
      <button type="button" class="btn sm primary" disabled={d1Busy || !d1Preview} onclick={() => void applyD1()}>
        Confirmer l’import
      </button>
    </div>
    {#if d1Error}<div class="sec" style="color:var(--danger);">{d1Error}</div>{/if}
    {#if d1Preview}<pre class="preview-receipt mono">{JSON.stringify(d1Preview, null, 2)}</pre>{/if}
    {#if d1Receipt}<pre class="preview-receipt mono">{JSON.stringify(d1Receipt, null, 2)}</pre>{/if}
  </section>

  <section class="card">
    <h2 style="margin:0 0 6px; font-size:15px;">Export navigateur (<code>localStorage / IndexedDB *.json</code>)</h2>
    <p class="sec" style="margin:0 0 10px; font-size:12px;">
      Import d’un export JSON (≤ 512 Mio) avec détection des conflits.
    </p>
    <div style="display:flex; gap:8px; margin-bottom:10px;">
      <input class="text-input" style="flex:1;" placeholder="Chemin vers *.json…" bind:value={browserPath} />
      <button type="button" class="btn sm" disabled={browserBusy || !browserPath.trim()} onclick={() => void previewBrowser()}>
        Prévisualiser
      </button>
      <button type="button" class="btn sm primary" disabled={browserBusy || !browserPreview} onclick={() => void applyBrowser()}>
        Confirmer l’import
      </button>
    </div>
    {#if browserError}<div class="sec" style="color:var(--danger);">{browserError}</div>{/if}
    {#if browserPreview}<pre class="preview-receipt mono">{JSON.stringify(browserPreview, null, 2)}</pre>{/if}
    {#if browserReceipt}<pre class="preview-receipt mono">{JSON.stringify(browserReceipt, null, 2)}</pre>{/if}
  </section>
</div>
