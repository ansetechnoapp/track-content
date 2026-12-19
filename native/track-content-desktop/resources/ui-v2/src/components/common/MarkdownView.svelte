<script lang="ts">
  import Icon from '../Icon.svelte';

  let { content = '', compact = false }: { content?: string; compact?: boolean } = $props();

  type InlineToken = { kind: 'text' | 'strong' | 'em' | 'code'; value: string };
  type MdBlock =
    | { kind: 'heading'; level: 1 | 2 | 3; text: string }
    | { kind: 'code'; code: string; lang: string }
    | { kind: 'ul'; items: string[] }
    | { kind: 'ol'; items: string[] }
    | { kind: 'paragraph'; text: string };

  let copiedIdx = $state<number | null>(null);

  function parseBlocks(raw: string): MdBlock[] {
    const lines = raw.replace(/\r\n/g, '\n').split('\n');
    const blocks: MdBlock[] = [];
    let i = 0;

    while (i < lines.length) {
      const line = lines[i];
      const trimmed = line.trim();

      if (!trimmed) {
        i += 1;
        continue;
      }

      if (trimmed.startsWith('```')) {
        const lang = trimmed.slice(3).trim();
        const buf: string[] = [];
        i += 1;
        while (i < lines.length && !lines[i].trim().startsWith('```')) {
          buf.push(lines[i]);
          i += 1;
        }
        i += 1;
        blocks.push({ kind: 'code', code: buf.join('\n'), lang });
        continue;
      }

      const heading = /^(#{1,3})\s+(.*)$/.exec(trimmed);
      if (heading) {
        const level = heading[1].length as 1 | 2 | 3;
        blocks.push({ kind: 'heading', level, text: heading[2].trim() });
        i += 1;
        continue;
      }

      if (/^[-*]\s+/.test(trimmed)) {
        const items: string[] = [];
        while (i < lines.length && /^[-*]\s+/.test(lines[i].trim())) {
          items.push(lines[i].trim().replace(/^[-*]\s+/, ''));
          i += 1;
        }
        blocks.push({ kind: 'ul', items });
        continue;
      }

      if (/^\d+\.\s+/.test(trimmed)) {
        const items: string[] = [];
        while (i < lines.length && /^\d+\.\s+/.test(lines[i].trim())) {
          items.push(lines[i].trim().replace(/^\d+\.\s+/, ''));
          i += 1;
        }
        blocks.push({ kind: 'ol', items });
        continue;
      }

      const para: string[] = [];
      while (
        i < lines.length &&
        lines[i].trim() !== '' &&
        !lines[i].trim().startsWith('```') &&
        !/^(#{1,3})\s+/.test(lines[i].trim()) &&
        !/^[-*]\s+/.test(lines[i].trim()) &&
        !/^\d+\.\s+/.test(lines[i].trim())
      ) {
        para.push(lines[i].trim());
        i += 1;
      }
      if (para.length > 0) {
        blocks.push({ kind: 'paragraph', text: para.join(' ') });
      }
    }
    return blocks;
  }

  function parseInline(text: string): InlineToken[] {
    const tokens: InlineToken[] = [];
    const regex = /(`[^`]+`|\*\*[^*]+\*\*|\*[^*]+\*)/g;
    let last = 0;
    let match: RegExpExecArray | null;
    while ((match = regex.exec(text)) !== null) {
      if (match.index > last) {
        tokens.push({ kind: 'text', value: text.slice(last, match.index) });
      }
      const raw = match[0];
      if (raw.startsWith('`')) {
        tokens.push({ kind: 'code', value: raw.slice(1, -1) });
      } else if (raw.startsWith('**')) {
        tokens.push({ kind: 'strong', value: raw.slice(2, -2) });
      } else {
        tokens.push({ kind: 'em', value: raw.slice(1, -1) });
      }
      last = regex.lastIndex;
    }
    if (last < text.length) {
      tokens.push({ kind: 'text', value: text.slice(last) });
    }
    return tokens;
  }

  async function copyCode(text: string, idx: number): Promise<void> {
    try {
      await navigator.clipboard.writeText(text);
      copiedIdx = idx;
      window.setTimeout(() => {
        if (copiedIdx === idx) copiedIdx = null;
      }, 1500);
    } catch {
      // Clipboard indisponible
    }
  }

  let blocks = $derived(parseBlocks(content));
