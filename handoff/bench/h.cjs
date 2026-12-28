const bench=require('./bench.cjs'); const {launch,STATE,SETTINGS,tile,ALL}=bench;
// open with extra context options (locale, timezoneId) and an optional live backend (echo delay ms)
async function open(b,o={}){ const nb={port:b.port,newPage:x=>b.newPage({...x,...(o.ctx||{})})}; const p=await bench.open(nb,{scale:1,...{},...o}); if(o.echo!==undefined) await sim(p,o.echo); return p;}
async function sim(p,delay){ await p.evaluate(delay=>{ const I=window.__TAURI_INTERNALS__, old=I.invoke.bind(I), S=window.__state; window.__delay=delay; window.__fail={};
 const emit=(ev,k)=>{const snap=JSON.parse(JSON.stringify(S[k])); window.__fire(ev,snap);}; const later=(f)=>setTimeout(f,window.__delay);
 I.invoke=async(cmd,a)=>{ if(window.__fail[cmd]){window.__calls.push([cmd,JSON.parse(JSON.stringify(a||null)),performance.now()]); await new Promise(r=>setTimeout(r,window.__fail[cmd].after||0)); throw window.__fail[cmd].msg;}
  const r=await old(cmd,a);
  if(cmd==='mixer_set_volume') later(()=>{const m=S.mixer_state; if(a.target==='master')m.master.volume=a.volume; else {const x=m.apps.find(q=>q.pid===a.target.app); if(x)x.volume=a.volume;} emit('mixer-changed','mixer_state');});
  if(cmd==='mixer_set_mute') later(()=>{const m=S.mixer_state; if(a.target==='master')m.master.muted=a.muted; else m.apps.find(q=>q.pid===a.target.app).muted=a.muted; emit('mixer-changed','mixer_state');});
  if(cmd==='displays_set_brightness') later(()=>{S.displays_state.displays.find(d=>d.id===a.id).brightness=a.percent; emit('displays-changed','displays_state');});
  if(cmd==='keep_awake_set_mode') later(()=>{const k=S.keep_awake_state; k.mode=a.mode; k.active=a.mode!=='off'; k.endsAt=typeof a.mode==='object'?Date.now()+a.mode.minutes*60000:null; emit('keep-awake-changed','keep_awake_state');});
  return r; }; },delay); }
module.exports={...bench,open,sim};
