import { readFile } from 'node:fs/promises';
import path from 'node:path';

/** Ignore global WinEvents belonging to unrelated applications. */
export async function inspectProbeEvidence(directory, desktopPid, processes) {
  const owned = new Set(processes.map((entry) => entry.pid));
  const raw = await readFile(path.join(directory, 'window-events.ndjson'), 'utf8');
  const events = raw.split(/\r?\n/).filter(Boolean).map((line) => JSON.parse(line));
  const chrome = events.filter((entry) => entry.class_name === 'Chrome_WidgetWin_1'
    && owned.has(entry.pid) && entry.ancestry?.includes(desktopPid));
  const escaped = chrome.filter((entry) => entry.visible
    && (entry.autonomous || entry.taskbar_eligible || !entry.child));
  const errors = (await readFile(path.join(directory, 'callback-errors.ndjson'), 'utf8')).trim();
  return {
    observed_events: events.length,
    owned_chrome_events: chrome.length,
    escaped_events: escaped.length,
    escaped_windows: [...new Set(escaped.map((entry) => `${entry.pid}:${entry.hwnd}`))],
    escaped_examples: escaped.slice(0, 10),
    callback_errors: errors ? errors.split(/\r?\n/) : [],
    scope: 'Only recorded fixture process identities with the Desktop root in their ancestry; global events from other applications are ignored.',
  };
}
