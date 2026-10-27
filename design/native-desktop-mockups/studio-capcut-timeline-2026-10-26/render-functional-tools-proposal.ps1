$ErrorActionPreference='Stop'
$root=(Get-Location).Path
$folder=Join-Path $root 'design/native-desktop-mockups/studio-capcut-timeline-2026-10-26'
$source=Join-Path $folder 'baseline/native-live-current-988b2fd8.png'
$output=Join-Path $folder 'proposal-functional-tools-2026-10-26.png'
$graphPath=Join-Path $folder 'functional-tools-proposal.filter'
$graph=@"
[0:v]drawtext=fontfile='C\:/Windows/Fonts/segoeui.ttf':text='Studio de montage - toolbar tools':x=24:y=14:fontsize=19:fontcolor=white[base];
[1:v]crop=575:48:45:568,scale=1150:96:flags=neighbor,split=4[bar][mic0][mag0][link0];
[mic0]crop=44:48:650:0,lutrgb=r='if(gt(val,55),190,val)':g='if(gt(val,55),190,val)':b='if(gt(val,55),190,val)'[mic];
[mag0]crop=44:48:708:0,lutrgb=r='if(gt(val,55),190,val)':g='if(gt(val,55),190,val)':b='if(gt(val,55),190,val)'[magnet];
[link0]crop=44:48:762:0,lutrgb=r='if(gt(val,55),190,val)':g='if(gt(val,55),190,val)':b='if(gt(val,55),190,val)'[link];
[bar][mic]overlay=650:0[t0];[t0][magnet]overlay=708:0[t1];[t1][link]overlay=762:0[tools];
[base][tools]overlay=24:62[placed];
[placed]drawtext=fontfile='C\:/Windows/Fonts/segoeui.ttf':text='Proposed enabled state - microphone, snapping, linked clips':x=24:y=178:fontsize=13:fontcolor=0xd8e5e2[out]
"@
Set-Content -LiteralPath $graphPath -Value $graph -Encoding UTF8
& ffmpeg.exe -hide_banner -loglevel error -y -f lavfi -i 'color=c=0x182224:s=1280x224:r=1:d=1' -loop 1 -i $source -filter_complex_script $graphPath -frames:v 1 -map '[out]' $output
Get-Item -LiteralPath $output | Select-Object FullName,Length
