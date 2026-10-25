import assert from 'node:assert/strict';
import test from 'node:test';
import { withExpectedProjectContext } from '../agent-control/core.mjs';

test('a new or malformed command cannot bypass an undeclared context policy', () => {
  assert.throws(() => withExpectedProjectContext({ command: { action: 'future_write' } }, { project_id: 'a' }), /politique/);
  assert.throws(() => withExpectedProjectContext({ command: { action: 'input' }, expected_project_id: 42 }, { project_id: 'a' }), /chaîne/);
});

const inputCommand = (overrides = {}) => ({
  command: {
    action: 'input',
    expected_destination: 'editing-studio',
    event: { type: 'click', x: 20, y: 30 },
  },
  ...overrides,
});

test('input prepared on project A carries the guard that rejects a later B context', () => {
  const input = inputCommand();
  const request = withExpectedProjectContext(input, { project_id: 'project-a' });

  assert.equal(request.expected_project_id, 'project-a');
  assert.notEqual(request.expected_project_id, 'project-b');
  assert.equal(input.expected_project_id, undefined, 'preparation does not mutate the caller input');
});

test('an explicit expected project is preserved instead of replaced by the session snapshot', () => {
  const request = withExpectedProjectContext(inputCommand({ expected_project_id: 'explicit-project' }), {
    project_id: 'snapshot-project',
  });

  assert.equal(request.expected_project_id, 'explicit-project');
});

test('input with no selected project requires the empty-project context', () => {
  const request = withExpectedProjectContext(inputCommand(), { project_id: null });

  assert.equal(request.expected_project_id, '');
});

test('contextual input fails closed when the session snapshot has no project field', () => {
  assert.throws(() => withExpectedProjectContext(inputCommand(), { destination: 'editing-studio' }), /snapshot de session/);
  assert.throws(() => withExpectedProjectContext(inputCommand(), undefined), /snapshot de session/);
});

test('explicit project commands keep their own targets instead of inheriting the selected project', () => {
  for (const command of [
    { action: 'select_project', project_id: 'project-b' },
    { action: 'studio_reveal', project_id: 'project-b', view: 'design' },
  ]) {
    const input = { command };
    const request = withExpectedProjectContext(input, { project_id: 'project-a' });

    assert.strictEqual(request, input);
    assert.equal(request.command.project_id, 'project-b');
    assert.equal(Object.hasOwn(request, 'expected_project_id'), false);
  }
});

test('global messages and browser commands remain usable without a project snapshot', () => {
  const globalCommands = [
    { action: 'message', text: 'Réponse globale.' },
    { action: 'message', text: 'Réponse liée à A.', project_id: 'project-a', reveal: true },
    { action: 'browser_navigate', url: 'https://example.com' },
    { action: 'browser_navigate_in_session', url: 'https://example.com', browser_session_id: 'work' },
    { action: 'browser_mode', controlled: true },
    { action: 'navigate', destination: 'home' },
    { action: 'snapshot' },
  ];

  for (const command of globalCommands) {
    const input = { command };
    assert.strictEqual(withExpectedProjectContext(input, {}), input, `${command.action} remains global`);
  }
});

test('an explicit expected project remains intact on a global command', () => {
  const input = { command: { action: 'message', text: 'Réponse.' }, expected_project_id: 'project-a' };

  assert.strictEqual(withExpectedProjectContext(input, { project_id: 'project-b' }), input);
  assert.equal(input.expected_project_id, 'project-a');
});

test('a null expected project cannot silently disable the guard on contextual input', () => {
  assert.throws(() => withExpectedProjectContext(inputCommand({ expected_project_id: null }), {
    project_id: 'project-a',
  }), /ne peut pas désactiver expected_project_id/);
});
