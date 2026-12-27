import assert from 'node:assert/strict';
import test from 'node:test';
import vm from 'node:vm';
import { FLOW_HOSTS, classifyFlowPage, flowContextExpression } from '../agent-control/flow-page.mjs';

function page(overrides = {}) {
  return {
    schema_version: 1,
    host: 'flow.google.com',
    url: 'https://flow.google.com/project/project-1',
    title: 'Google Flow',
    ready_state: 'complete',
    headings: [],
    alerts: [],
    dialogs: [],
    buttons: [],
    editors: [],
    cards: [],
    settings: { panel_visible: false, trigger_visible: false, controls: [] },
    login_form_visible: false,
    challenge_gate: false,
    loading: false,
    ...overrides,
  };
}

test('Flow host catalog is frozen and includes the product and Labs origins', () => {
  assert.deepEqual(FLOW_HOSTS, ['flow.google.com', 'labs.google']);
  assert.equal(Object.isFrozen(FLOW_HOSTS), true);
});

test('login and human verification require a real page gate, not an account control', () => {
  const login = classifyFlowPage(page({ host: 'accounts.google.com', url: 'https://accounts.google.com/v3/signin' }));
  assert.equal(login.status, 'login_required');
  assert.equal(login.human_action.kind, 'login');
  assert.equal(login.ok, false);

  const challenge = classifyFlowPage(page({ alerts: ['Verify that you are human before continuing.'] }));
  assert.equal(challenge.status, 'human_verification_required');
  assert.equal(challenge.human_action.kind, 'human_verification');

  const accountAlert = classifyFlowPage(page({
    title: 'Google Flow',
    alerts: ['Account kevin@example.com is connected.'],
    buttons: [{ label: 'kevin@example.com', account_control: true }],
  }));
  assert.equal(accountAlert.status, 'project');
  assert.equal(accountAlert.ok, false);
  assert.doesNotMatch(JSON.stringify(accountAlert), /kevin@example\.com|account kevin/iu);
});

test('quota and payment gates are explicit and quota wins over a buy-credits prompt', () => {
  const quota = classifyFlowPage(page({ alerts: ["You've reached your daily generation limit. Buy credits to continue."] }));
  assert.equal(quota.status, 'quota_exhausted');
  assert.equal(quota.ok, false);

  const payment = classifyFlowPage(page({ dialogs: [{ text: 'Payment required to continue with a paid plan.' }] }));
  assert.equal(payment.status, 'payment_required');
  assert.equal(payment.ok, false);
});

test('home, project, loading, and unsupported pages remain distinct', () => {
  assert.equal(classifyFlowPage(page({ url: 'https://flow.google.com/' })).status, 'home');
  assert.equal(classifyFlowPage(page({ url: 'https://flow.google.com/project/abc' })).status, 'project');
  assert.equal(classifyFlowPage(page({ ready_state: 'loading', loading: true })).status, 'loading');
  assert.equal(classifyFlowPage(page({ host: 'example.com', url: 'https://example.com/error', title: 'This site can’t be reached' })).status, 'unsupported_page');
  assert.equal(classifyFlowPage(page({ url: 'https://flow.google.com/unknown/route' })).status, 'unsupported_page');
  const legacyProject = classifyFlowPage(page({
    host: 'labs.google',
    url: 'https://labs.google/fx/tools/flow/project/abc',
  }));
  assert.equal(legacyProject.status, 'project');
  assert.equal(legacyProject.ready_for_image_generation, false);

  const legacyHome = classifyFlowPage(page({
    host: 'labs.google',
    url: 'https://labs.google/fx/tools/flow',
    buttons: [{ label: 'Images' }, { label: 'Personnages' }, { label: 'Scènes' }],
  }));
  assert.equal(legacyHome.status, 'home');

  const simpleLegacyLanding = classifyFlowPage(page({
    host: 'labs.google',
    url: 'https://labs.google/fx/tools/flow',
    title: 'Google Flow',
    buttons: [{ label: 'Get started' }],
  }));
  assert.equal(simpleLegacyLanding.status, 'unsupported_page');
  assert.ok(simpleLegacyLanding.reasons.includes('legacy_landing_without_flow_ui'));

  const flowError = classifyFlowPage(page({ title: 'This site can’t be reached', url: 'https://flow.google.com/project/abc' }));
  assert.equal(flowError.status, 'unsupported_page');
  assert.ok(flowError.reasons.includes('browser_or_flow_error'));
  assert.equal(classifyFlowPage(page({ url: 'https://flow.google.com/project/kevin@example.com?token=private#secret' })).url,
    'https://flow.google.com/project/[email masqué]');
});

