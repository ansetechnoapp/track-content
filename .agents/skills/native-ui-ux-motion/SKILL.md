---
name: native-ui-ux-motion
description: >-
  Redesign, document, or implement UI/UX and interface motion for Track Content's native Rust desktop app.
  Inventory real screens and controls, create faithful page-by-page mockups, and guide implementation,
  code audit, and visual-fidelity review. This is for software interfaces, not video motion graphics.
---

# Native UI/UX and interface motion

Use this skill when designing or improving Track Content Desktop's native interface, preparing mockups from its current behavior, or implementing an approved UI design. The target is a Windows desktop application built in Rust with eframe/egui. Treat the running native app and current Rust source as the evidence for behavior; a polished mockup is a design proposal, not proof that a control works.

## Project references and authority

Before work, follow the repository's root `AGENTS.md`. For native implementation, also follow `memory/agents/07-logiciel-de-bureau.md`, `memory/agents/09-modularite.md`, and `native/track-content-desktop/docs/rust-quality-reform.md`.

Use these existing design references instead of creating a competing UI memory:

- [`interface-ui-ux-reference.md`](../../../native/track-content-desktop/docs/interface-ui-ux-reference.md) is the canonical UI inventory and design reference. It contains dated observations, control inventories, evidence labels, and open validation gaps. Recheck its claims against current code before relying on them.
- [`design/native-desktop-mockups/README.md`](../../../design/native-desktop-mockups/README.md) records mockup status, accepted constraints, and rejected explorations. Read the relevant brief before using an image as input.
- `native/track-content-desktop/src/app/` and its router/state modules own many screen implementations. `src/app.rs` is an application facade; locate each screen's actual owner rather than treating that file as a complete specification.

When sources disagree, use the latest explicit user decision for design intent and the current code for implemented behavior. Mark the mismatch and update the canonical reference; never silently treat an old capture or mockup as current.

## Design knowledge and decision quality

Functional fidelity is necessary but does not establish design quality. Before designing, read [design-reasoning.md](references/design-reasoning.md) for task analysis, composition, visual tokens, desktop interaction and accessibility. When motion or animated components are in scope, also read [interface-motion.md](references/interface-motion.md). For a critique, review or implementation handoff, read [critique-and-evaluation.md](references/critique-and-evaluation.md).

For page layouts, responsive variants, docks, scaling or multiple displays, read [responsive-and-displays.md](references/responsive-and-displays.md). Derive transformations from the local content area and real control requirements; distinguish monitor resolution, physical pixels, logical points, application zoom and embedded web coordinates. Record relevant width/height, DPI, panel and display-transition coverage in the existing page brief. Different monitor sizes alone do not establish responsive correctness.

For mobile-sized content areas, crowded icon rows or long navigation/action menus, also read [compact-navigation-and-actions.md](references/compact-navigation-and-actions.md). Make command priorities and wide-to-compact access explicit; assess discoverability as well as visual density. A narrow desktop layout does not establish mobile-device support or authorize changing the native window minimum.

Apply these references to the actual screen: name the user's task, identify the observed friction, explain the design decision and its tradeoff, and specify how to assess it. Use their external sources for the relevant principle; their example dimensions and timings are proposals, not approved Track Content tokens or measured performance. Inspect the existing theme before choosing values. Keep product facts in the canonical inventory and page-specific decisions in the existing mockup brief; the skill references contain reusable methods only.

Do not equate a dark theme, rounded cards, gradients, or an attractive generated image with professional UI/UX. Judge task clarity, information hierarchy, density, states, keyboard use, window adaptation and restrained motion separately from visual fidelity. Do not claim that adding instructions has proven a better interface: evidence requires a rendered proposal and, for usability claims, an observed task walkthrough.

## Workflow

### 1. Establish the requested scope

Distinguish a single-screen change from a full native redesign. For a full redesign, inventory every native destination and module and prepare at least one mockup for each page; include extra mockups for materially different interaction states. For a focused request, work on the named screen and record any newly discovered inventory gaps without expanding the assignment.

Keep the native Rust surface distinct from the embedded `/tools` WebView. If the request includes both, inventory and design them as separate surfaces with their own implementation owners and behavior. Do not apply eframe assumptions to web UI.

### 2. Verify the actual interface and maintain its memory

