// Shared bench: opens Traywise's real built UI in Chromium with stand-in Rust data.
// const { launch, open, shot, STATE, tile } = require('./bench.cjs')
//   const b = await launch();                      // starts its own server on a free port; b.close() stops both
//   const p = await open(b, { look:'glass', dark:true, wall:'bloom', settings:{...}, state:{...}, css:'extra css', dist:'/abs/dist' })
//   await shot(p, '/abs/file.png')                 // 2x screenshot
// p.calls(cmd) -> args sent to Rust; p.fire(event, payload) -> sends a Rust event; p.tab('System'), p.settings('Appearance'), p.edit()
const { chromium } = require('playwright'); const http=require('http'), fs=require('fs'), path=require('path');
const DIST=path.resolve(__dirname,'../../dist'), FONT=fs.readFileSync(__dirname+'/icons.otf').toString('base64');
const ALL=["keep-awake","audio-devices","quick-toggles","clock","focus","volume-mixer","now-playing","wifi","bluetooth","system-monitor","displays","power"];
const tile=(id,w,h,x,y,readings=null)=>({id,w,h,x,y,readings});
const hist=Array.from({length:60},(_,i)=>({cpu:Math.round(18+12*Math.sin(i/5)+8*Math.sin(i/2.3)),gpu:Math.round(12+9*Math.sin(i/7)),memory:58,download:Math.round(4e5+3e5*Math.sin(i/6)),upload:Math.round(8e4+5e4*Math.cos(i/4))}));
const art='data:image/svg+xml;base64,'+Buffer.from('<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200"><defs><linearGradient id="g" x2="1" y2="1"><stop stop-color="#e8743b"/><stop offset="1" stop-color="#5b2a86"/></linearGradient></defs><rect width="200" height="200" fill="url(#g)"/><circle cx="130" cy="80" r="46" fill="#ffd9a0" opacity=".8"/></svg>').toString('base64');
const STATE=()=>({
 mixer_state:{master:{volume:62,muted:false},device:'Headphones (Realtek(R) Audio)',apps:[{pid:7,systemSounds:false,name:'Spotify',icon:null,volume:70,muted:false,output:null},{pid:8,systemSounds:false,name:'Google Chrome',icon:null,volume:45,muted:false,output:'b'},{pid:9,systemSounds:false,name:'Discord',icon:null,volume:100,muted:true,output:null},{pid:0,systemSounds:true,name:'System sounds',icon:null,volume:80,muted:false,output:null}],outputs:[{id:'a',name:'Headphones (Realtek(R) Audio)',isDefault:true},{id:'b',name:'Speakers (Realtek(R) Audio)',isDefault:false}]},
 audio_devices_state:{outputs:[{id:'a',name:'Headphones (Realtek(R) Audio)',isDefault:true},{id:'b',name:'Speakers (Realtek(R) Audio)',isDefault:false}],inputs:[{id:'m',name:'Microphone Array (Intel Smart Sound)',isDefault:true},{id:'n',name:'Headset (WH-1000XM5)',isDefault:false}],micsMuted:false,shortcut:{keys:'Ctrl+Alt+M',error:null}},
 keep_awake_state:{mode:'off',display:false,active:false,batteryLow:false,endsAt:null,screenOffSleeps:true,external:[]},
 focus_state:{on:false,available:true,phase:null,round:null,minutes:null,endsAt:null,leftMs:null},
 system_monitor_state:{cpu:23,cpuMhz:3420,gpu:12,memoryUsed:18900,memoryTotal:32300,download:640000,upload:90000,downloadTotal:42000,uploadTotal:3100,localIp:'192.168.1.24',battery:{percent:76,charging:false,secondsLeft:15000},diskFree:212000,diskTotal:953000,history:hist},
 power_state:{mode:'balanced',battery:{percent:76,charging:false,secondsLeft:15000},energySaver:false,energySaverAt:20},
 displays_state:{displays:[{id:'a',name:'Built-in display',internal:true,brightness:55,refresh:{now:120,rates:[60,120,165]}},{id:'b',name:'DELL U2723QE',internal:false,brightness:80,refresh:{now:60,rates:[30,60]}}],project:'extend'},
 quick_toggles_state:{dark:true,desktopIcons:true,airplane:false,hotspot:false},
 now_playing_state:{sessions:[{key:'Spotify.exe',app:'Spotify',title:'Midnight City',artist:'M83',album:"Hurry Up, We're Dreaming",artwork:art,playing:true,can:{playPause:true,next:true,previous:true,seek:true,shuffle:true,repeat:true},shuffle:false,repeat:'off',positionMs:84000,durationMs:243000,updatedAt:Date.now()}],current:'Spotify.exe'},
 wifi_state:{on:true,namesHidden:false,connected:{ssid:'Home 5G',bars:4,secure:true,saved:true,band:'5 GHz'},networks:[{ssid:'Neighbour',bars:3,secure:true,saved:false,band:'2.4 GHz'},{ssid:'Cafe Guest',bars:2,secure:false,saved:false,band:'2.4 GHz'},{ssid:'Office',bars:1,secure:true,saved:true,band:'5 GHz'}]},
 bluetooth_state:{on:true,devices:[{id:'1',name:'WH-1000XM5',connected:true,audio:true},{id:'2',name:'MX Master 3S',connected:true,audio:false},{id:'3',name:'JBL Flip 6',connected:false,audio:true}]},
 update_available:null, get_autostart:true, panel_shortcut_works:true, update_check:null, wifi_scan:null, hide_panel:true });