test('image readiness requires both a visible enabled editor and explicit selected image mode', () => {
  const editor = { label: 'Que voulez-vous créer ?', visible: true, disabled: false };
  const imageMode = { kind: 'generation_mode', label: 'Image', selected: true, disabled: false };
  const qualified = classifyFlowPage(page({ editors: [editor], settings: { controls: [imageMode] } }));
  assert.equal(qualified.status, 'project');
  assert.equal(qualified.readiness, 'qualified');
  assert.equal(qualified.ready_for_image_generation, true);
  assert.equal(qualified.ok, true);

  for (const settings of [
    { controls: [] },
    { controls: [{ label: 'Images', selected: true }] },
    { controls: [{ kind: 'generation_mode', label: 'Video', selected: true }] },
    { controls: [imageMode, { kind: 'generation_mode', label: 'Video', selected: true }] },
  ]) {
    const result = classifyFlowPage(page({ editors: [editor], settings }));
    assert.equal(result.readiness, 'unqualified');
    assert.equal(result.ready_for_image_generation, false);
    assert.equal(result.ok, false);
    assert.ok(result.reasons.includes('image_mode_not_verified'));
  }

  const noEditor = classifyFlowPage(page({ settings: { controls: [imageMode] } }));
  assert.equal(noEditor.readiness, 'unqualified');
  assert.equal(noEditor.ready_for_image_generation, false);
  assert.ok(noEditor.reasons.includes('editor_not_visible'));

  for (const label of ['Rechercher', 'Search projects', 'Titre', 'Texte modifiable']) {
    const nonPrompt = classifyFlowPage(page({
      editor_visible: true,
      editors: [{ label, visible: true, disabled: false }],
      settings: { controls: [imageMode] },
    }));
    assert.equal(nonPrompt.editor_visible, false, `${label} is not the prompt editor`);
    assert.equal(nonPrompt.ready_for_image_generation, false);
    assert.ok(nonPrompt.reasons.includes('editor_not_visible'));
  }

  const agentPanel = classifyFlowPage(page({ editors: [editor], settings: { controls: [] } }));
  assert.match(agentPanel.message, /mode image n’est pas vérifié/u);
});

function element({ tag = 'DIV', text = '', attrs = {}, children = {}, type = '', scope = null } = {}) {
  return {
    tagName: tag,
    innerText: text,
    textContent: text,
    className: '',
    type,
    disabled: false,
    checked: false,
    selected: false,
    hidden: false,
    getAttribute(name) { return attrs[name] || null; },
    getClientRects() { return [{}]; },
    scope,
    closest() { return this.scope; },
    contains() { return false; },
    querySelectorAll(selector) { return children[selector] || []; },
  };
}

