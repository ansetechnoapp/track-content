<script lang="ts">
  import { onMount, tick } from 'svelte';
  import {
    entityKindShortLabel,
    hasDragEntityPayload,
    readDragEntity,
    type TcDragEntity,
    type TcEntityKind,
  } from '../../lib/dragEntity';
  import { isAltGrModified, isImeComposing } from '../../lib/keyboardTarget';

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
  let pendingFocusRaf: number | null = null;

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
    focusAt(draftText.length);
  }

  export function focusAt(offset: number): void {
    if (!editorEl) return;
    const clamped = Math.max(0, Math.min(offset, draftText.length));
    editorEl.focus();
    placeCaretAtDraftOffset(clamped);
    savedCaretOffset = clamped;
  }

  function cancelPendingFocus(): void {
    if (pendingFocusRaf !== null) {
      cancelAnimationFrame(pendingFocusRaf);
      pendingFocusRaf = null;
    }
  }

  function scheduleFocusEnd(): void {
    cancelPendingFocus();
    void tick().then(() => {
      focusEnd();
      pendingFocusRaf = requestAnimationFrame(() => {
        pendingFocusRaf = null;
        if (editorEl && document.activeElement !== editorEl) {
          focusEnd();
        }
      });
    });
  }

  function normalizePlainText(raw: string): string {
    return raw
      .replace(/\r\n?/g, '\n')
      .replace(/\u00A0/g, ' ')
      .replace(/\u200B/g, '');
  }

  function glyphForKind(kind: TcEntityKind): string {
    switch (kind) {
      case 'clip':
        return '▸';
      case 'time_range':
        return '◷';
      case 'script_passage':
        return '¶';
      case 'review_comment':
        return '✎';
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

  function isBlockWrapper(el: HTMLElement): boolean {
    return el.tagName === 'DIV' || el.tagName === 'P';
  }

  function isEmptyBlockPlaceholder(el: HTMLElement): boolean {
    return (
      isBlockWrapper(el) &&
      el.childNodes.length === 1 &&
      el.firstChild?.nodeType === Node.ELEMENT_NODE &&
      (el.firstChild as HTMLElement).tagName === 'BR'
    );
  }

  function isTrailingSentinelBr(children: ChildNode[], index: number, currentRaw: string): boolean {
    if (index !== children.length - 1) return false;
    const node = children[index];
    if (node.nodeType !== Node.ELEMENT_NODE || (node as HTMLElement).tagName !== 'BR') {
      return false;
    }
    if (children.length === 1) return true;
    if (currentRaw.endsWith('\n')) return true;
    const prev = children[index - 1];
    if (prev && prev.nodeType === Node.ELEMENT_NODE) {
      const prevEl = prev as HTMLElement;
      if (prevEl.tagName === 'BR' || isBlockWrapper(prevEl)) return true;
    }
    return false;
  }

  function serializeNode(node: Node, isFirstTopBlock = false): string {
    if (node.nodeType === Node.TEXT_NODE) {
      return normalizePlainText(node.nodeValue ?? '');
    }
    if (node.nodeType !== Node.ELEMENT_NODE) return '';
    const el = node as HTMLElement;
    if (el.dataset.tcToken) {
      return el.dataset.tcToken;
    }
    if (el.tagName === 'BR') {
      return '\n';
    }
    if (isEmptyBlockPlaceholder(el)) {
      return isFirstTopBlock ? '' : '\n';
    }
    let out = '';
    const kids = Array.from(el.childNodes);
    for (let i = 0; i < kids.length; i += 1) {
      if (isTrailingSentinelBr(kids, i, out)) continue;
      out += serializeNode(kids[i], false);
    }
    if (isBlockWrapper(el)) {
      if (isFirstTopBlock) return out;
      return out.startsWith('\n') ? out : `\n${out}`;
    }
    return out;
  }

  function serializeEditor(): string {
    if (!editorEl) return '';
    let raw = '';
    const children = Array.from(editorEl.childNodes);
    for (let i = 0; i < children.length; i += 1) {
      if (isTrailingSentinelBr(children, i, raw)) continue;
      const node = children[i];
      raw += serializeNode(node, i === 0);
    }
    return normalizePlainText(raw);
  }

  function offsetBeforePoint(targetNode: Node, targetOffset: number): number {
    if (!editorEl) return draftText.length;
    let total = 0;
    let found = false;

    const walkChildren = (parent: Node, isRoot: boolean): void => {
      const kids = Array.from(parent.childNodes);
      if (parent === targetNode) {
        for (let i = 0; i < Math.min(targetOffset, kids.length); i += 1) {
          total += serializeNode(kids[i], isRoot && i === 0).length;
        }
        found = true;
        return;
      }
      for (let i = 0; i < kids.length; i += 1) {
        if (found) return;
        const child = kids[i];
        const isFirstTop = isRoot && i === 0;
        if (child === targetNode) {
          if (child.nodeType === Node.TEXT_NODE) {
            total += normalizePlainText((child.nodeValue ?? '').slice(0, targetOffset)).length;
            found = true;
            return;
          }
          if (child.nodeType === Node.ELEMENT_NODE) {
            const el = child as HTMLElement;
            if (isBlockWrapper(el) && !isFirstTop) {
              total += 1;
            }
            if (el.dataset.tcToken) {
              total += targetOffset > 0 ? el.dataset.tcToken.length : 0;
              found = true;
              return;
            }
            walkChildren(el, false);
            return;
          }
        }
        if (child.nodeType === Node.TEXT_NODE) {
          total += normalizePlainText(child.nodeValue ?? '').length;
          continue;
        }
        if (child.nodeType === Node.ELEMENT_NODE) {
          const el = child as HTMLElement;
          if (el.dataset.tcToken) {
            if (el.contains(targetNode)) {
              total += el.dataset.tcToken.length;
              found = true;
              return;
            }
            total += el.dataset.tcToken.length;
            continue;
          }
          if (el.tagName === 'BR') {
            total += 1;
            continue;
          }
          if (el.contains(targetNode)) {
            if (isBlockWrapper(el) && !isFirstTop) {
              total += 1;
            }
            walkChildren(el, false);
            return;
          }
          total += serializeNode(el, isFirstTop).length;
        }
      }
    };

    walkChildren(editorEl, true);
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

    const walk = (parent: Node, isRoot: boolean): boolean => {
      const children = Array.from(parent.childNodes);
      for (let i = 0; i < children.length; i += 1) {
        const node = children[i];
        if (node.nodeType === Node.TEXT_NODE) {
          const raw = node.nodeValue ?? '';
          const cleanLen = normalizePlainText(raw).length;
          if (remaining <= cleanLen) {
            let domOff = 0;
            let seen = 0;
            while (domOff < raw.length && seen < remaining) {
              if (raw[domOff] !== '\u200B') seen += 1;
              domOff += 1;
            }
            range.setStart(node, Math.min(domOff, raw.length));
            range.collapse(true);
            sel.removeAllRanges();
            sel.addRange(range);
            return true;
          }
          remaining -= cleanLen;
        } else if (node.nodeType === Node.ELEMENT_NODE) {
          const el = node as HTMLElement;
          if (el.dataset.tcToken) {
            const tokenLen = el.dataset.tcToken.length;
            if (remaining <= tokenLen) {
              range.setStart(parent, remaining === 0 ? i : i + 1);
              range.collapse(true);
              sel.removeAllRanges();
              sel.addRange(range);
              return true;
            }
            remaining -= tokenLen;
          } else if (el.tagName === 'BR') {
            if (remaining === 0) {
              range.setStart(parent, i);
              range.collapse(true);
              sel.removeAllRanges();
              sel.addRange(range);
              return true;
            }
            remaining -= 1;
            if (remaining === 0) {
              range.setStart(parent, i + 1);
              range.collapse(true);
              sel.removeAllRanges();
              sel.addRange(range);
              return true;
            }
          } else if (isBlockWrapper(el)) {
            if (!(isRoot && i === 0)) {
              if (remaining === 0) {
                range.setStart(parent, i);
                range.collapse(true);
                sel.removeAllRanges();
                sel.addRange(range);
                return true;
              }
              remaining -= 1;
            }
            if (isEmptyBlockPlaceholder(el)) {
              if (remaining === 0) {
                range.setStart(el, 0);
                range.collapse(true);
                sel.removeAllRanges();
                sel.addRange(range);
                return true;
              }
              continue;
            }
            if (walk(el, false)) return true;
          } else if (walk(el, false)) {
            return true;
          }
        }
      }
      return false;
    };

    if (!walk(editorEl, true)) {
      range.selectNodeContents(editorEl);
      range.collapse(false);
      sel.removeAllRanges();
      sel.addRange(range);
    }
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

    // Sentinelle <br> Chromium pour rendre la ligne vide finale visible et cliquable.
    if (draftText.endsWith('\n')) {
      frag.appendChild(document.createElement('br'));
    }

    editorEl.replaceChildren(frag);
    lastRenderedText = draftText;
    lastRenderedEntitySig = entitySignature(draftEntities);

    if (typeof targetCaretOffset === 'number') {
      const clamped = Math.max(0, Math.min(targetCaretOffset, draftText.length));
      placeCaretAtDraftOffset(clamped);
      savedCaretOffset = clamped;
    }
  }

  function syncFromDom(): void {
    const next = serializeEditor();
    lastRenderedText = next;
    const kept = draftEntities.filter((e) => next.includes(e.token));
    lastRenderedEntitySig = entitySignature(kept);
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
      if (pill && kind && id) {
        const beforeOffset = offsetBeforePoint(pill, 0);
        savedCaretOffset = beforeOffset;
        pill.remove();
        syncFromDom();
        void tick().then(() => {
          editorEl?.focus();
          placeCaretAtDraftOffset(Math.min(beforeOffset, draftText.length));
        });
      }
      return;
    }
    const caret = computeCaretOffsetFromSelection();
    if (caret !== null) savedCaretOffset = caret;
  }

  function findAdjacentPill(range: Range, direction: 'prev' | 'next'): HTMLElement | null {
    if (!editorEl) return null;
    const container = range.startContainer;
    const offset = range.startOffset;

    if (container.nodeType === Node.ELEMENT_NODE) {
      const el = container as HTMLElement;
      const idx = direction === 'prev' ? offset - 1 : offset;
      const sibling = idx >= 0 && idx < el.childNodes.length ? el.childNodes[idx] : null;
      if (sibling instanceof HTMLElement && sibling.dataset.tcToken) return sibling;
      return null;
    }

    if (container.nodeType === Node.TEXT_NODE) {
      const len = container.nodeValue?.length ?? 0;
      if (direction === 'prev' && offset === 0) {
        const prev = container.previousSibling;
        if (prev instanceof HTMLElement && prev.dataset.tcToken) return prev;
      }
      if (direction === 'next' && offset === len) {
        const next = container.nextSibling;
        if (next instanceof HTMLElement && next.dataset.tcToken) return next;
      }
    }
    return null;
  }

  function handleKeydown(event: KeyboardEvent): void {
    if (isImeComposing(event)) return;

    const altGr = isAltGrModified(event);
    const ctrl = (event.ctrlKey || event.metaKey) && !altGr;
    const low = event.key.toLowerCase();

    // Laisser passer les raccourcis globaux intentionnels du Shell (Ctrl+J, Ctrl+Maj+J, Ctrl+K, Échap).
    if (event.key === 'Escape') return;
    if (ctrl && !event.altKey && (low === 'j' || (!event.shiftKey && low === 'k'))) {
      return;
    }

    // Bloquer le formatage riche accidentel (Ctrl+B / Ctrl+I / Ctrl+U).
    if (ctrl && !event.altKey && !event.shiftKey && (low === 'b' || low === 'i' || low === 'u')) {
      event.preventDefault();
      event.stopPropagation();
      return;
    }

    if (event.key === 'Enter' && !event.shiftKey && !ctrl && !event.altKey) {
      event.preventDefault();
      event.stopPropagation();
      onSubmit();
      return;
    }

    if ((event.key === 'Backspace' || event.key === 'Delete') && !ctrl && !event.altKey && editorEl) {
      const sel = window.getSelection();
      if (sel && sel.isCollapsed && sel.rangeCount > 0) {
        const pill = findAdjacentPill(sel.getRangeAt(0), event.key === 'Backspace' ? 'prev' : 'next');
        if (pill) {
          event.preventDefault();
          event.stopPropagation();
          pill.remove();
          syncFromDom();
          return;
        }
      }
    }

    // Seconde ligne de défense : isoler toute frappe ordinaire des raccourcis globaux Studio.
    event.stopPropagation();
  }

  function handleKeyup(): void {
    const caret = computeCaretOffsetFromSelection();
    if (caret !== null) savedCaretOffset = caret;
  }

  function handlePaste(event: ClipboardEvent): void {
    event.preventDefault();
    const raw = event.clipboardData?.getData('text/plain') ?? '';
    const plain = normalizePlainText(raw);
    if (!plain || !editorEl) return;

    let insertedViaExec = false;
    try {
      insertedViaExec = document.execCommand('insertText', false, plain);
    } catch {
      insertedViaExec = false;
    }

    if (!insertedViaExec) {
      const sel = window.getSelection();
      if (!sel || sel.rangeCount === 0) {
        onDraftChange(`${draftText}${plain}`);
        return;
      }
      const range = sel.getRangeAt(0);
      if (!editorEl.contains(range.startContainer)) return;
      range.deleteContents();
      const lines = plain.split('\n');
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
      focusAt(target);
    });
  }

  onMount(() => {
    if (editorEl) {
      try {
        editorEl.contentEditable = 'plaintext-only';
        if (!editorEl.isContentEditable) editorEl.contentEditable = 'true';
      } catch {
        editorEl.contentEditable = 'true';
      }
    }
    renderDraftIntoEditor();
  });

  $effect(() => {
    const sig = entitySignature(draftEntities);
    const text = draftText;
    if (!editorEl) return;
    if (text !== lastRenderedText || sig !== lastRenderedEntitySig) {
      const wasFocused = document.activeElement === editorEl;
      const desiredCaret = wasFocused ? Math.min(savedCaretOffset, text.length) : undefined;
      renderDraftIntoEditor(desiredCaret);
    }
  });

  $effect(() => {
    const seq = focusSeq;
    if (seq > 0) {
      scheduleFocusEnd();
    }
    return () => cancelPendingFocus();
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
  data-placeholder={placeholder}
  data-drop-active={dropActive ? 'true' : 'false'}
  oninput={handleInput}
  onclick={handleClick}
  onkeydown={handleKeydown}
  onkeyup={handleKeyup}
  onpaste={handlePaste}
  ondragover={handleDragOver}
  ondragleave={(e) => {
    if (e.currentTarget === e.target) onDropStateChange?.(false);
  }}
  ondrop={handleDrop}
></div>
