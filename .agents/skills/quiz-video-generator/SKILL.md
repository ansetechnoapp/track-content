---
name: quiz-video-generator
description: Create and update quiz scenes in Track Content as editable native timeline clips using TemplateManifest recipes. Use when an agent needs to insert quiz or title templates into an existing composition.
metadata:
  source: track-content-repo
---

# Quiz video generator

Create quiz scenes as ordinary `TextClip`, `ImageClip`, `VideoClip`, and `AudioClip` items grouped by a template instance. The macro data is stored on the composition; the clips remain individually editable.

## Native template workflow

1. Read the current composition and its revision with the available `editing-studio timeline show` command.
2. Discover installed built-in templates with:

   ```powershell
   node native/track-content-desktop/agent-control.mjs template-list
   ```

3. Prepare one JSON request and apply it with:

   ```powershell
   node native/track-content-desktop/agent-control.mjs template-apply C:/absolute/path/template-request.json
   ```

   The request contains `project_id`, `composition_id`, `expected_revision`, `template_id`, `start_us`, and an optional `parameters` object. Use `quiz-scanner-dynamic` for quiz scenes and `title-card-basic` for title scenes. The command validates every parameter and saves the complete operation in one revision-checked transaction.
4. Read the composition again after saving. Use its new revision for the next change. To update the same macro, pass the returned `template_instance.instance_id` as `instance_id` and the latest revision; updates must use the same template manifest version. Omitted parameters keep their current values, so send only the fields that need to change.
5. Review the native clip IDs, roles, track IDs, timing, media references, and parameters returned by the command. Report the instance ID and saved revision.

## Quiz content

- `options` accepts two to four strings. `correctIndex` is zero-based and must refer to an existing option.
- Keep the question, answer, and explanation consistent. Do not invent factual claims to fill a template; ask for or research missing facts when they matter.
- `clueImage` is optional and must refer to an image asset already imported into the composition.
- `durationSeconds` is bounded by the selected manifest. The manifest also declares the supported aspect ratios.
- Other subjects are supported through parameters such as `subject`; the quiz recipe is not limited to country flags.

## Rendering boundary

Template application creates editable timeline layers; it does not render an MP4 or bake a group into a transparent video. `template-list` reports the available manifest recipes. Do not claim that a template was rendered in place or that the native preview was visually verified unless the corresponding current Desktop render and capture were actually observed. For a requested final render, follow the project's HyperFrames or PixiJS Studio workflow and its resource scheduler; the current HyperFrames composition runner produces a full-composition H.264 MP4, so it is not an alpha-preserving in-place bake path.

## Manifest contract

Built-in recipes and their parameter types are defined in `native/track-content-desktop/resources/editing-studio/template-manifests/`; the shared v1 JSON Schema is `native/track-content-desktop/resources/editing-studio/template-manifest.v1.schema.json`. Add new subjects or title formats through a manifest recipe and its parameter definitions rather than branching on subject names in the generator.
