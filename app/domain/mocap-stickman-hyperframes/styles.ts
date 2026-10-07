export const MOCAP_HYPERFRAMES_CSS = `
@font-face{font-family:Arial;src:local(Arial)}
@font-face{font-family:Helvetica;src:local(Helvetica)}
@font-face{font-family:"Apple Color Emoji";src:local("Apple Color Emoji")}
@font-face{font-family:"Segoe UI Emoji";src:local("Segoe UI Emoji")}
@font-face{font-family:"Segoe UI Symbol";src:local("Segoe UI Symbol")}
@font-face{font-family:"SFMono-Regular";src:local("SFMono-Regular")}
html,body,#root{width:100%;height:100%;margin:0;overflow:hidden;background:#f6f0e6;font-family:Arial,Helvetica,sans-serif}
#root{position:relative}
#mocap-scene{width:100%;height:100%;overflow:hidden}
.mocap-scene-frame{position:relative;width:100%;height:100%;overflow:hidden;color:#111827;font-family:Arial,Helvetica,sans-serif}
.mocap-art{position:absolute;inset:0}
.mocap-art svg{display:block;width:100%;height:100%}
.mocap-header{position:absolute;top:74px;left:66px;right:66px;display:flex;justify-content:space-between;align-items:center}
.mocap-badge{padding:18px 27px;border:5px solid #111827;border-radius:999px;background:rgba(255,255,255,.86);font-size:27px;font-weight:900;letter-spacing:1.7px}
.mocap-meta{font-size:25px;font-weight:800;color:#243249}
.mocap-title{position:absolute;top:180px;left:74px;right:74px;text-align:center}
.mocap-title-main{font-size:62px;font-weight:950;line-height:1.02;letter-spacing:-2.5px}
.mocap-title-subtitle{margin-top:10px;font-size:34px;font-weight:800;color:#243249}
.mocap-caption{position:absolute;left:58px;right:58px;bottom:84px;border:7px solid #111827;border-radius:34px;background:rgba(255,255,255,.94);padding:29px 34px 26px;box-shadow:0 18px 0 rgba(17,24,39,.13)}
.mocap-caption-heading{display:flex;align-items:center;gap:16px;margin-bottom:15px}
.mocap-caption-dot{width:18px;height:18px;flex:0 0 auto;border:4px solid #111827;border-radius:999px}
.mocap-caption-label{font-size:22px;font-weight:950;letter-spacing:2.2px;color:#243249}
.mocap-caption-text{font-size:43px;font-weight:950;line-height:1.12;letter-spacing:-1.4px}
.mocap-progress{display:flex;gap:9px;margin-top:23px}
.mocap-progress span{flex:1;height:9px;box-sizing:content-box;border:2px solid #111827;border-radius:999px}
`;