test('CDP context expression reads only bounded visible UI metadata and redacts account details', () => {
  const account = element({ tag: 'BUTTON', text: 'kevin@example.com', attrs: { 'aria-label': 'kevin@example.com', role: 'button' } });
  const settings = element({ tag: 'BUTTON', text: 'settings_2', attrs: { 'aria-label': 'settings_2' } });
  const editor = element({ tag: 'INPUT', attrs: { placeholder: 'Que voulez-vous créer ?', role: 'textbox' }, type: 'text' });
  Object.defineProperty(editor, 'value', { get() { throw new Error('The editor value must never be read.'); } });
  const search = element({ tag: 'INPUT', attrs: { placeholder: 'Rechercher', type: 'text' }, type: 'text' });
  const title = element({ tag: 'INPUT', attrs: { 'aria-label': 'Titre', role: 'textbox', type: 'text' }, type: 'text' });
  const contenteditable = element({ tag: 'DIV', text: 'Private editable prompt must not be exported.', attrs: { contenteditable: 'true' } });
  const alert = element({ tag: 'DIV', text: 'Account kevin@example.com is connected.', attrs: { role: 'alert' } });
  const card = element({ tag: 'ARTICLE', text: 'Private user prompt must not be exported.', children: { img: [{}] } });
  const map = new Map([
    ['h1,h2,[role="heading"]', []],
    ['[role="alert"],[role="status"],[aria-live="polite"],[aria-live="assertive"]', [alert]],
    ['[role="dialog"],dialog[open]', []],
    ['button,[role="button"],[role="tab"],[role="radio"],[role="option"],[role="combobox"],select,input[type="radio"]', [account, settings]],
    ['textarea,input:not([type]),input[type="text"],input[type="search"],[role="textbox"],[contenteditable="true"]', [search, title, editor, contenteditable]],
    ['article,[role="article"],[role="gridcell"],[role="listitem"],[data-testid*="asset" i],[data-testid*="media" i],[data-testid*="generation" i],[data-testid*="thumbnail" i]', [card]],
  ]);
  const document = {
    title: 'Google Flow',
    readyState: 'complete',
    querySelectorAll(selector) { return map.get(selector) || []; },
  };
  Object.defineProperty(document, 'cookie', { get() { throw new Error('Cookies must never be read.'); } });
  Object.defineProperty(document, 'body', { get() { throw new Error('The full page text must never be read.'); } });
  const env = {
    document,
    location: { protocol: 'https:', origin: 'https://flow.google.com', pathname: '/project/abc' },
    URL,
    getComputedStyle() { return { visibility: 'visible', display: 'block' }; },
  };
  Object.defineProperty(env.location, 'href', { get() { throw new Error('The full URL query must never be read.'); } });
  Object.defineProperty(env, 'localStorage', { get() { throw new Error('Storage must never be read.'); } });
  Object.defineProperty(env, 'sessionStorage', { get() { throw new Error('Storage must never be read.'); } });

  const context = vm.runInNewContext(flowContextExpression(), env);
  const serialized = JSON.stringify(context);
  assert.equal(context.url, 'https://flow.google.com/project/abc');
  assert.equal(context.editors[0].label, 'Que voulez-vous créer ?');
  assert.equal(context.editors.length, 1, 'only the labeled prompt editor is exported');
  assert.equal(context.cards[0].images, 1);
  assert.equal(context.settings.trigger_visible, true);
  assert.equal(context.settings.controls.length, 0, 'the settings button alone does not verify image mode');
  assert.doesNotMatch(serialized, /kevin@example\.com|Private user prompt|Private editable prompt|Rechercher|Titre|token=private|fragment|settings_2/iu);
});

test('Google sign-in inspection uses only the hostname and a visible challenge flag', () => {
  const document = {
    querySelectorAll(selector) {
      assert.equal(selector, '#challenge-form,#cf-challenge-running,.cf-browser-verification,[data-sitekey],[class*="captcha" i],[id*="captcha" i]');
      return [];
    },
  };
  Object.defineProperty(document, 'title', { get() { throw new Error('Do not read sign-in page text.'); } });
  Object.defineProperty(document, 'readyState', { get() { throw new Error('Do not inspect sign-in page state.'); } });
  const location = { protocol: 'https:', origin: 'https://accounts.google.com', pathname: '/v3/signin' };
  Object.defineProperty(location, 'href', { get() { throw new Error('Do not read sign-in query parameters.'); } });
  const context = vm.runInNewContext(flowContextExpression(), { document, location, URL });
  assert.equal(context.title, '');
  assert.equal(context.login_form_visible, false);
  assert.equal(classifyFlowPage(context).status, 'login_required');
});

