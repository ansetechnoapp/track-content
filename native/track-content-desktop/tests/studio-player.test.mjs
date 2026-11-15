import assert from 'node:assert/strict';
import { access, readFile } from 'node:fs/promises';
import test from 'node:test';

test('Studio playback uses the native clock, FFmpeg decoder and egui texture path', async () => {
  const source = (relative) => readFile(new URL(relative, import.meta.url), 'utf8');
  const [player, engine, audio, video] = await Promise.all([
    source('../src/editing_studio/player.rs'),
    source('../src/editing_studio/native_playback/engine.rs'),
    source('../src/editing_studio/native_playback/audio.rs'),
    source('../src/editing_studio/native_playback/video.rs'),
  ]);

  assert.match(player, /NativePlaybackEngine/);
  assert.match(player, /paint_composition/);
  assert.match(player, /paint_review/);
  assert.match(engine, /AudioOutput::new/);
  assert.match(engine, /AsyncClipDecoder::spawn/);
  assert.match(audio, /build_output_stream/);
  assert.match(video, /DEFAULT_RING_FRAMES: usize = 15/);
  assert.match(video, /d3d11va/);

  await Promise.all([
    access(new URL('../src/editing_studio/player.html', import.meta.url))
      .then(() => assert.fail('player.html must be removed'))
      .catch((error) => { if (error.code !== 'ENOENT') throw error; }),
    access(new URL('../src/editing_studio/media_server.rs', import.meta.url))
      .then(() => assert.fail('media_server.rs must be removed'))
      .catch((error) => { if (error.code !== 'ENOENT') throw error; }),
  ]);
});
