// Confirm the web player's actual camera uniforms and travel geometry follow
// the same route as the CLI inspector. Input is produced by ue_splines.py.
import fs from 'node:fs';
import assert from 'node:assert/strict';
const expected = JSON.parse(fs.readFileSync(0,'utf8'));
const {instance:{exports:m}} = await WebAssembly.instantiate(fs.readFileSync(process.argv[2]),{});
const q = k => m.query(k) >>> 0;
const check = result => assert.equal(result,1,new TextDecoder().decode(new Uint8Array(m.memory.buffer,q(90),q(91))));
const archive=fs.readFileSync(process.argv[3]);
const address=m.reserve(archive.length);
assert.ok(address);
new Uint8Array(m.memory.buffer,address,archive.length).set(archive);
check(m.start(0));
assert.equal(q(21),180);
m.release_static();
check(m.frame(0,0,0,0,2,640,360));
const dist = (a,b) => Math.hypot(...a.map((v,i)=>v-b[i]));
let frames=0, vertices=0, maxPos=0, maxAxis=0, maxFov=0;
for(let tick=1;tick<=180;tick++){
    check(m.frame(1/60,0,0,0,0,640,360));
    assert.equal(q(18),tick);
    assert.equal(q(24),0);
    const sample=expected[tick];
    if(!sample)continue;
    const uniforms=new Float32Array(m.memory.buffer,q(9),128);
    assert.ok(uniforms.every(Number.isFinite));
    maxPos=Math.max(maxPos,dist(Array.from(uniforms.slice(32,35)),sample.eye));
    maxAxis=Math.max(maxAxis,dist(Array.from(uniforms.slice(40,43)),sample.direction));
    maxFov=Math.max(maxFov,Math.abs(Math.atan(uniforms[51])*360/Math.PI-sample.fov));
    const bytes=new DataView(m.memory.buffer,q(5),40*q(6));
    const center=[0,0,0];
    let found=0, facing=null;
    for(let off=0;off<bytes.byteLength;off+=40){
        if((bytes.getUint32(off+32,false)>>>8)!==0x9F21DE)continue;
        for(let j=0;j<3;j++)center[j]+=bytes.getFloat32(off+4*j,true)/24;
        if(found===16)facing=[0,1,2].map(j=>bytes.getFloat32(off+12+4*j,true));
        found++;
    }
    assert.equal(found,24);
    center[2]-=0.3;
    maxPos=Math.max(maxPos,dist(center,sample.origin));
    const radians=sample.yaw*Math.PI/180;
    maxAxis=Math.max(maxAxis,dist(facing,[Math.sin(radians),Math.cos(radians),0]));
    vertices+=found;
    frames++;
}
assert.equal(q(19),1);
assert.equal(frames,121);
assert.ok(maxPos<0.00012 && maxAxis<0.00012 && maxFov<0.00012,JSON.stringify({maxPos,maxAxis,maxFov}));
console.log(JSON.stringify({ok:true,frames,vertices,max_m:maxPos,max_axis_delta:maxAxis,max_fov_deg:maxFov,
                            digest:q(20).toString(16).padStart(8,'0')}));