const SETTINGS=()=>({enabledModules:ALL,look:'dot',transparent:false,singleHue:true,preset:'ocean',accent:'red',glassAccent:'blue',glassClear:false,glassVivid:false,plainBackground:true,micShortcut:'Ctrl+Alt+M',lowerVolumeOnUnplug:false,keepAwakeLowBattery:false,panelShortcut:'Ctrl+Alt+T',checkUpdates:true,onboarded:true,pages:null,autoArrange:true,monitorReadings:['cpu','memory'],edgeOpen:true,edgeHandle:true,edgeSide:'right',edgeHandleAccent:false,clockZone:null,clockStyle:'digital',focusChime:true,lastSeenVersion:'0.4.1',focusStyle:'arc',focusPresets:[{focus:25,rest:5},{focus:50,rest:10}],focusLongRest:15,focusAutoNext:true,focusDndFocus:true,focusDndRest:false});
const WALL={ // what is behind a see-through panel
 bloom:'radial-gradient(60% 50% at 70% 35%,#7ec8ff 0,#2f7df0 35%,transparent 70%),radial-gradient(50% 45% at 25% 75%,#0c3fb8 0,transparent 70%),linear-gradient(#061a44,#0b2f7a)',
 light:'radial-gradient(40% 30% at 30% 25%,#ffe9c7,transparent 70%),radial-gradient(60% 40% at 75% 70%,#cfe3f7,transparent 70%),linear-gradient(#f6f1ea,#e4e9ef)',
 dark:'radial-gradient(50% 40% at 60% 30%,#2a2a33,transparent 70%),linear-gradient(#101014,#0a0a0c)',
 busy:'repeating-linear-gradient(#fff 0 14px,#3b3b3b 14px 17px,#fff 17px 26px),linear-gradient(#fff,#fff)' };
async function launch(){
 const srv=http.createServer((q,r)=>{const d=q.url.split('/')[1]==='x'?null:null; const u=new URL(q.url,'http://x'); const root=decodeURIComponent(u.searchParams.get('dist')||'')||srv.cur||DIST; if(u.searchParams.get('dist')) srv.cur=root; const f=path.join(root,u.pathname==='/'?'index.html':u.pathname); if(!f.startsWith(root)||!fs.existsSync(f)){r.writeHead(404);return r.end();} r.writeHead(200,{'content-type':{'.html':'text/html','.js':'text/javascript','.css':'text/css','.woff2':'font/woff2'}[path.extname(f)]||'application/octet-stream'}); r.end(fs.readFileSync(f));});
 await new Promise(r=>srv.listen(0,'127.0.0.1',r)); const b=await chromium.launch(); b.port=srv.address().port; const c=b.close.bind(b); b.close=async()=>{await c(); srv.close(); srv.closeAllConnections?.();}; return b; }