Always analyze the existing implementation before proposing a redesign. Read the relevant route, screen, state, model, and action code, then obtain a current visual capture of that same screen and state from the matching build. Do not skip this comparison because an older reference, brief, or screenshot already exists. Code inspection proves declared behavior; a capture proves only the rendered screen and state it shows.

**Required code-to-capture comparison:** compare the existing Rust implementation against the current visual capture before producing the redesign mockup. Check both directions: every visible control, label, value, and status in the capture must map to current code and behavior; every control or state expected from the code for that captured state must either appear or have its hidden, disabled, off-screen, or conditional status explained. Confirm that the capture is from the matching build and state; label synthetic fixtures and stale captures clearly. If code and capture disagree, investigate and capture the correct state/build when possible, document the discrepancy in the canonical reference, and do not treat either source as silently overriding the other. If a current capture cannot be obtained, static inventory may continue, but stop before claiming the UI has been visually verified or producing a fidelity-approved mockup or implementation handoff. Record what was not observed.

Without a current capture, a provisional analysis or layout/interaction specification grounded in available code and dated evidence is allowed. Label it provisional, identify the evidence still needed, and do not call it an approved mockup or implementation-ready handoff. Static API availability establishes only potential feasibility; native composition, focus, hit-testing and timing remain runtime questions.

For every page, keep the canonical reference accurate about:

- Stable page/module name, source file or route, and how the user reaches it.
- Visible labels, controls, defaults, choices, menus, keyboard actions, and enabled/disabled conditions.
- Actions and state changes, including confirmation, loading, empty, success, warning, error, and result states where they exist.
- Project or draft context, data shown, and whether an example is synthetic.
- Evidence and status: verified in current code, seen in a current capture, proposed, or still unverified. Include code locations and capture paths where useful.

Keep facts, design recommendations, and unverified claims visibly separate. Do not claim an exhaustive inventory until the current router/catalog and screen owners have been checked. Update `interface-ui-ux-reference.md` (and its date/status) rather than starting another inventory document. Add a linked companion only if a concrete size or ownership need makes the existing reference unsuitable.

### 3. Design and produce reviewable mockups

Before polishing, describe the primary task, entry point, next action, result and recovery path. Identify what should dominate the screen and what belongs in secondary disclosure without losing access. For a broad or ambiguous redesign, compare materially different compositions with the same real content before selecting one; a narrow fix does not require artificial variants. Reuse the accepted visual system across pages. Include compact/docked layouts and content stress cases relevant to the request, recording logical dimensions and display scaling rather than treating image pixels as egui points.

Improve visual hierarchy, legibility, spacing, alignment, grouping, and consistency while preserving the existing product behavior. Use exact current French labels and controls. Reorganize presentation when useful, but do not invent, remove, or rename actions, settings, pages, data, or states. If an apparent design improvement would require behavior changes, mark it as a separate proposal and do not present it as existing functionality.

**UI v2 migration override (strict 1:1 parity):** When migrating existing `egui` screens to UI v2 (`--ui=v2`, WebView2 + Svelte 5), follow the non-transgressible rule in `memory/agents/07-logiciel-de-bureau.md` (« Migration UI v2 — Règle absolue de parité stricte 1:1 avec `egui` »). Do NOT reorganize layouts, placements, panels, columns, tabs, controls, options, or behaviors, and never rebuild a screen from scratch; restrict visual changes strictly to the three approved `egui` rendering fixes (DirectWrite/ClearType typography, smooth interaction physics/multi-layer shadows, rounded-island spacing without 1 px prototype borders or harsh cyan), and always compare the old `egui` view against the new `--ui=v2` view control-by-control and action-by-action.

For each mockup, identify its page, state, viewport, and source evidence. Preserve the native desktop frame and realistic window constraints. Show the real shell and navigation relevant to that page, including the **symmetric outer shell inset** (`ui_theme::SHELL_OUTER_MARGIN_X` = `12 pt` left/right via `shell_workspace_margin()` / `studio_workspace_margin()`): never design or implement panels, titlebar triggers, or timelines flush at `0–1 pt` against the window edge, and never compensate with asymmetric right/bottom width hacks. Use diagnostic data only when it is labeled synthetic; never fill an empty state with fictional projects, metrics, files, or activity.

