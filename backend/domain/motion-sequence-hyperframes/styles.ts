export const MOTION_SEQUENCE_HYPERFRAMES_CSS = `
@font-face{font-family:"Apple Color Emoji";src:local("Apple Color Emoji")}
@font-face{font-family:"Segoe UI Emoji";src:local("Segoe UI Emoji")}
@font-face{font-family:"Segoe UI Symbol";src:local("Segoe UI Symbol")}
@font-face{font-family:"SFMono-Regular";src:local("SFMono-Regular"),local("Menlo"),local("Consolas")}
html,body,#root{width:100%;height:100%;margin:0;overflow:hidden;background:transparent}
body{font-family:Arial,sans-serif}.motion-sequence-frame{position:relative;width:100%;height:100%;overflow:hidden;background:transparent}
.motion-sequence-video{position:absolute;inset:0;width:100%;height:100%;object-fit:cover;pointer-events:none;z-index:0}
#sequence-canvas{position:absolute;inset:0;display:block;width:100%;height:100%;pointer-events:none;z-index:1}#sequence-audio{position:absolute;width:1px;height:1px;opacity:0;pointer-events:none}
`;
