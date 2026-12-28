<script lang="ts">
  import { onMount, tick } from 'svelte';
  import {
    entityKindShortLabel,
    hasDragEntityPayload,
    readDragEntity,
    type TcDragEntity,
    type TcEntityKind,
  } from '../../lib/dragEntity';

  let {
    draftText,
    draftEntities,
    placeholder = 'Pose une question ou glisse un clip, un média ou un passage…',
    dropActive = false,
    focusSeq = 0,
    onDraftChange,
    onAttachEntity,
    onRemoveEntity,
    onSubmit,
    onDropStateChange,
  }: {
    draftText: string;
    draftEntities: TcDragEntity[];
    placeholder?: string;
    dropActive?: boolean;
    focusSeq?: number;
    onDraftChange: (next: string) => void;
    onAttachEntity: (entity: TcDragEntity, insertAt?: number) => void;
    onRemoveEntity: (kind: string, id: string) => void;
    onSubmit: () => void;
    onDropStateChange?: (active: boolean) => void;
  } = $props();

  let editorEl = $state<HTMLDivElement | null>(null);
  let lastRenderedText = '';
  let lastRenderedEntitySig = '';
  let savedCaretOffset = 0;

  const isEmpty = $derived(draftText.length === 0);

  export function getCaretOffset(): number {
    if (editorEl && document.activeElement === editorEl) {
      const off = computeCaretOffsetFromSelection();
      if (off !== null) {
        savedCaretOffset = off;
        return off;
      }
    }
    return Math.min(savedCaretOffset, draftText.length);
  }

  export function focusEnd(): void {
    if (!editorEl) return;
    editorEl.focus();
    placeCaretAtDraftOffset(draftText.length);
  }

  function glyphForKind(kind: TcEntityKind): string {
    switch (kind) {
      case 'clip':
        return '▸';
      case 'time_range':
        return '◷';
      case 'script_passage':
        return '¶';
      case 'media_asset':
        return '◫';
      case 'storyboard_plan':
        return '▦';
      case 'radar_video':
        return '◉';
      case 'frame_capture':
        return '▣';
      case 'plan_step':
        return '◈';
      case 'skill':
        return '✦';
      case 'project_file':
      default:
        return '▤';
    }
  }

  function entitySignature(list: TcDragEntity[]): string {
    return list.map((e) => `${e.kind}:${e.id}:${e.token}:${e.label}`).join('|');
  }

  function buildPillNode(entity: TcDragEntity): HTMLSpanElement {
    const pill = document.createElement('span');
    pill.className = 'lc-inline-pill';
    pill.contentEditable = 'false';
    pill.dataset.tcToken = entity.token;
    pill.dataset.tcKind = entity.kind;
    pill.dataset.tcId = entity.id;
    pill.title = `${entityKindShortLabel(entity.kind)} · ${entity.detail ?? entity.path ?? entity.label}`;

    const glyph = document.createElement('span');
    glyph.className = 'lc-inline-pill-glyph';
    glyph.textContent = glyphForKind(entity.kind);

    const text = document.createElement('span');
    text.className = 'lc-inline-pill-text';
    text.textContent = entity.label;

    const closeBtn = document.createElement('button');
    closeBtn.type = 'button';
    closeBtn.className = 'lc-inline-pill-x';
    closeBtn.dataset.tcRemove = '1';
    closeBtn.tabIndex = -1;
    closeBtn.setAttribute('aria-label', `Retirer ${entity.label}`);
    closeBtn.textContent = '×';

    pill.append(glyph, text, closeBtn);
    return pill;
  }

  function serializeNode(node: Node): string {
    if (node.nodeType === Node.TEXT_NODE) {
      return (node.nodeValue ?? '').replace(/\u200B/g, '');
    }
    if (node.nodeType !== Node.ELEMENT_NODE) return '';
    const el = node as HTMLElement;
    if (el.dataset.tcToken) {
      return el.dataset.tcToken;
    }
    if (el.tagName === 'BR') {
      return '\n';
    }
    let out = '';
    for (const child of Array.from(el.childNodes)) {
      out += serializeNode(child);
    }
    if (el.tagName === 'DIV' || el.tagName === 'P') {
      return out.startsWith('\n') ? out : `\n${out}`;
    }
    return out;
  }

  function serializeEditor(): string {
    if (!editorEl) return '';
    let raw = '';
    const children = Array.from(editorEl.childNodes);
    for (let i = 0; i < children.length; i += 1) {
      const node = children[i];
      if (
        i === children.length - 1 &&
        node.nodeType === Node.ELEMENT_NODE &&
        (node as HTMLElement).tagName === 'BR' &&
        raw.length === 0
      ) {
        continue;
      }
      const part = serializeNode(node);
      if (i === 0 && (node as HTMLElement).tagName === 'DIV' && part.startsWith('\n')) {
        raw += part.slice(1);
      } else {
        raw += part;
      }
    }
    return raw.replace(/\r\n/g, '\n');
  }

  function offsetBeforePoint(targetNode: Node, targetOffset: number): number {
    if (!editorEl) return draftText.length;
    let total = 0;
    let found = false;

    const walk = (node: Node): void => {
      if (found) return;
      if (node === targetNode) {
        if (node.nodeType === Node.TEXT_NODE) {
          const val = (node.nodeValue ?? '').slice(0, targetOffset).replace(/\u200B/g, '');
          total += val.length;
          found = true;
          return;
        }
        const kids = Array.from(node.childNodes);
        for (let i = 0; i < Math.min(targetOffset, kids.length); i += 1) {
          total += serializeNode(kids[i]).length;
        }
        found = true;
        return;
      }
      if (node.nodeType === Node.TEXT_NODE) {
        total += (node.nodeValue ?? '').replace(/\u200B/g, '').length;
        return;
      }
      if (node.nodeType === Node.ELEMENT_NODE) {
        const el = node as HTMLElement;
        if (el.dataset.tcToken) {
          if (el.contains(targetNode)) {
            total += el.dataset.tcToken.length;
            found = true;
            return;
          }
          total += el.dataset.tcToken.length;
          return;
        }
        if (el.tagName === 'BR') {
          total += 1;
          return;
        }
        for (const child of Array.from(el.childNodes)) {
          walk(child);
          if (found) return;
        }
      }
    };

    walk(editorEl);
    return total;
  }

  function computeCaretOffsetFromSelection(): number | null {
    if (!editorEl) return null;
    const sel = window.getSelection();
    if (!sel || sel.rangeCount === 0) return null;
    const range = sel.getRangeAt(0);
    if (!editorEl.contains(range.startContainer)) return null;
    return offsetBeforePoint(range.startContainer, range.startOffset);
  }

  function computeDropOffsetFromPoint(clientX: number, clientY: number): number {
    if (!editorEl) return draftText.length;
    const doc = document as Document & {
      caretPositionFromPoint?: (x: number, y: number) => { offsetNode: Node; offset: number } | null;
      caretRangeFromPoint?: (x: number, y: number) => Range | null;
    };
    if (typeof doc.caretPositionFromPoint === 'function') {
      const pos = doc.caretPositionFromPoint(clientX, clientY);
      if (pos && editorEl.contains(pos.offsetNode)) {
        return offsetBeforePoint(pos.offsetNode, pos.offset);
      }
    } else if (typeof doc.caretRangeFromPoint === 'function') {
      const range = doc.caretRangeFromPoint(clientX, clientY);
      if (range && editorEl.contains(range.startContainer)) {
        return offsetBeforePoint(range.startContainer, range.startOffset);
      }
    }
    return getCaretOffset();
  }

  function placeCaretAtDraftOffset(targetOffset: number): void {
    if (!editorEl) return;
    const sel = window.getSelection();
    if (!sel) return;
    const range = document.createRange();
    let remaining = Math.max(0, targetOffset);
    const children = Array.from(editorEl.childNodes);

    for (let i = 0; i < children.length; i += 1) {
      const node = children[i];
      if (node.nodeType === Node.TEXT_NODE) {
        const len = (node.nodeValue ?? '').length;
        if (remaining <= len) {
          range.setStart(node, remaining);
          range.collapse(true);
          sel.removeAllRanges();
          sel.addRange(range);
          return;
        }
        remaining -= len;
      } else if (node.nodeType === Node.ELEMENT_NODE) {
        const el = node as HTMLElement;
        const tokenLen = el.dataset.tcToken ? el.dataset.tcToken.length : el.tagName === 'BR' ? 1 : 0;
        if (remaining <= tokenLen) {
          range.setStart(editorEl, remaining === 0 ? i : i + 1);
          range.collapse(true);
          sel.removeAllRanges();
          sel.addRange(range);
          return;
        }
        remaining -= tokenLen;
      }
    }

    range.selectNodeContents(editorEl);
    range.collapse(false);
    sel.removeAllRanges();
    sel.addRange(range);
  }

  function renderDraftIntoEditor(targetCaretOffset?: number): void {
    if (!editorEl) return;
    const byToken = new Map<string, TcDragEntity>();
    for (const ent of draftEntities) {
      byToken.set(ent.token, ent);
    }

    const frag = document.createDocumentFragment();
    const tokenRe = /\[@[a-z]+:[a-zA-Z0-9._:-]+\]/g;
    let lastIndex = 0;
    let match: RegExpExecArray | null;

    const appendPlain = (chunk: string): void => {
      if (!chunk) return;
      const lines = chunk.split('\n');
      for (let i = 0; i < lines.length; i += 1) {
        if (lines[i]) frag.appendChild(document.createTextNode(lines[i]));
        if (i < lines.length - 1) frag.appendChild(document.createElement('br'));
      }
    };

    while ((match = tokenRe.exec(draftText)) !== null) {
      const token = match[0];
      const entity = byToken.get(token);
      if (!entity) continue;
      if (match.index > lastIndex) {
        appendPlain(draftText.slice(lastIndex, match.index));
      }
      frag.appendChild(buildPillNode(entity));
      lastIndex = match.index + token.length;
    }

    if (lastIndex < draftText.length) {
      appendPlain(draftText.slice(lastIndex));
    }

    editorEl.replaceChildren(frag);
    lastRenderedText = draftText;
    lastRenderedEntitySig = entitySignature(draftEntities);

    if (typeof targetCaretOffset === 'number') {
      placeCaretAtDraftOffset(targetCaretOffset);
      savedCaretOffset = Math.min(targetCaretOffset, draftText.length);
    }
  }

  function syncFromDom(): void {
    const next = serializeEditor();
    lastRenderedText = next;
    const caret = computeCaretOffsetFromSelection();
    if (caret !== null) savedCaretOffset = caret;
    if (next !== draftText) {
      onDraftChange(next);
    }
  }

  function handleInput(): void {
    syncFromDom();
  }

  function handleClick(event: MouseEvent): void {
    const target = event.target as HTMLElement | null;
    const removeBtn = target?.closest('[data-tc-remove="1"]') as HTMLElement | null;
    if (removeBtn) {
      event.preventDefault();
      event.stopPropagation();
      const pill = removeBtn.closest('.lc-inline-pill') as HTMLElement | null;
      const kind = pill?.dataset.tcKind;
      const id = pill?.dataset.tcId;
      if (kind && id) {
        onRemoveEntity(kind, id);
        void tick().then(() => editorEl?.focus());
      }
      return;
    }
    const caret = computeCaretOffsetFromSelection();
    if (caret !== null) savedCaretOffset = caret;
  }

  function handleKeydown(event: KeyboardEvent): void {
    if (event.key === 'Enter' && !event.shiftKey) {
      event.preventDefault();
      onSubmit();
      return;
    }

    if (event.key === 'Backspace' && editorEl) {
      const sel = window.getSelection();
      if (sel && sel.isCollapsed && sel.rangeCount > 0) {
        const range = sel.getRangeAt(0);
        let prevPill: HTMLElement | null = null;
        if (range.startContainer === editorEl && range.startOffset > 0) {
          const prev = editorEl.childNodes[range.startOffset - 1];
          if (prev instanceof HTMLElement && prev.dataset.tcToken) prevPill = prev;
        } else if (range.startContainer.nodeType === Node.TEXT_NODE && range.startOffset === 0) {
          const prev = range.startContainer.previousSibling;
          if (prev instanceof HTMLElement && prev.dataset.tcToken) prevPill = prev;
        }
        if (prevPill) {
          event.preventDefault();
          const kind = prevPill.dataset.tcKind;
          const id = prevPill.dataset.tcId;
          prevPill.remove();
          syncFromDom();
          if (kind && id) onRemoveEntity(kind, id);
          return;
        }
      }
    }

    if (event.key === 'Delete' && editorEl) {
      const sel = window.getSelection();
      if (sel && sel.isCollapsed && sel.rangeCount > 0) {
        const range = sel.getRangeAt(0);
        let nextPill: HTMLElement | null = null;
        if (range.startContainer === editorEl) {
          const next = editorEl.childNodes[range.startOffset];
          if (next instanceof HTMLElement && next.dataset.tcToken) nextPill = next;
        } else if (
          range.startContainer.nodeType === Node.TEXT_NODE &&
          range.startOffset === (range.startContainer.nodeValue?.length ?? 0)
        ) {
          const next = range.startContainer.nextSibling;
          if (next instanceof HTMLElement && next.dataset.tcToken) nextPill = next;
        }
        if (nextPill) {
          event.preventDefault();
          const kind = nextPill.dataset.tcKind;
          const id = nextPill.dataset.tcId;
          nextPill.remove();
          syncFromDom();
          if (kind && id) onRemoveEntity(kind, id);
          return;
        }
      }
    }
  }

  function handleKeyup(): void {
    const caret = computeCaretOffsetFromSelection();
    if (caret !== null) savedCaretOffset = caret;
  }

  function handlePaste(event: ClipboardEvent): void {
    event.preventDefault();
    const plain = event.clipboardData?.getData('text/plain') ?? '';
    if (!plain || !editorEl) return;
    const sel = window.getSelection();
    if (!sel || sel.rangeCount === 0) {
      onDraftChange(`${draftText}${plain}`);
      return;
    }
    const range = sel.getRangeAt(0);
    if (!editorEl.contains(range.startContainer)) return;
    range.deleteContents();
    const lines = plain.replace(/\r\n/g, '\n').split('\n');
    const frag = document.createDocumentFragment();
    let lastNode: Node | null = null;
    for (let i = 0; i < lines.length; i += 1) {
      if (lines[i]) {
        lastNode = document.createTextNode(lines[i]);
        frag.appendChild(lastNode);
      }
      if (i < lines.length - 1) {
        lastNode = document.createElement('br');
        frag.appendChild(lastNode);
      }
    }
    range.insertNode(frag);
    if (lastNode) {
      const after = document.createRange();
      after.setStartAfter(lastNode);
      after.collapse(true);
      sel.removeAllRanges();
      sel.addRange(after);
    }
    syncFromDom();
  }

  function handleDragOver(event: DragEvent): void {
    if (!hasDragEntityPayload(event.dataTransfer)) return;
    event.preventDefault();
    if (event.dataTransfer) event.dataTransfer.dropEffect = 'copy';
    onDropStateChange?.(true);
  }

  function handleDrop(event: DragEvent): void {
    onDropStateChange?.(false);
    const entity = readDragEntity(event.dataTransfer);
    if (!entity) return;
    event.preventDefault();
    event.stopPropagation();
    const dropOffset = computeDropOffsetFromPoint(event.clientX, event.clientY);
    savedCaretOffset = dropOffset;
    onAttachEntity(entity, dropOffset);
    void tick().then(() => {
      const afterToken = draftText.indexOf(entity.token);
      const target = afterToken >= 0 ? afterToken + entity.token.length + 1 : draftText.length;
      editorEl?.focus();
      placeCaretAtDraftOffset(Math.min(target, draftText.length));
    });
  }

  onMount(() => {
    renderDraftIntoEditor();
  });

  $effect(() => {
    const sig = entitySignature(draftEntities);
    const text = draftText;
    if (!editorEl) return;
    if (text !== lastRenderedText || sig !== lastRenderedEntitySig) {
      const wasFocused = document.activeElement === editorEl;
      const desiredCaret = wasFocused ? Math.min(text.length, Math.max(savedCaretOffset, text.length)) : undefined;
      renderDraftIntoEditor(desiredCaret);
    }
  });

  $effect(() => {
    const seq = focusSeq;
    if (seq > 0) {
      void tick().then(() => focusEnd());
    }
  });
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  bind:this={editorEl}
  class="lc-inline-editor"
  class:is-empty={isEmpty}
  contenteditable="true"
  role="textbox"
  aria-multiline="true"
  aria-label="Message au Copilote"
  tabindex="0"
  spellcheck="true"
  data-placeholder={dropActive
    ? 'Dépose cet élément directement dans ta phrase…'
    : placeholder}
  oninput={handleInput}
  onclick={handleClick}
  onkeydown={handleKeydown}
  onkeyup={handleKeyup}
  onpaste={handlePaste}
  ondragover={handleDragOver}
  ondrop={handleDrop}
></div>
