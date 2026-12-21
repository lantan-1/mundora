// Test the real web vertex buffer against recorded native inspector values.
// Called by ue_curves.py, on a synthetic specification with eleven colored boxes.
import fs from 'node:fs';
import assert from 'node:assert/strict';
const expected = JSON.parse(fs.readFileSync(0, 'utf8'));
const {instance: {exports: m}} = await WebAssembly.instantiate(fs.readFileSync(process.argv[2]), {});
const q = k => m.query(k) >>> 0;
const error = () => new TextDecoder().decode(new Uint8Array(m.memory.buffer,q(90),q(91)));
const ok = result => assert.equal(result, 1, error());
const archive = fs.readFileSync(process.argv[3]);
const address = m.reserve(archive.length);
assert.ok(address);
new Uint8Array(m.memory.buffer,address,archive.length).set(archive);
ok(m.start(0));
assert.equal(q(21),90);
m.release_static();
ok(m.frame(0,0,0,0,2,640,360));
let count=0, samples=0, maxError=0;
for(let tick=1; tick<=90; ++tick){
    ok(m.frame(1/60,0,0,0,0,640,360));
    assert.equal(q(18),tick);
    if(!(tick in expected)) continue;
    const values=expected[tick];
    const found=values.map(()=>({min:Infinity,max:-Infinity,count:0}));
    const vertices = new DataView(m.memory.buffer,q(5),40*q(6));
    for(let off=0;off<vertices.byteLength;off+=40){
        const index=(vertices.getUint32(off+32,false)>>>8)-0xA92D40;
        if(index<0 || index>=values.length)continue;
        const z=vertices.getFloat32(off+8,true);
        const box=found[index];
        box.min=Math.min(box.min,z);
        box.max=Math.max(box.max,z);
        box.count++;
    }
    found.forEach((bounds,i)=>{
        assert.equal(bounds.count,24);
        const delta=Math.max(Math.abs(bounds.min-4-values[i]),Math.abs(bounds.max-4.8-values[i]));
        assert.ok(delta<0.00002,JSON.stringify({tick,i,delta,bounds,expected:values[i]}));
        maxError=Math.max(delta,maxError);
        count+=bounds.count;
        samples++;
    });
}
assert.equal(q(19),1);
console.log(JSON.stringify({ok:true, cue_tick:15, samples, vertices_checked:count, max_abs_error:maxError,
                            end_tick:q(18), digest:q(20).toString(16).padStart(8,'0')}));
