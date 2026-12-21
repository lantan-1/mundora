import fs from 'node:fs';
import assert from 'node:assert/strict';

const {instance:{exports:e}}=await WebAssembly.instantiate(fs.readFileSync(process.argv[3]));
const native=fs.readFileSync(process.argv[2]);
const a=new Uint32Array(native.buffer,native.byteOffset,native.length/4);
const p=e.trace();
const b=new Uint32Array(e.memory.buffer,p,e.words());
const f = u => new Float32Array(new Uint32Array([u]).buffer)[0];
const hex = u=>u.toString(16).padStart(8,'0');
assert.equal(a.length,b.length);
const reports={};
for(let i=0;i<a.length;){
    const c=a[i], tick=a[i+1], stride=14+a[i+3]*3;
    assert.equal(c,b[i]); assert.equal(tick,b[i+1]); assert.equal(a[i+3],b[i+3]);
    const r=reports[c]??={ticks:0,differentDigests:0,differentRawFrames:0};
    r.ticks=tick; r.native=hex(a[i+2]); r.wasm=hex(b[i+2]);
    if(a[i+2]!==b[i+2]) {r.firstDigest??=tick; r.differentDigests++;}
    for(let j=4;j<stride;j++) if(a[i+j]!==b[i+j]){
        r.firstRaw??={tick,field:j-4,native:f(a[i+j]),wasm:f(b[i+j])};
        r.differentRawFrames++;break;
    }
    i+=stride;
}
console.log(JSON.stringify(reports,null,2));
if(Object.values(reports).some(r=>r.differentDigests)) process.exitCode=1;
