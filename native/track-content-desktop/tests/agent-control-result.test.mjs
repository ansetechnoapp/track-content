import assert from 'node:assert/strict';
import test from 'node:test';
import { unconfirmedSessionEffectError } from '../agent-control/core.mjs';

test('queued receipt from an unconfirmed session requires effect verification and keeps the receipt', () => {
  const receipt = {
    request_id: 'queued-request',
    status: 'queued',
    session_live: false,
    effect_verification_required: true,
  };
  const error = unconfirmedSessionEffectError(receipt);

  assert.ok(error instanceof Error);
  assert.match(error.message, /Session Desktop non confirmée/);
  assert.match(error.message, /effet est indéterminé/);
  assert.strictEqual(error.receipt, receipt);
});

test('running receipt from an unconfirmed session stops polling with an indeterminate effect', () => {
  const receipt = { request_id: 'running-request', status: 'running', session_live: false };
  const error = unconfirmedSessionEffectError(receipt);

  assert.ok(error instanceof Error);
  assert.strictEqual(error.receipt, receipt);
});

test('live pending and terminal receipts do not become uncertain-session errors', () => {
  assert.equal(unconfirmedSessionEffectError({ status: 'queued', session_live: true }), null);
  assert.equal(unconfirmedSessionEffectError({ status: 'running', session_live: true }), null);
  assert.equal(unconfirmedSessionEffectError({ status: 'completed', session_live: false }), null);
  assert.equal(unconfirmedSessionEffectError({ status: 'failed', session_live: false }), null);
  assert.equal(unconfirmedSessionEffectError({ status: 'running' }), null);
});
