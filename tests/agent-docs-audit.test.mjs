import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { auditAgentDocs } from "../scripts/agent-docs-audit.mjs";
import { pendingSkillPointers } from "../scripts/sync-claude-skills.mjs";

function repository(context, files) {
  const root = mkdtempSync(path.join(os.tmpdir(), "track-content-docs-"));
  context.after(() => rmSync(root, { recursive: true, force: true }));
  for (const [file, content] of Object.entries(files)) {
    mkdirSync(path.join(root, path.dirname(file)), { recursive: true });
    writeFileSync(path.join(root, file), content);
  }
  return root;
}

function audit(context, files) {
  return auditAgentDocs(repository(context, files), Object.keys(files));
}

test("agent docs audit accepts valid links, anchors, paths and warnings about forbidden flags", (context) => {
  const problems = audit(context, {
    "AGENTS.md": [
      "[règle](memory/agents/02-budget.md#élan--100--des-cœurs), [dossier](memory/agents/), [site](https://example.org/x).",
      "[absolu](C:/Users/x/SKILL.md) et [ici](#interdits).",
      "## Interdits",
      "Jamais `--jobs 2`, `npm` ni `npx`. Voir `src/agent_cli/mod.rs`, `memory/YYYY-MM-DD/` et `work/essai/x.md`.",
      "```text",
      "[exemple](dans/un/bloc.md)",
      "```",
    ].join("\r\n"),
    "memory/agents/02-budget.md": "## Élan : 100 % des cœurs\n\n`cargo test --workspace`\n",
    "native/app/src/agent_cli/mod.rs": "",
    "memory/2026-10-01/rapport.md": "[mort](absent.md) et `cargo test --jobs 2`",
  });
  assert.deepEqual(problems, []);
});

test("agent docs audit reports each kind of drift", (context) => {
  const problems = audit(context, {
    "AGENTS.md": "[a](absent.md) [b](memory/agents/01-regle.md#disparue) [c](memory/agents/01-regle.md#L222)\n",
    "memory/agents/01-regle.md": [
      "Voir `src/app/ancien.rs`.",
      "`cargo clippy --bins --jobs 2`",
      "`./packaging/Invoke-MaintenanceGate.ps1 -Jobs 2`",
    ].join("\n"),
    "memory/agents/02-longue.md": "x".repeat(20_481),
    "project/00000001/production/hyperframes/CLAUDE.md": "```bash\nnpm run check\n```\n",
  });
  const expected = [
    /AGENTS\.md : lien mort vers absent\.md/,
    /AGENTS\.md : section introuvable, .*#disparue/,
    /AGENTS\.md : section introuvable, .*#L222/,
    /01-regle\.md : chemin cité absent du dépôt, src\/app\/ancien\.rs/,
    /01-regle\.md : « cargo clippy --bins --jobs 2 » bride Cargo/,
    /01-regle\.md : « .*Invoke-MaintenanceGate\.ps1 -Jobs 2 » bride la porte/,
    /02-longue\.md pèse 20481 octets/,
    /00000001\/production\/hyperframes\/CLAUDE\.md : « npm run check » n'utilise pas pnpm/,
  ];
  assert.equal(problems.length, expected.length, problems.join("\n"));
  for (const pattern of expected) assert.ok(problems.some((problem) => pattern.test(problem)), String(pattern));
});

test("skill pointers follow their source and never touch a hand-written skill", (context) => {
  const skill = (name) => `---\r\nname: ${name}\r\ndescription: Fait ${name}.\r\n---\r\n\r\nRègles.\r\n`;
  const root = repository(context, {
    ".agents/skills/montage/SKILL.md": skill("montage"),
    ".agents/skills/hyperframes/SKILL.md": skill("hyperframes"),
    ".claude/skills/personnel/SKILL.md": skill("personnel"),
  });

  const pending = pendingSkillPointers(root);
  assert.deepEqual(pending.map(({ target }) => target), ["track-content-video", "montage"]);
  assert.match(pending[0].content, /^---\nname: track-content-video\ndescription: Fait hyperframes\.\n---\n/);
  assert.match(pending[0].content, /`\.agents\/skills\/hyperframes\/SKILL\.md`/);

  for (const { target, content } of pending) {
    mkdirSync(path.join(root, ".claude/skills", target), { recursive: true });
    writeFileSync(path.join(root, ".claude/skills", target, "SKILL.md"), content);
  }
  assert.deepEqual(pendingSkillPointers(root), []);

  rmSync(path.join(root, ".agents/skills/montage"), { recursive: true });
  assert.deepEqual(pendingSkillPointers(root), [{ target: "montage", content: null }]);
});
