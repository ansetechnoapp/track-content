// Résume les échecs d'un journal de tests en une annotation GitHub, lisible sans ouvrir le journal.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { stripVTControlCharacters } from 'node:util';

const MAX_LENGTH = 6000;

export function summarizeFailures(log) {
  const lines = stripVTControlCharacters(log).split(/\r?\n/);
  const found = [];
  lines.forEach((line, index) => {
    if (/^\s*not ok \d+ - /.test(line)) {
      const detail = lines.slice(index + 1, index + 12).findIndex((next) => /^\s*error: /.test(next));
      const at = index + 1 + detail;
      const multiline = detail >= 0 && /error: [|>]-?\s*$/.test(lines[at]);
      const reason = detail < 0 ? '' : (multiline ? lines.slice(at + 1, at + 5).map((next) => next.trim()).join(' ') : lines[at].trim());
      found.push(`${line.trim()}\n    ${reason.slice(0, 400)}`);
    } else if (/ panicked at /.test(line)) {
      found.push(`${line.trim()}\n    ${(lines[index + 1] ?? '').trim().slice(0, 400)}`);
    } else if (/^error(\[|:)/.test(line)) {
      found.push(line.trim());
    }
  });
  return found.join('\n').slice(0, MAX_LENGTH);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const summary = summarizeFailures(readFileSync(process.argv[2], 'utf8')) || 'Aucun test en échec reconnu dans le journal.';
  const escaped = summary.replace(/%/g, '%25').replace(/\r/g, '%0D').replace(/\n/g, '%0A');
  process.stdout.write(`::error title=Tests en échec::${escaped}\n`);
}
