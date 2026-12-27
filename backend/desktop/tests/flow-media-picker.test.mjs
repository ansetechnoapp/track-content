import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
import test from 'node:test';
import vm from 'node:vm';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../src/sites/flow_browser');
const source = await readFile(path.join(root, 'picker.js'), 'utf8');

class Element {
  constructor(tag, { src = '', alt = '', backgroundImage = 'none' } = {}) {
    this.tagName = tag.toLowerCase();
    this.src = src;
    this.currentSrc = src;
    this.alt = alt;
    this.backgroundImage = backgroundImage;
    this.parentElement = null;
    this.style = { outline: '', outlineOffset: '' };
    this.textContent = '';
    this.removed = false;
  }
  matches(selector) {
    return selector.split(',').map((value) => value.trim()).includes(this.tagName);
  }
  getAttribute(name) { return name === 'alt' ? this.alt : null; }
  getBoundingClientRect() { return { width: 320, height: 180 }; }
  appendChild() {}
  remove() { this.removed = true; }
}

class HTMLVideoElement extends Element {
  constructor(options) { super('video', options); }
}

function makePicker({ href = 'https://flow.google.com/project/test', fetchImpl } = {}) {
  const listeners = new Map();
  const location = { href };
  Object.defineProperty(location, 'protocol', { get: () => new URL(location.href).protocol });
  Object.defineProperty(location, 'hostname', { get: () => new URL(location.href).hostname });
  Object.defineProperty(location, 'origin', { get: () => new URL(location.href).origin });
  const document = {
    documentElement: new Element('html'),
    body: new Element('body'),
    createElement: (tag) => new Element(tag),
    addEventListener: (type, listener) => listeners.set(type, listener),
    removeEventListener: (type, listener) => {
      if (listeners.get(type) === listener) listeners.delete(type);
    },
  };
  const context = vm.createContext({
    document,
    location,
    Element,
    HTMLVideoElement,
    URL,
    getComputedStyle: (element) => ({ backgroundImage: element.backgroundImage }),
    fetch: fetchImpl ?? (async () => { throw new Error('unexpected fetch'); }),
    btoa: (value) => Buffer.from(value, 'binary').toString('base64'),
  });
  async function command(name, token = 'project-test', arg) {
    const expression = `${source}(${JSON.stringify(name)},${JSON.stringify(token)},${JSON.stringify(arg)})`;
    return await vm.runInContext(expression, context);
  }
  function click(media) {
    let prevented = false;
    let stopped = false;
    const listener = listeners.get('click');
    assert.ok(listener, 'picker click listener is active');
    listener({
      composedPath: () => [media],
      preventDefault: () => { prevented = true; },
      stopImmediatePropagation: () => { stopped = true; },
    });
    return { prevented, stopped };
  }
  return { command, click, context, listeners, location };
}

function image(src, alt = 'Flow image') { return new Element('img', { src, alt }); }
function bytes(chunks) {
  let index = 0;
  let cancelled = false;
  return {
    cancelled: () => cancelled,
    async cancel() { cancelled = true; },
    getReader() {
      return {
        async read() { return index < chunks.length ? { done: false, value: chunks[index++] } : { done: true }; },
        async cancel() { cancelled = true; },
      };
    },
  };
}

test('selects HTTP, same-origin blob and data sources while hiding temporary URLs from snapshots', async () => {
  const picker = makePicker();
  await picker.command('start');
  const video = new HTMLVideoElement({ src: 'https://cdn.example.test/flow-preview.webm' });
  for (const media of [
    image('https://cdn.example.test/flow.png'),
    image('blob:https://flow.google.com/1234'),
    image('data:image/png;base64,iVBORw0KGgo='),
    video,
  ]) assert.deepEqual(picker.click(media), { prevented: true, stopped: true });

  const status = await picker.command('status');
  assert.equal(status.items.length, 4);
  assert.deepEqual(Array.from(status.items, (item) => item.source_scheme), ['https', 'blob', 'data', 'https']);
  assert.equal(status.items[0].url, 'https://cdn.example.test/flow.png');
  assert.equal(status.items[1].url, '');
  assert.equal(status.items[2].url, '');
  assert.equal(status.items[3].kind, 'video');
  assert.deepEqual(Array.from(status.items, (item) => item.selection_index), [1, 2, 3, 4]);
  assert.ok(status.items.every((item) => typeof item.selection_id === 'string' && item.selection_id.length > 4));
  assert.equal(new Set(Array.from(status.items, (item) => item.selection_id)).size, 4);
});

test('same-page picker restart creates a new selection identity even when the index resets', async () => {
  const picker = makePicker();
  await picker.command('start');
  picker.click(image('https://cdn.example.test/same.png'));
  const first = (await picker.command('status')).items[0];
  await picker.command('stop');
  await picker.command('start');
  picker.click(image('https://cdn.example.test/same.png'));
  const second = (await picker.command('status')).items[0];

  assert.equal(first.selection_index, 1);
  assert.equal(second.selection_index, 1);
  assert.notEqual(first.selection_id, second.selection_id);
});