test('context expression verifies image mode only inside an explicit generation-mode control group', () => {
  const modeGroup = element({ attrs: { 'aria-label': 'Generation mode', role: 'tablist' } });
  const imageMode = element({ tag: 'BUTTON', text: 'Image', attrs: { role: 'tab', 'aria-pressed': 'true' }, scope: modeGroup });
  const editor = element({ tag: 'TEXTAREA', attrs: { placeholder: 'Describe an image' } });
  const map = new Map([
    ['h1,h2,[role="heading"]', []],
    ['[role="alert"],[role="status"],[aria-live="polite"],[aria-live="assertive"]', []],
    ['[role="dialog"],dialog[open]', []],
    ['button,[role="button"],[role="tab"],[role="radio"],[role="option"],[role="combobox"],select,input[type="radio"]', [imageMode]],
    ['textarea,input:not([type]),input[type="text"],input[type="search"],[role="textbox"],[contenteditable="true"]', [editor]],
    ['article,[role="article"],[role="gridcell"],[role="listitem"],[data-testid*="asset" i],[data-testid*="media" i],[data-testid*="generation" i],[data-testid*="thumbnail" i]', []],
  ]);
  const env = {
    document: { title: 'Google Flow', readyState: 'complete', querySelectorAll(selector) { return map.get(selector) || []; } },
    location: { protocol: 'https:', origin: 'https://flow.google.com', pathname: '/project/abc' },
    URL,
    getComputedStyle() { return { visibility: 'visible', display: 'block' }; },
  };
  const context = vm.runInNewContext(flowContextExpression(), env);
  const result = classifyFlowPage(context);
  assert.equal(context.settings.panel_visible, true);
  assert.deepEqual(JSON.parse(JSON.stringify(context.settings.controls)), [{ label: 'Image', selected: true, disabled: false, kind: 'generation_mode' }]);
  assert.equal(result.status, 'project');
  assert.equal(result.ready_for_image_generation, true);
});

