// Run the actual standalone HTML payload or a raw WASM + SFP pair. No browser shim.
import fs from 'node:fs';
import assert from 'node:assert/strict';
import path from 'node:path';
const args=process.argv.slice(2);
let wasm,game,report;
if(args[0]?.endsWith('.html')){
  const html=fs.readFileSync(args.shift(),'utf8');
  const match=html.match(/,GAME="([A-Za-z0-9+/=]+)",MODULE="([A-Za-z0-9+/=]+)"/);
  assert.ok(match,'Missing embedded game or WASM');
  game=Buffer.from(match[1],'base64');wasm=Buffer.from(match[2],'base64');
  const dir=path.dirname(process.argv[2]);
  assert.ok(fs.readFileSync(path.join(dir,'game.sfp')).equals(game));
  report=JSON.parse(fs.readFileSync(path.join(dir,'report.json'),'utf8'));
}else{
  wasm=fs.readFileSync(args.shift());game=fs.readFileSync(args.shift());
  report=JSON.parse(fs.readFileSync(args.shift(),'utf8'));
}
const hex=n=>n.toString(16).padStart(8,'0');
const {instance:{exports:m}}=await WebAssembly.instantiate(wasm,{});
const q=k=>m.query(k)>>>0;
const read=(p,n)=>new Uint8Array(m.memory.buffer,p,n);
const put=b=>{const ptr=m.reserve(b.length);assert.ok(ptr);read(ptr,b.length).set(b)};
const text=(p,n)=>new TextDecoder().decode(read(p,n));
const ok=result=>assert.equal(result,1,text(q(90),q(91)));
const frame=(dt=0,keys=0,cmd=0)=>ok(m.frame(dt,keys,0,0,cmd,640,360));
const resume=data=>{put(data);return m.restore()};
const tests={runtime:'WebAssembly',rendered:false,chapters:[]};
const bad=Buffer.from(game);bad[15]^=1;put(bad);assert.equal(m.start(0),0);
put(game);ok(m.start(0));
assert.equal(hex(q(22)),report.content_crc32);
if(report.content_id)assert.equal(hex(q(30)),report.content_id);
assert.equal(q(26),report.chapters.length);
tests.content_id=hex(q(30));
frame(.1);assert.equal(q(18),0);
if(report.chapters[0].ticks>24){
  frame(.1,0,2);assert.equal(q(18),6);assert.equal(q(28),1);
  frame(.1,0,128);assert.equal(q(27),1);assert.equal(q(18),6);
  frame(.1,4,1);assert.equal(q(28),0);assert.equal(q(18),12);
  frame(0,0,8);assert.equal(q(18),0);
}
for(const [i,chapter] of report.chapters.entries()){
  assert.equal(q(25),i); assert.equal(q(21),chapter.ticks);
  assert.ok(q(2)>0 && q(4)%3===0); const triangles=q(4)/3;
  if(chapter.static_triangles!==undefined)assert.equal(triangles,chapter.static_triangles);
  const name=text(q(16),q(17));assert.ok(name.includes(chapter.title));
  assert.equal(q(15),chapter.textures);
  for(let j=0;j<q(15);j++)assert.ok(q(32+j)>0);
  m.release_static();assert.equal(q(2),0);
  frame();assert.ok(q(6)>0 && q(8)%3===0 && q(11)>0);
  const uniforms=new Float32Array(m.memory.buffer,q(9),128);
  assert.ok(uniforms.every(Number.isFinite));
  if(chapter.ticks){
    frame(0,0,2);
    for(let k=0;k<Math.ceil(chapter.ticks/12)+2 && q(19)===0;k++){
      frame(.2);assert.equal(q(24),0,'A demo must not write player saves');
    }
    assert.equal(q(19),1); assert.equal(q(18),chapter.ticks);
  }
  assert.equal(hex(q(20)),chapter.digest);
  const ptr=m.mix(4096);const sound=new Int16Array(m.memory.buffer,ptr,4096);
  const peak=Math.max(...sound.map(x=>Math.abs(x)));assert.ok(peak>0);
  assert.equal(m.mix(4097),0);
  tests.chapters.push({name,ticks:q(18),digest:hex(q(20)),triangles,pcm_peak:peak});
  if(i+1<report.chapters.length){frame(0,0,64); assert.equal(q(24),0);}
}
if(args.length){
  const legacy=fs.readFileSync(args.shift());
  assert.equal(legacy.toString('ascii',0,4),'SFS3');
  assert.equal(resume(legacy),1);assert.equal(q(25),legacy.readUInt32LE(8));
  const checkpoint=q(18);assert.ok(checkpoint>0);
  for(let k=0;k<3;k++){
    frame(.05,1);frame(0,0,4);assert.equal(q(18),checkpoint);
  }
  const corrupt=Buffer.from(legacy);corrupt[20]^=1;
  assert.equal(resume(corrupt),0);assert.equal(q(18),checkpoint);
  tests.legacy_restore={chapter:q(25)+1,tick:checkpoint,retries:3};
}
console.log(JSON.stringify({ok:true,...tests},null,2));