test('unsupported schemes and cross-origin blob URLs are not intercepted as media', async () => {
  const picker = makePicker();
  await picker.command('start');
  assert.deepEqual(picker.click(image('blob:https://another-origin.example/id')),
    { prevented: false, stopped: false });
  assert.deepEqual(picker.click(image('javascript:alert(1)')),
    { prevented: false, stopped: false });
  assert.equal((await picker.command('status')).items.length, 0);
});

test('clicking an already selected item clears its marker and removes it from the batch', async () => {
  const picker = makePicker();
  await picker.command('start');
  const selected = image('https://cdn.example.test/toggle.png');
  picker.click(selected);
  assert.equal(selected.style.outline, '4px solid #d8f97d');
  assert.deepEqual(picker.click(selected), { prevented: true, stopped: true });
  assert.equal(selected.style.outline, '');
  assert.equal(selected.style.outlineOffset, '');
  assert.equal((await picker.command('status')).items.length, 0);
});

test('retry retention is keyed by stable selection indexes rather than large source URLs', async () => {
  const picker = makePicker();
  await picker.command('start');
  const failed = image('blob:https://flow.google.com/first');
  const successful = image('https://cdn.example.test/second.png');
  picker.click(failed);
  picker.click(successful);
  const retained = await picker.command('keep', 'project-test', [1]);
  assert.equal(retained.active, false);
  assert.equal(retained.items.length, 1);
  assert.equal(retained.items[0].selection_index, 1);
  assert.equal(retained.items[0].source_scheme, 'blob');
  assert.equal(retained.items[0].url, '');
  assert.equal(failed.style.outline, '4px solid #d8f97d');
  assert.equal(successful.style.outline, '');
  assert.equal(successful.style.outlineOffset, '');
});

test('temporary source transfer streams bounded base64 chunks and closes the page reader', async () => {
  const payload = Uint8Array.from([0, 1, 2, 250, 251]);
  const body = bytes([payload.subarray(0, 3), payload.subarray(3)]);
  const picker = makePicker({ fetchImpl: async (url) => ({
    ok: true,
    body,
    headers: { get: (name) => name === 'content-length' ? String(payload.length) : null },
  }) });
  await picker.command('start');
  picker.click(image('blob:https://flow.google.com/temporary'));
  const transfer = await picker.command('open-transfer', 'project-test', 1);
  assert.equal(transfer.contentLength, payload.length);
  const first = await transfer.read(4);
  assert.equal(first.bytes, 4);
  assert.equal(first.eof, false);
  assert.deepEqual(Buffer.from(first.base64, 'base64'), Buffer.from(payload.subarray(0, 4)));
  const last = await transfer.read(4);
  assert.equal(last.bytes, 1);
  assert.equal(last.eof, true);
  assert.deepEqual(Buffer.from(last.base64, 'base64'), Buffer.from(payload.subarray(4)));
  await transfer.close();
  assert.equal(body.cancelled(), true);
});

test('data URL transfer uses the same bounded streaming contract', async () => {
  const body = bytes([Uint8Array.from([9, 8, 7])]);
  const picker = makePicker({ fetchImpl: async (url) => {
    assert.match(url, /^data:image\/png;base64,/);
    return { ok: true, body, headers: { get: () => null } };
  } });
  await picker.command('start');
  picker.click(image('data:image/png;base64,iVBORw0KGgo='));
  const transfer = await picker.command('open-transfer', 'project-test', 1);
  const chunk = await transfer.read(8);
  assert.equal(chunk.eof, true);
  assert.deepEqual(Buffer.from(chunk.base64, 'base64'), Buffer.from([9, 8, 7]));
  await transfer.close();
});

test('expired source and page navigation fail closed without changing project state', async () => {
  const expiredBody = bytes([]);
  const picker = makePicker({ fetchImpl: async () => ({ ok: false, body: expiredBody, headers: { get: () => null } }) });
  await picker.command('start');
  picker.click(image('blob:https://flow.google.com/expired'));
  await assert.rejects(picker.command('open-transfer', 'project-test', 1), /temporaire/i);
  assert.equal(expiredBody.cancelled(), true);

  picker.location.href = 'https://flow.google.com/project/another';
  const status = await picker.command('status');
  assert.deepEqual(Array.from(status.items), []);
  assert.equal(status.active, false);
  assert.equal(picker.listeners.has('click'), false);
});

test('the 100-media batch limit and page target switch prevent selection leakage', async () => {
  const picker = makePicker();
  await picker.command('start', 'project-one');
  for (let index = 0; index < 100; index++) {
    assert.equal(picker.click(image(`https://cdn.example.test/${index}.png`)).prevented, true);
  }
  assert.equal(picker.click(image('https://cdn.example.test/overflow.png')).prevented, true);
  assert.equal((await picker.command('status', 'project-one')).items.length, 100);

  const switched = await picker.command('status', 'project-two');
  assert.equal(switched.items.length, 0);
  assert.equal(switched.active, false);
  assert.equal(picker.listeners.has('click'), false);
});