test('unlabeled Image/Vidéo radio pair verifies mode and exposes bounded generation settings', () => {
  const imageMode = element({ tag: 'BUTTON', text: 'image\nImage', attrs: { role: 'radio', 'aria-checked': 'true' } });
  const videoMode = element({ tag: 'BUTTON', text: 'videocam\nVidéo', attrs: { role: 'radio', 'aria-checked': 'false' } });
  const modeGroup = element({ tag: 'DIV', attrs: { role: 'radiogroup', class: 'MAT-BUTTON-TOGGLE-GROUP' }, children: { '[role="radio"],button,[role="button"]': [imageMode, videoMode] } });
  imageMode.scope = modeGroup;
  videoMode.scope = modeGroup;

  const ratio16 = element({ tag: 'BUTTON', text: 'crop_16_9 16:9', attrs: { role: 'radio', 'aria-checked': 'true' } });
  const ratio916 = element({ tag: 'BUTTON', text: 'crop_9_16 9:16', attrs: { role: 'radio', 'aria-checked': 'false' } });
  const ratio11 = element({ tag: 'BUTTON', text: 'crop_square 1:1', attrs: { role: 'radio', 'aria-checked': 'false' } });
  const ratioGroup = element({ tag: 'DIV', attrs: { role: 'radiogroup' }, children: { '[role="radio"],button,[role="button"]': [ratio16, ratio916, ratio11] } });
  for (const radio of [ratio16, ratio916, ratio11]) radio.scope = ratioGroup;

  const outputRadios = ['x1', 'x2', 'x3', 'x4'].map((label, index) => element({
    tag: 'BUTTON', text: label, attrs: { role: 'radio', 'aria-checked': String(index === 1) },
  }));
  const outputGroup = element({ tag: 'DIV', attrs: { role: 'radiogroup' }, children: { '[role="radio"],button,[role="button"]': outputRadios } });
  for (const radio of outputRadios) radio.scope = outputGroup;

  const model = element({ tag: 'BUTTON', text: '🍌 Nano Banana 2.1 arrow_drop_down', attrs: { 'aria-label': 'Sélectionner une famille de modèles' } });
  const prompt = element({ tag: 'TEXTAREA', attrs: { 'aria-label': 'Que voulez-vous créer ?' } });
  const cost = element({ tag: 'DIV', text: 'La génération utilisera 0 crédits' });
  const outsideCost = element({ tag: 'DIV' });
  let outsideCostRead = false;
  Object.defineProperty(outsideCost, 'innerText', { get() { outsideCostRead = true; return 'La génération utilisera 9 crédits'; } });
  const settingsRoot = element({ tag: 'DIV', children: { 'div,span,p': [cost] } });
  modeGroup.parentElement = settingsRoot;
  ratioGroup.parentElement = settingsRoot;
  outputGroup.parentElement = settingsRoot;
  for (const control of [imageMode, videoMode, ratio16, ratio916, ratio11, ...outputRadios, model]) {
    control.parentElement = control.scope || settingsRoot;
  }
  for (const group of [modeGroup, ratioGroup, outputGroup]) group.parentElement = settingsRoot;
  const allControls = [imageMode, videoMode, ratio16, ratio916, ratio11, ...outputRadios, model];
  const map = new Map([
    ['h1,h2,[role="heading"]', []],
    ['[role="alert"],[role="status"],[aria-live="polite"],[aria-live="assertive"]', []],
    ['[role="dialog"],dialog[open]', []],
    ['button,[role="button"],[role="tab"],[role="radio"],[role="option"],[role="combobox"],select,input[type="radio"]', allControls],
    ['textarea,input:not([type]),input[type="text"],input[type="search"],[role="textbox"],[contenteditable="true"]', [prompt]],
    ['article,[role="article"],[role="gridcell"],[role="listitem"],[data-testid*="asset" i],[data-testid*="media" i],[data-testid*="generation" i],[data-testid*="thumbnail" i]', []],
    ['p,[role="status"],[role="alert"],[aria-live="polite"],[data-testid*="credit" i],[data-testid*="cost" i],[aria-label*="credit" i],[aria-label*="cost" i],[aria-label*="crédit" i]', [outsideCost]],
  ]);
  const env = {
    document: { title: 'Google Flow', readyState: 'complete', querySelectorAll(selector) { return map.get(selector) || []; } },
    location: { protocol: 'https:', origin: 'https://labs.google', pathname: '/fx/tools/flow/project/abc' },
    URL,
    getComputedStyle() { return { visibility: 'visible', display: 'block' }; },
  };
  const context = vm.runInNewContext(flowContextExpression(), env);
  const result = classifyFlowPage(context);
  const controls = JSON.parse(JSON.stringify(context.settings.controls));
  assert.equal(controls.find(control => control.kind === 'generation_mode' && control.label.includes('Image')).selected, true);
  assert.equal(controls.find(control => control.kind === 'generation_mode' && control.label.includes('Vidéo')).selected, false);
  assert.deepEqual(controls.filter(control => control.kind === 'ratio').map(control => control.value), ['16:9', '9:16', '1:1']);
  assert.equal(controls.filter(control => control.kind === 'output_count').length, 4);
  const modelSignal = controls.find(control => control.kind === 'model');
  assert.equal(modelSignal.label, 'Sélectionner une famille de modèles');
  assert.equal(modelSignal.model_name, 'Nano Banana 2.1');
  assert.equal(modelSignal.selection_state_exposed, false);
  assert.equal(Object.hasOwn(modelSignal, 'selected'), false);
  const modelButton = context.buttons.find(control => control.label === 'Sélectionner une famille de modèles');
  assert.equal(Object.hasOwn(modelButton, 'selected'), false, 'do not infer button selection without an exposed state');
  assert.equal(controls.find(control => control.kind === 'cost').label, 'La génération utilisera 0 crédits');
  assert.equal(controls.filter(control => control.kind === 'cost').length, 1);
  assert.equal(outsideCostRead, false, 'cost text outside the settings popup is never read');
  assert.equal(result.status, 'project');
  assert.equal(result.image_mode_verified, true);
  assert.equal(result.ready_for_image_generation, true);
});

