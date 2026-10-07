export const STICKMAN_DEMO_HYPERFRAMES_CSS = `
@font-face{font-family:Arial;src:local(Arial)}
@font-face{font-family:"Apple Color Emoji";src:local("Apple Color Emoji")}
@font-face{font-family:"Segoe UI Emoji";src:local("Segoe UI Emoji")}
@font-face{font-family:"Segoe UI Symbol";src:local("Segoe UI Symbol")}
@font-face{font-family:"SFMono-Regular";src:local("SFMono-Regular")}
html,body{margin:0;width:100%;height:100%;overflow:hidden;background:#080914}*{box-sizing:border-box}
.stickman-stage{width:1080px;height:1920px;overflow:hidden;color:#fff;font-family:Arial,sans-serif}
.stickman-scene{position:absolute;inset:0;overflow:hidden;background:#080914}
.stickman-backdrop{position:absolute;inset:0;background:radial-gradient(circle at 35% 22%,var(--scene-bg) 0%,#080914 78%)}
.stickman-grid{position:absolute;inset:-72px 0 0;opacity:.09;background-image:linear-gradient(rgba(255,255,255,.2) 1px,transparent 1px),linear-gradient(90deg,rgba(255,255,255,.2) 1px,transparent 1px);background-size:72px 72px}
.stickman-particle{position:absolute;border-radius:50%;pointer-events:none}
.stickman-header{position:absolute;top:72px;left:62px;right:62px;display:flex;justify-content:space-between;align-items:center;color:rgba(255,255,255,.72);font-size:17px;font-weight:800;letter-spacing:3px}
.stickman-progress{position:absolute;top:114px;left:62px;right:62px;height:5px;border-radius:10px;background:rgba(255,255,255,.14);overflow:hidden}
.stickman-progress-fill{height:100%;width:0;background:var(--accent);box-shadow:0 0 16px var(--accent)}
.stickman-character{position:absolute;width:360px;height:500px;transform:translate(-50%,-50%);transform-origin:50% 50%;filter:drop-shadow(0 18px 18px rgba(0,0,0,.22))}
.stickman-character svg{width:360px;height:500px;overflow:visible}
.stickman-character line{stroke-linecap:round;stroke-linejoin:round}
.stickman-character [data-limb],.stickman-character [data-foot]{fill:none;stroke-linecap:round;stroke-linejoin:round}
.stickman-character [data-joint]{stroke:none}
.stickman-character [data-head]{stroke:#f8fafc;stroke-width:4.2}
.stickman-character [data-eyes-sleep],.stickman-character [data-eyes-open],.stickman-character [data-mouth-shock],.stickman-character [data-mouth-sleep],.stickman-character [data-mouth-smile],.stickman-character [data-mouth-laugh]{display:none}
.stickman-character [data-eyes-sleep],.stickman-character [data-mouth-sleep],.stickman-character [data-mouth-smile]{fill:none;stroke:#25213d;stroke-linecap:round;stroke-width:2}
.stickman-character [data-eyes-open]{fill:#25213d}.stickman-character [data-mouth-shock]{stroke:#25213d;stroke-width:2}
.stickman-character [data-mouth-laugh]{fill:#25213d;stroke:#25213d;stroke-width:1.8}
.stickman-label{position:absolute;z-index:2;top:-42px;left:50%;transform:translateX(-50%);white-space:nowrap;font-size:16px;font-weight:800;letter-spacing:2px;color:var(--accent)}
.hero-title{position:absolute;left:64px;right:64px;top:190px;font-weight:900;font-size:76px;line-height:.96;letter-spacing:-2px}.hero-title span{color:var(--accent)}
.hero-subtitle{position:absolute;left:68px;top:405px;color:rgba(255,255,255,.64);font-size:24px;letter-spacing:1px}
.motivation-track{position:absolute;left:170px;top:620px;width:740px;height:8px;border-radius:10px;background:color-mix(in srgb,var(--accent) 27%,transparent)}.motivation-track>div{height:100%;width:0;border-radius:10px;background:var(--accent)}
.motivation-label{position:absolute;left:200px;top:660px;color:var(--accent);font-size:22px;font-weight:900;letter-spacing:4px}
.desk-svg{position:absolute;left:0;top:880px;width:1080px;height:500px;overflow:visible}
.task-label{position:absolute;left:765px;top:455px;padding:16px 22px;border-radius:16px;background:#fff7d6;color:#342750;font-size:20px;font-weight:900;transform:rotate(6deg)}
.task-card{position:absolute;left:120px;top:550px;width:310px;height:220px;padding:24px;border-radius:24px;background:#e7f0ff;color:#1b2c55;transform:rotate(-5deg);box-shadow:0 18px 34px rgba(0,0,0,.2)}
.task-eyebrow{font-size:17px;font-weight:900;letter-spacing:2px}.task-title{margin-top:22px;font-size:30px;font-weight:900;line-height:1.05}.task-meta{margin-top:18px;color:#4e6797;font-weight:700}
.play-mark{position:absolute;left:625px;top:500px;color:var(--accent);font-size:108px;font-weight:900;transform:rotate(-10deg)}
.couch-svg{position:absolute;left:120px;top:700px;width:820px;height:430px;overflow:visible}
.clock-mode{position:absolute;left:155px;top:530px;color:var(--accent);font-size:24px;font-weight:900;letter-spacing:3px}
.clock-shell{position:absolute;left:780px;top:510px;width:180px;height:240px}.clock{position:absolute;left:0;top:0;width:180px;height:180px;border:8px solid var(--accent);border-radius:50%;background:#fff7d6;box-shadow:0 0 0 14px color-mix(in srgb,var(--accent) 13%,transparent)}
.clock-minute,.clock-second{position:absolute;left:84px;border-radius:5px;background:#372c51}.clock-minute{top:25px;width:6px;height:62px;transform-origin:50% 65px}.clock-second{top:49px;width:6px;height:54px;transform-origin:50% 42px}
.clock-pin{position:absolute;left:75px;top:75px;width:24px;height:24px;border:5px solid #372c51;border-radius:50%;background:var(--accent)}.clock-caption{position:absolute;left:0;right:0;top:208px;bottom:auto;text-align:center;color:#fff;font-weight:900;font-size:26px}
.dream-z{position:absolute;left:110px;top:410px;color:#ffd6f5;opacity:.55;font-size:46px;font-weight:900}.dream-title{position:absolute;left:110px;top:510px;color:var(--accent);font-size:22px;font-weight:900;letter-spacing:3px}
.dream-track{position:absolute;left:140px;top:835px;width:800px;height:18px;border-radius:20px;background:color-mix(in srgb,var(--accent) 33%,transparent);box-shadow:0 0 30px var(--accent)}.dream-jobs{position:absolute;left:175px;top:790px;color:rgba(255,255,255,.7);font-size:18px;font-weight:800;letter-spacing:2px}
.reality-card{position:absolute;left:125px;top:500px;width:830px;height:340px;border:5px solid var(--accent);border-radius:36px;background:#15182b;box-shadow:0 24px 50px rgba(0,0,0,.3)}
.reality-eyebrow{margin-top:48px;color:var(--accent);text-align:center;font-size:24px;font-weight:900;letter-spacing:4px}.reality-time{margin-top:12px;color:#fff;text-align:center;font-size:132px;font-weight:900;letter-spacing:-5px}.reality-detail{color:rgba(255,255,255,.6);text-align:center;font-size:20px;font-weight:800}
.oops{position:absolute;left:450px;top:890px;padding:10px 18px;border:3px solid var(--accent);border-radius:14px;background:#fff7d6;color:#342750;font-size:24px;font-weight:900}
.drawer{position:absolute;left:720px;top:590px;width:230px;height:180px;border:5px solid var(--accent);border-radius:18px;background:#243a4a;box-shadow:0 18px 28px rgba(0,0,0,.28)}.drawer-title{margin:22px;color:var(--accent);font-weight:900;font-size:20px;letter-spacing:2px}.drawer-label{margin:0 22px;color:#fff;font-weight:700;font-size:22px}
.paper-sheet{position:absolute;width:112px;height:78px;border:3px solid var(--accent);border-radius:8px;box-shadow:0 14px 24px rgba(0,0,0,.18);transform:translate(-50%,-50%);transform-origin:50% 50%;overflow:hidden}.paper-line{height:5px;margin:17px 14px 8px;border-radius:4px;background:#4d4265}.paper-line-short{width:62%;margin-top:0;opacity:.55}.paper-line-medium{width:75%;margin-top:0;opacity:.35}
.mission{position:absolute;left:335px;top:920px;color:var(--accent);font-weight:900;font-size:28px;transform:rotate(-8deg)}
.calendar{position:absolute;left:170px;top:510px;width:740px;height:280px;border:7px solid var(--accent);border-radius:26px;background:#fff7d6;color:#342750;transform:rotate(-2deg);box-shadow:0 22px 50px rgba(0,0,0,.25)}
.calendar-head{height:74px;padding:20px 30px;border-radius:17px 17px 0 0;background:var(--accent);font-size:28px;font-weight:900;letter-spacing:3px}.calendar-days{display:grid;grid-template-columns:repeat(7,1fr);gap:13px;padding:24px;font-size:22px;text-align:center}.calendar-day{padding:8px;border-radius:8px;font-weight:700}.calendar-tomorrow{background:#f9a8d4;font-weight:900}
.hero-sofa{position:absolute;left:210px;top:845px;width:660px;height:150px;border:5px solid var(--accent);border-radius:72px;background:#5f4c88;box-shadow:0 24px 50px rgba(0,0,0,.3)}.hero-head{position:absolute;left:470px;top:830px;width:140px;height:140px;border:5px solid #f8fafc;border-radius:50%;background:#f4c7a1}.hero-eye{position:absolute;top:50px;width:13px;height:4px;border-radius:5px;background:#30254c}.hero-eye-left{left:35px}.hero-eye-right{left:90px}.hero-mouth{position:absolute;left:60px;top:82px;width:24px;height:5px;border-radius:5px;background:#30254c}.next-up{position:absolute;left:370px;top:1020px;color:var(--accent);font-size:20px;font-weight:900;letter-spacing:3px}
.fx-streak{position:absolute;left:80px;top:780px;width:130px;height:5px;border-radius:4px;background:var(--accent);opacity:.48}.fx-plus{position:absolute;left:785px;top:390px;color:var(--accent);font-size:58px;font-weight:900}.fx-circle{position:absolute;left:510px;top:425px;width:190px;height:190px;border:6px solid var(--accent);border-radius:50%;opacity:.3}.fx-bar{position:absolute;left:735px;top:720px;width:190px;height:14px;border-radius:8px;background:color-mix(in srgb,var(--accent) 20%,transparent);overflow:hidden}.fx-bar>div{width:0;height:100%;background:var(--accent)}
.sleep-z{position:absolute;left:545px;top:640px;color:var(--accent);font-size:34px;font-weight:900}.breathing{position:absolute;left:390px;top:790px;color:rgba(255,255,255,.52);font-size:17px;font-weight:800;letter-spacing:2px}.dream-streak{left:110px;top:875px;width:105px;height:6px;opacity:.35}.woohoo{position:absolute;left:412px;top:390px;color:var(--accent);font-size:30px;font-weight:900;letter-spacing:4px}.fx-tick{position:absolute;width:42px;height:7px;border-radius:5px;background:var(--accent);opacity:.42}.crack{position:absolute;left:480px;top:690px;color:var(--accent);font-size:34px;font-weight:900}
.stickman-speech{position:absolute;left:62px;right:62px;bottom:112px;padding:20px 26px 22px;border:2px solid color-mix(in srgb,var(--accent) 60%,transparent);border-radius:24px;background:rgba(8,9,20,.76);box-shadow:0 18px 60px rgba(0,0,0,.32),0 0 0 8px color-mix(in srgb,var(--accent) 7%,transparent);font-family:Arial,sans-serif;transform:translateY(34px);opacity:0}
.stickman-speech-label{color:var(--accent);font-size:16px;font-weight:900;letter-spacing:2.2px}.stickman-speech-title{margin-top:8px;color:#fff;font-size:34px;line-height:1.05;font-weight:900}.stickman-speech-detail{margin-top:8px;color:rgba(255,255,255,.72);font-size:20px;line-height:1.2}
.stickman-footer{position:absolute;left:62px;bottom:66px;color:rgba(255,255,255,.78);font-size:15px;font-weight:800;letter-spacing:2px}
`;