async function open(b,{look='dot',dark=true,wall='bloom',settings={},state={},css='',dist=DIST,scale=2,reduced=false,transparentBackdrop}={}){
 const s={...SETTINGS(),look,...settings}, glass=s.look==='glass', see=glass||(s.look==='dot'&&s.transparent);
 const p=await b.newPage({viewport:glass?{width:392,height:680}:{width:360,height:648},deviceScaleFactor:scale,colorScheme:dark?'dark':'light',reducedMotion:reduced?'reduce':'no-preference'}); p.setDefaultTimeout(5000); p.errors=[]; p.on('pageerror',e=>p.errors.push(e.message)); p.on('console',m=>m.type()==='error'&&p.errors.push(m.text()));
 await p.addInitScript(({settings,extra})=>{ let id=1; const cbs={},ls={}; window.__calls=[]; window.__state=extra; window.__TAURI_EVENT_PLUGIN_INTERNALS__={unregisterListener(){}};
  window.__fire=(ev,payload)=>{for(const [e,h] of Object.values(ls)) if(e===ev) cbs[h]({event:ev,id:0,payload});};
  window.__TAURI_INTERNALS__={metadata:{currentWindow:{label:'panel'},currentWebview:{label:'panel',windowLabel:'panel'}},transformCallback(f){cbs[id]=f;return id++;},unregisterCallback(){},
   async invoke(cmd,a){ window.__calls.push([cmd,a?JSON.parse(JSON.stringify(a)):null,performance.now()]); if(cmd==='get_settings')return settings; if(cmd==='plugin:app|version')return '0.4.1'; if(cmd==='plugin:event|listen'){ls[id]=[a.event,a.handler];return id++;}
    if(cmd==='glass_shapes'){window.__shapes=a.shapes; window.__drawShapes?.(); return null;}
    if(cmd in extra){const v=extra[cmd]; if(v&&v.__throw)throw v.__throw; return v;} return null;}}; },{settings:s,extra:{...STATE(),...state}});
 await p.goto(`http://127.0.0.1:${b.port}/?dist=${encodeURIComponent(dist)}`);
 await p.addStyleTag({content:`@font-face{font-family:"Segoe Fluent Icons";src:url(data:font/otf;base64,${FONT})}${see?`html,body{background:transparent}`:''}${css}`});
 if(see) await p.evaluate(({bg,glass,clear})=>{ const w=document.createElement('div'); w.id='wall'; w.style.cssText='position:fixed;inset:0;z-index:-20;'; const f=(blur,clip)=>{const d=document.createElement('div'); d.style.cssText=`position:absolute;inset:-60px;background:${bg};${blur?`filter:blur(30px);`:''}`; const o=document.createElement('div'); o.style.cssText=`position:absolute;inset:0;overflow:hidden;clip-path:${clip||'none'}`; o.append(d); return o;}; w.append(f(false)); document.documentElement.prepend(w); if(glass&&!clear) w.append(f(true,'inset(16px round 32px)')); if(glass&&clear){const g=document.createElement('div'); w.append(g); window.__drawShapes=()=>{g.replaceChildren(...(window.__shapes||[]).map(s=>{const o=f(true,`inset(${s.y}px ${innerWidth-s.x-s.width}px ${innerHeight-s.y-s.height}px ${s.x}px round ${s.radius}px)`);o.style.opacity=s.opacity;return o;}));}; window.__drawShapes();} },{bg:WALL[wall],glass,clear:s.glassClear});
 await p.evaluate(b=>window.__fire('panel-shown',{backdrop:b,hover:false,no_blur:false}),transparentBackdrop??(see?{bloom:45,light:90,dark:8,busy:85}[wall]:null));
 await p.waitForTimeout(350); await p.evaluate(()=>{delete document.documentElement.dataset.island}); await p.evaluate(()=>document.fonts.ready); await p.waitForTimeout(150);
 p.calls=c=>p.evaluate(c=>window.__calls.filter(x=>x[0]===c).map(x=>x[1]),c); p.fire=(e,v)=>p.evaluate(([e,v])=>window.__fire(e,v),[e,v]);
 p.tab=async n=>{await p.locator(`nav.tabs button[aria-label="${n}"]`).click();await p.waitForTimeout(300)}; p.edit=async()=>{await p.getByLabel('Edit home').click();await p.waitForTimeout(400)};
 p.settings=async(...o)=>{await p.locator('header button[aria-label="Settings"]').click(); for(const n of o){await p.locator('button.setting.link',{hasText:n}).first().click();} await p.waitForTimeout(250)};
 return p; }
const shot=async(p,f)=>{await p.waitForTimeout(150); await p.screenshot({path:f});};
module.exports={launch,open,shot,STATE,SETTINGS,tile,ALL,WALL,DIST};