</script>

<div class="mdv-root" class:compact>
  {#each blocks as block, idx}
    {#if block.kind === 'heading'}
      {#if block.level === 1}
        <h3 class="mdv-h1">{block.text}</h3>
      {:else if block.level === 2}
        <h4 class="mdv-h2">{block.text}</h4>
      {:else}
        <h5 class="mdv-h3">{block.text}</h5>
      {/if}
    {:else if block.kind === 'code'}
      <div class="mdv-code-wrap">
        <button
          type="button"
          class="mdv-copy-btn"
          title="Copier le bloc"
          onclick={() => void copyCode(block.code, idx)}
        >
          <Icon name={copiedIdx === idx ? 'check' : 'copy'} size={12} />
          <span>{copiedIdx === idx ? 'Copié' : 'Copier'}</span>
        </button>
        <pre class="mdv-pre"><code>{block.code}</code></pre>
      </div>
    {:else if block.kind === 'ul'}
      <ul class="mdv-list">
        {#each block.items as item}
          <li>
            {#each parseInline(item) as tok}
              {#if tok.kind === 'strong'}<strong>{tok.value}</strong>
              {:else if tok.kind === 'em'}<em>{tok.value}</em>
              {:else if tok.kind === 'code'}<code class="mdv-inline-code">{tok.value}</code>
              {:else}{tok.value}{/if}
            {/each}
          </li>
        {/each}
      </ul>
    {:else if block.kind === 'ol'}
      <ol class="mdv-list">
        {#each block.items as item}
          <li>
            {#each parseInline(item) as tok}
              {#if tok.kind === 'strong'}<strong>{tok.value}</strong>
              {:else if tok.kind === 'em'}<em>{tok.value}</em>
              {:else if tok.kind === 'code'}<code class="mdv-inline-code">{tok.value}</code>
              {:else}{tok.value}{/if}
            {/each}
          </li>
        {/each}
      </ol>
    {:else}
      <p class="mdv-p">
        {#each parseInline(block.text) as tok}
          {#if tok.kind === 'strong'}<strong>{tok.value}</strong>
          {:else if tok.kind === 'em'}<em>{tok.value}</em>
          {:else if tok.kind === 'code'}<code class="mdv-inline-code">{tok.value}</code>
          {:else}{tok.value}{/if}
        {/each}
      </p>
    {/if}
  {/each}
</div>

<style>
  .mdv-root {
    display: flex;
    flex-direction: column;
    gap: 8px;
    font-size: 13px;
    line-height: 1.5;
    color: var(--text-primary);
  }
  .mdv-root.compact {
    font-size: 12px;
    gap: 6px;
  }
  .mdv-h1 {
    margin: 6px 0 2px;
    font-size: 15px;
    font-weight: 700;
    color: var(--text-primary);
  }
  .mdv-h2 {
    margin: 6px 0 2px;
    font-size: 13px;
    font-weight: 700;
    color: var(--text-primary);
    border-bottom: 1px solid var(--border-subtle);
    padding-bottom: 3px;
  }
  .mdv-h3 {
    margin: 4px 0 0;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-secondary);
  }
  .mdv-p {
    margin: 0;
    color: var(--text-secondary);
  }
  .mdv-list {
    margin: 0;
    padding-left: 18px;
    display: flex;
    flex-direction: column;
    gap: 3px;
    color: var(--text-secondary);
  }
  .mdv-inline-code {
    font-family: var(--font-mono);
    font-size: 0.92em;
    padding: 1px 4px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    color: var(--text-primary);
  }
  .mdv-code-wrap {
    position: relative;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
  }
  .mdv-copy-btn {
    position: absolute;
    top: 6px;
    right: 6px;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 7px;
    font-size: 11px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    color: var(--text-secondary);
    cursor: pointer;
  }
  .mdv-copy-btn:hover {
    border-color: var(--accent-stroke);
    color: var(--text-primary);
  }
  .mdv-pre {
    margin: 0;
    padding: 10px 12px;
    overflow-x: auto;
    font-family: var(--font-mono);
    font-size: 11.5px;
    line-height: 1.45;
    color: var(--text-primary);
  }
</style>
