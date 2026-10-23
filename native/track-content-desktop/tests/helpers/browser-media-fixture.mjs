// Synthetic inline playback qualification, served by the smoke's loopback origin.
import { access, readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { runLocalCommand } from '../../../../tools/local-process.mjs';

export async function prepareMedia(output) {
  let ffmpeg = process.env.TRACK_FFMPEG || 'ffmpeg';
  const winget = path.join(process.env.LOCALAPPDATA || '', 'Microsoft/WinGet/Links/ffmpeg.exe');
  if (!process.env.TRACK_FFMPEG) {
    try { await access(winget); ffmpeg = winget; } catch {}
  }
  const encoders = await runLocalCommand(ffmpeg, ['-hide_banner', '-encoders'],
    { resources: { memoryMiB: 256, cpuThreads: 1, locks: [] }, timeoutMs: 15_000 });
  if (encoders.code !== 0) throw new Error(`FFmpeg encoders: ${encoders.stderr}`);
  const h264 = /\blibx264\b/.test(encoders.stdout) ? 'libx264'
    : /\bh264_qsv\b/.test(encoders.stdout) ? 'h264_qsv' : 'libopenh264';
  const h264Profile = h264 === 'libopenh264' ? 'constrained_baseline' : 'high';
  const h264Codec = h264Profile === 'high' ? 'avc1.64001F' : 'avc1.42E01E';
  const samples = [
    { name: 'h264-aac.mp4', mime: 'video/mp4', type: `video/mp4; codecs="${h264Codec}, mp4a.40.2"`,
      encoder: h264, profile: h264Profile, level: h264Profile === 'high' ? 31 : 30, width: h264Profile === 'high' ? 864 : 160, height: h264Profile === 'high' ? 480 : 90,
      input: ['-f', 'lavfi', '-i', `testsrc2=size=${h264Profile === 'high' ? '864x480:rate=30' : '160x90:rate=10'}:duration=2`,
        '-f', 'lavfi', '-i', 'sine=frequency=880:sample_rate=48000:duration=2'],
      args: ['-c:v', h264, '-profile:v', h264Profile, '-level:v', h264Profile === 'high' ? '3.1' : '3.0',
        '-pix_fmt', h264 === 'h264_qsv' ? 'nv12' : 'yuv420p', ...(h264 === 'h264_qsv' ? ['-b:v', '2M'] : []),
        '-c:a', 'aac', '-movflags', '+faststart'] },
    { name: 'vp9-opus.webm', mime: 'video/webm', type: 'video/webm; codecs="vp9, opus"', width: 160, height: 90,
      input: ['-f', 'lavfi', '-i', 'testsrc2=size=160x90:rate=10:duration=2',
        '-f', 'lavfi', '-i', 'sine=frequency=880:sample_rate=48000:duration=2'],
      args: ['-c:v', 'libvpx-vp9', '-deadline', 'realtime', '-cpu-used', '8', '-c:a', 'libopus'] },
  ];
  for (const sample of samples) {
    const result = await runLocalCommand(ffmpeg, ['-nostdin', '-hide_banner', '-loglevel', 'error',
      ...sample.input, ...sample.args, '-threads', '1', '-shortest', '-n', path.join(output, sample.name)],
    { resources: { memoryMiB: 512, cpuThreads: 1, locks: [] }, timeoutMs: 30_000 });
    if (result.code !== 0) throw new Error(`Media fixture ${sample.name}: ${result.stderr}`);
    sample.bytes = await readFile(path.join(output, sample.name));
  }
  await writeFile(path.join(output, 'media-fixtures.json'), JSON.stringify(samples.map(({ bytes, ...sample }) => sample), null, 2));
  return samples;
}

export function serveMedia(samples, pathname, request, response) {
  const sample = samples.find((entry) => pathname === `/media/${entry.name}`);
  if (!sample) return false;
  const range = /^bytes=(\d+)-(\d*)$/.exec(request.headers.range || '');
  const start = range ? Number(range[1]) : 0;
  const end = range?.[2] ? Math.min(Number(range[2]), sample.bytes.length - 1) : sample.bytes.length - 1;
  if (start > end || start >= sample.bytes.length) {
    response.writeHead(416, { 'Content-Range': `bytes */${sample.bytes.length}` }).end(); return true;
  }
  response.writeHead(range ? 206 : 200, {
    'Content-Type': sample.mime, 'Accept-Ranges': 'bytes', 'Cache-Control': 'no-store',
    'Content-Length': end - start + 1,
    ...(range ? { 'Content-Range': `bytes ${start}-${end}/${sample.bytes.length}` } : {}),
  });
  response.end(sample.bytes.subarray(start, end + 1));
  return true;
}

export async function qualifyMedia(samples, evaluate, targetId) {
  const results = [];
  for (const sample of samples) {
    const result = await evaluate(targetId, `(async()=>{
      const video=document.createElement('video'); video.controls=true; video.muted=false;
      video.style.cssText='width:320px;height:180px'; document.querySelector('main').append(video);
      const supported=video.canPlayType(${JSON.stringify(sample.type)});
      const audioContext=new (window.AudioContext||window.webkitAudioContext)();
      const source=audioContext.createMediaElementSource(video);
      const analyser=audioContext.createAnalyser(); analyser.fftSize=2048;
      // Read decoded PCM before a zero-gain output so AAC/Opus are verified silently.
      const silentOutput=audioContext.createGain(); silentOutput.gain.value=0;
      source.connect(analyser); analyser.connect(silentOutput); silentOutput.connect(audioContext.destination);
      video.src=${JSON.stringify(`/media/${sample.name}`)};
      const result=await new Promise(resolve=>{
        let audioRms=0;
        const data=new Uint8Array(analyser.fftSize);
        const readAudio=()=>{
          analyser.getByteTimeDomainData(data);
          let sum=0; for(const value of data){const sample=value-128;sum+=sample*sample}
          audioRms=Math.max(audioRms,Math.sqrt(sum/data.length));
        };
        let sampleTimer;
        const finish=value=>{clearTimeout(timer);clearInterval(sampleTimer);resolve({...value,audioRms})};
        const timer=setTimeout(()=>finish({error:'playback timeout'}),8000);
        sampleTimer=setInterval(()=>{
          readAudio();
          if(video.currentTime>0.5&&audioRms>4)finish({played:true});
        },40);
        video.addEventListener('error',()=>finish({error:video.error?.message,code:video.error?.code}),{once:true});
        video.addEventListener('timeupdate',()=>{readAudio();if(video.currentTime>0.5&&audioRms>4)finish({played:true})});
        audioContext.resume().then(()=>video.play()).catch(error=>finish({error:error.message}));
      });
      const frames=video.getVideoPlaybackQuality().totalVideoFrames;
      const observed={...result,supported,currentTime:video.currentTime,frames,width:video.videoWidth,height:video.videoHeight,audioDecoded:result.audioRms>4};
      video.pause();video.remove();await audioContext.close();return observed;
    })()`, true);
    results.push({ name: sample.name, ...result, passed: result.played === true && result.frames > 0
      && result.width === sample.width && result.height === sample.height && result.audioDecoded === true });
  }
  return { passed: results.every((entry) => entry.passed), results };
}
