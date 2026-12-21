// Inspect real vertex and index streams for two instances of the same UE mesh.
// node tests/ue_offroad.mjs voyager.wasm < LOCAL_TEST_ARCHIVE
import fs from 'node:fs';
import assert from 'node:assert/strict';

const game = fs.readFileSync(0);
const {instance:{exports:m}} = await WebAssembly.instantiate(fs.readFileSync(process.argv[2]), {});
const q = k => m.query(k) >>> 0;
const hex = n => n.toString(16).padStart(8,'0');
const ok = n => assert.equal(n,1,new TextDecoder().decode(new Uint8Array(m.memory.buffer,q(90),q(91))));
const ptr = m.reserve(game.length);
assert.ok(ptr);
new Uint8Array(m.memory.buffer,ptr,game.length).set(game);
ok(m.start(0));
assert.equal(q(21),120);
const frame = (ticks,cmd=0) => ok(m.frame(ticks/60,0,0,0,cmd,640,360));
const counts = [31086,2940,1762];
const triangles = [47308,3392,1920];
const colors = [0x427ba9,0x1b2739,0xe18c27];

function capture(dynamic,painted) {
    const key = dynamic ? 5 : 1;
    const view = new DataView(m.memory.buffer,q(key),q(key+1)*40);
    const idx = new Uint32Array(m.memory.buffer,q(key+2),q(key+3));
    const slots = new Int8Array(q(key+1)).fill(-1);
    const rgb = [...colors];
    if(painted) rgb[1] = 0xa63f52;
    const result = counts.map(n=>new Float32Array(n*8));
    const emitted = [0,0,0];
    for(let i=0;i<slots.length;i++){
        const off=i*40;
        const color=view.getUint32(off+32,false)>>>8;
        const k=rgb.indexOf(color);
        if(k<0) continue;
        slots[i]=k;
        const base=emitted[k]++*8;
        for(let n=0;n<8;n++){
            const v=view.getFloat32(off+4*n,true);
            assert.ok(Number.isFinite(v));
            result[k][base+n]=v;
        }
        const a=result[k];
        assert.ok(Math.abs(Math.hypot(a[base+3],a[base+4],a[base+5])-1)<1e-4);
    }
    assert.deepEqual(emitted,counts);
    const drawn=[0,0,0];
    for(let i=0;i<idx.length;i+=3){
        const a=slots[idx[i]],b=slots[idx[i+1]],c=slots[idx[i+2]];
        assert.ok(a!==undefined && b!==undefined && c!==undefined);
        if(a===-1 && b===-1 && c===-1) continue;
        assert.ok(a>=0 && a===b && a===c,'triangle crosses material boundaries');
        drawn[a]++;
    }
    assert.deepEqual(drawn,triangles);
    return result;
}

function at(tick) {
    while(q(18)<tick) {
        const start=q(18), n=Math.min(12,tick-start);
        frame(n);
        assert.equal(q(18),start+n);
    }
    assert.equal(q(18),tick);
    assert.equal(q(24),0);
    return capture(true,tick>=30);
}

frame(0,2);
const control=capture(false,false);
const initial=at(29);
assert.deepEqual(initial,at(30)); // Painting alone cannot move a vertex.
const turned=at(90);
assert.deepEqual(turned,at(120));
assert.deepEqual(control,capture(false,false));
const deltas=initial.map((a,k)=>{
    let moved=0,rotated=0;
    const b=turned[k], other=control[k];
    for(let i=0;i<a.length;i+=8) {
        // Static control and animated bind pose agree after undoing the instance translation.
        assert.ok(Math.abs(other[i]-a[i]-5.2)<2e-5);
        for(let j=1;j<8;j++)assert.ok(Math.abs(other[i+j]-a[i+j])<2e-5);
        const distance=j=>Math.hypot(a[j]-b[j],a[j+1]-b[j+1],a[j+2]-b[j+2]);
        if(distance(i)>1e-4) moved++;
        if(distance(i+3)>1e-4) rotated++;
        assert.equal(a[i+6],b[i+6]);
        assert.equal(a[i+7],b[i+7]);
    }
    return {slot:k,vertices:counts[k],triangles:triangles[k],moved,rotated};
});
for (const d of deltas.slice(0,2)) {
    assert.ok(d.moved>0 && d.moved<d.vertices);
    assert.ok(d.rotated>0 && d.rotated<=d.vertices);
}
assert.equal(deltas[2].moved,0);
assert.equal(deltas[2].rotated,0);
assert.equal(q(19),1);
assert.equal(hex(q(20)),'18c1f7b0');
console.log(JSON.stringify({ok:true,backend:'WASM buffers',content_id:hex(q(30)),digest:hex(q(20)),
    ticks:q(18),sections:deltas,control_unchanged:true,uv_unchanged:true,paint_tick:30}));