**A mockup image is a required gate before UI coding.** For every page in scope, create and save an actual image of the proposed interface before changing Rust UI code or handing implementation work to another agent. For a full redesign, finish the mockup images for all pages in scope before implementation begins. Use Google Flow through Track Content for generated image content when the design calls for it, following the [Google Flow skill](../google-flow-images/SKILL.md) and the project's [media rules](../../../memory/agents/03-video-capcut-medias.md). For exact controls, labels, and layout, render or compose a deterministic mockup image and annotate it; do not use Codex ImageGen or another image provider for project assets unless the user gives a new explicit instruction. If no mockup image can be produced, stop before UI coding and report the blocker.

Generated pixels can corrupt labels, duplicate buttons, or invent details. Keep a precise implementation spec alongside each image: exact text, hierarchy, layout/tokens, control-to-action mapping, important states, and unresolved questions. Correct or annotate visual text errors before handoff. Save work in the existing `design/native-desktop-mockups/` structure, update its README/brief, and preserve earlier or rejected explorations rather than overwriting them.

**Required generated-image review:** after generating each mockup, compare that image directly with both (a) the verified existing code and (b) the matching baseline capture. Check every label, option, control, displayed value, status, and empty/result state for omissions, additions, duplication, or changed meaning. The redesign may intentionally improve style and layout; it must not accidentally change the existing feature set or show unsupported behavior. Correct or regenerate any mismatch and repeat the comparison before handing the image to implementation. Record intentional design changes separately from errors, and do not pass an image with unresolved functional/content mismatches as implementation-ready.

For interface motion, specify the trigger, purpose, affected element, approximate timing/easing, and final state. Keep motion brief and informative (for example, to clarify navigation or a state change), preserve immediate access to status and controls, and confirm that the behavior is feasible in the current egui architecture before promising it. Do not add motion just for decoration or imply a reduced-motion setting exists unless the product implements one.

Use the motion reference to specify interruption, reversal, focus and pointer behavior as well as endpoints. A static mockup cannot validate timing. Before handoff, run the design critique in the evaluation reference and resolve defects in task clarity, readability, access to actions and responsive behavior as well as content mismatches. Any new interaction needed to correct a defect must be identified as a proposed behavior change with its authorization status.

### 4. Hand off and review implementation

When implementation is part of the user's request, follow this order: (1) verify the existing page and behavior in code, (2) compare that code with a current capture of the same build and state, (3) generate and save its mockup image, (4) compare the generated image against both the existing code and baseline capture and resolve all functional/content mismatches, (5) finalize the accompanying spec, and only then (6) give the Rust implementer the mockup, spec, page inventory, source owners, existing behavior to preserve, and acceptance points. Do not begin UI coding while any in-scope page lacks its mockup image, its existing code-to-capture comparison, or its generated-image-to-code-and-capture review. Ask the implementer to keep changes in the owning modules, follow the Rust quality reform plan, and avoid unrelated behavior changes. A mockup-only request ends with the design deliverable; it does not authorize code changes.

Run distinct review passes after implementation. Use separate agents for the implementer, code auditor, and visual reviewer when available and authorized by the active task and repository rules. Otherwise perform the passes sequentially and label them clearly:

1. **Code audit:** inspect the Rust diff for behavior mismatches, regressions, error/state handling, accessibility and maintainability. Follow `09-modularite.md`; do not assume a successful compile proves the interface is correct. Report findings with file/line evidence. Never claim the code is bug-free; state what was and was not checked.
2. **Visual-fidelity review:** inspect a capture of the implemented screen at the mockup's viewport and corresponding state. Compare labels, controls, hierarchy, spacing, outer window-edge margins (symmetric `12 pt` left/right shell gutter without edge-glued widgets or dead right strips), clipping, scrolling, focus/selected states, and specified motion. A source-level or synthetic egui snapshot is not evidence for an unobserved native window or WebView2 behavior. Report each mismatch with a capture and source location when available.

Respect the repository's shared scheduler and worktree restrictions when coordinating work. Do not run or add tests unless the user requested verification or applicable project instructions require it. Report actual validation performed and unresolved visual or runtime gaps.

## Completion criteria

For a design task, deliver the requested page mockups, their implementation notes, and an updated evidence-based canonical inventory. For an implementation task, also deliver the Rust change and both review results. State clearly which pages/states were examined, how the existing code compared with its capture, how each generated image compared with both sources, which evidence was live versus code-only, and what remains unverified.