test('a single gallery Image tab does not prove generation mode', () => {
  const imageTab = element({ tag: 'BUTTON', text: 'Images', attrs: { role: 'tab', 'aria-selected': 'true' } });
  const tabList = element({ tag: 'DIV', attrs: { role: 'tablist' }, children: { '[role="radio"],button,[role="button"]': [imageTab] } });
  imageTab.scope = tabList;
  const prompt = element({ tag: 'TEXTAREA', attrs: { 'aria-label': 'Que voulez-vous créer ?' } });
  const map = new Map([
    ['h1,h2,[role="heading"]', []],
    ['[role="alert"],[role="status"],[aria-live="polite"],[aria-live="assertive"]', []],
    ['[role="dialog"],dialog[open]', []],
    ['button,[role="button"],[role="tab"],[role="radio"],[role="option"],[role="combobox"],select,input[type="radio"]', [imageTab]],
    ['textarea,input:not([type]),input[type="text"],input[type="search"],[role="textbox"],[contenteditable="true"]', [prompt]],
    ['article,[role="article"],[role="gridcell"],[role="listitem"],[data-testid*="asset" i],[data-testid*="media" i],[data-testid*="generation" i],[data-testid*="thumbnail" i]', []],
  ]);
  const env = {
    document: { title: 'Google Flow', readyState: 'complete', querySelectorAll(selector) { return map.get(selector) || []; } },
    location: { protocol: 'https:', origin: 'https://flow.google.com', pathname: '/project/abc' },
    URL,
    getComputedStyle() { return { visibility: 'visible', display: 'block' }; },
  };
  const context = vm.runInNewContext(flowContextExpression(), env);
  assert.equal(context.settings.controls.some(control => control.kind === 'generation_mode'), false);
  assert.equal(classifyFlowPage(context).image_mode_verified, false);
});

test('context expression bounds lists and text sizes', () => {
  const many = Array.from({ length: 45 }, (_, index) => element({ tag: 'BUTTON', text: `Control ${index}` }));
  const headings = Array.from({ length: 20 }, (_, index) => element({ tag: 'H1', text: `Heading ${index}` }));
  const cards = Array.from({ length: 25 }, () => element({ tag: 'ARTICLE' }));
  const map = new Map([
    ['h1,h2,[role="heading"]', headings],
    ['[role="alert"],[role="status"],[aria-live="polite"],[aria-live="assertive"]', many],
    ['[role="dialog"],dialog[open]', []],
    ['button,[role="button"],[role="tab"],[role="radio"],[role="option"],[role="combobox"],select,input[type="radio"]', many],
    ['textarea,input:not([type]),input[type="text"],input[type="search"],[role="textbox"],[contenteditable="true"]', []],
    ['article,[role="article"],[role="gridcell"],[role="listitem"],[data-testid*="asset" i],[data-testid*="media" i],[data-testid*="generation" i],[data-testid*="thumbnail" i]', cards],
  ]);
  const env = {
    document: { title: 'Flow', readyState: 'complete', querySelectorAll(selector) { return map.get(selector) || []; } },
    location: { protocol: 'https:', origin: 'https://flow.google.com', pathname: '/' },
    URL,
    getComputedStyle() { return { visibility: 'visible', display: 'block' }; },
  };
  const context = vm.runInNewContext(flowContextExpression(), env);
  assert.ok(context.headings.length <= 6);
  assert.ok(context.alerts.length <= 6);
  assert.ok(context.buttons.length <= 48);
  assert.ok(context.cards.length <= 32);
  assert.ok(context.headings.every(value => value.length <= 180));
  assert.ok(context.alerts.every(value => value.length <= 220));
});

test('24 Flow image tiles are countable without exporting image URLs or prompts', () => {
  const image=Object.assign(element({tag:'IMG'}),{naturalWidth:1376,naturalHeight:768});
  Object.defineProperty(image,'src',{get(){throw new Error('Image source URLs must not be exported');}});
  const tiles=Array.from({length:24},()=>element({tag:'FLOW-IMAGE-TILE',text:'private prompt',children:{img:[image]}}));
  const editor=element({attrs:{role:'textbox','aria-label':'Que voulez-vous modifier ?'}});
  const map=new Map([['flow-image-tile,flow-video-tile',tiles],['img',[image]],['textarea,input:not([type]),input[type="text"],input[type="search"],[role="textbox"],[contenteditable="true"]',[editor]]]);
  const context=vm.runInNewContext(flowContextExpression(),{document:{title:'Flow',readyState:'complete',querySelectorAll:s=>map.get(s)||[]},location:{protocol:'https:',origin:'https://flow.google.com',pathname:'/project/test'},URL,getComputedStyle:()=>({visibility:'visible',display:'block'})});
  assert.equal(context.card_count_visible,24);assert.equal(context.cards.length,24);assert.equal(context.media_previews[0].width,1376);
  assert.equal(context.editors[0].kind,'prompt');assert.doesNotMatch(JSON.stringify(context),/private prompt/);
});
