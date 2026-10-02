import test from 'node:test';
import assert from 'node:assert/strict';
import { DatabaseSync } from 'node:sqlite';
import { createHash } from 'node:crypto';
import { mkdtempSync, writeFileSync, readFileSync, existsSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';

const binary = process.env.TRACK_DESKTOP_TEST_BINARY || fileURLToPath(new URL('../target/debug/track-content-desktop.exe', import.meta.url));

test('compiled artifact CLI isolates projects, verifies bytes and preserves collisions', () => {
  assert.ok(existsSync(binary), 'Build the native binary before this test');
  const root = mkdtempSync(path.join(tmpdir(), 'track-artifact-cli-'));
  const run = (...args) => spawnSync(binary, args, {
    cwd: root, env: { ...process.env, LOCALAPPDATA: root }, encoding: 'utf8', windowsHide: true, timeout: 15000,
  });
  try {
    const initial = run('artifacts', 'fixture');
    assert.equal(initial.status, 0, initial.stderr);
    const data = path.join(root, 'TrackContent', 'Desktop');
    const source = path.join(data, 'result.txt');
    const content = 'Résultat natif — fixture';
    const hash = createHash('sha256').update(content).digest('hex');
    writeFileSync(source, content);
    const database = new DatabaseSync(path.join(data, 'track-content.db'));
    try {
      database.prepare('INSERT INTO projects(project_id,title,created_at_ms,updated_at_ms) VALUES(?,?,?,?)').run('fixture', 'Fixture', 1, 1);
      database.prepare('INSERT INTO artifacts VALUES(?,?,?,?,?,?,?,?,?,?,?,?)')
        .run('result', 'fixture', 'quiz-video', 'text', 'result.txt', 'text/plain', source, hash, null, '{}', 1, 1);
    } finally { database.close(); }
    const text = run('artifacts', 'text', 'fixture', 'result');
    assert.equal(text.status, 0, text.stderr);
    assert.equal(JSON.parse(text.stdout).content, content);
    assert.equal(JSON.parse(text.stdout).schema_version, 1);
    assert.equal(run('artifacts', 'text', 'wrong-project', 'result').status, 2);
    const destination = path.join(root, 'export.txt');
    assert.equal(run('artifacts', 'export', 'fixture', 'result', destination).status, 0);
    assert.equal(readFileSync(destination, 'utf8'), content);
    assert.equal(run('artifacts', 'export', 'fixture', 'result', destination).status, 2);
    assert.equal(readFileSync(destination, 'utf8'), content);
    assert.equal(run('artifacts', 'export', 'fixture', 'result', source).status, 2);
    assert.equal(readFileSync(source, 'utf8'), content);
    writeFileSync(source, 'modified');
    assert.equal(run('artifacts', 'text', 'fixture', 'result').status, 2);
    const invalidCopy = path.join(root, 'invalid.txt');
    assert.equal(run('artifacts', 'export', 'fixture', 'result', invalidCopy).status, 2);
    assert.equal(existsSync(invalidCopy), false);
    const catalog = run('tools');
    assert.equal(catalog.status, 0, catalog.stderr);
    assert.ok(JSON.parse(catalog.stdout).artifact_commands.includes('artifacts text <project-id> <artifact-id>'));
  } finally {
    const parent = path.resolve(tmpdir());
    assert.equal(path.dirname(path.resolve(root)), parent);
    assert.ok(path.basename(root).startsWith('track-artifact-cli-'));
    rmSync(root, { recursive: true, force: true });
  }
});
