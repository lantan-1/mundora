// Read the real WebGL vertex stream. No browser or GPU required.
// node tests/ue_pose.mjs voyager.wasm < LOCAL_TEST_ARCHIVE
import fs from 'node:fs';
import assert from 'node:assert/strict';

const wasm = fs.readFileSync(process.argv[2]);
const game = fs.readFileSync(0);
const {instance:{exports:m}} = await WebAssembly.instantiate(wasm, {});
const q = k => m.query(k) >>> 0;
const hex = n => n.toString(16).padStart(8,'0');
const message = () => new TextDecoder().decode(new Uint8Array(m.memory.buffer,q(90),q(91)));
const ok = n => assert.equal(n,1,message());
const ptr = m.reserve(game.length);
assert.ok(ptr);
new Uint8Array(m.memory.buffer,ptr,game.length).set(game);
ok(m.start(0));
assert.equal(q(21),313);
assert.equal(q(15),2);
m.release_static();
const frame = (ticks,cmd=0) => ok(m.frame(ticks/60,0,0,0,cmd,640,360));

// Vertex is repr(C) with position, normal, UV0, RGBA and four material bytes.
// Match color and texture so unrelated character or terrain geometry is ignored.
function part(rgb,texture) {
    const bytes = new DataView(m.memory.buffer,q(5),40*q(6));
    const vertices = [];
    for (let off=0;off<bytes.byteLength;off+=40) {
        if ((bytes.getUint32(off+32,false) >>> 8)!==rgb || bytes.getUint8(off+39)!==texture) continue;
        const values=Array.from({length:8},(_,i)=>bytes.getFloat32(off+i*4,true));
        assert.ok(values.every(Number.isFinite));
        assert.ok(Math.abs(Math.hypot(...values.slice(3,6))-1)<1e-4);
        vertices.push(values);
    }
    assert.equal(vertices.length,24,hex(rgb));
    return vertices;
}
function compare(a,b) {
    let moved=0,still=0,normalChanges=0;
    for (let i=0;i<a.length;i++) {
        assert.deepEqual(a[i].slice(6),b[i].slice(6));
        const distance=(base,count) => Math.hypot(...a[i].slice(base,base+count).map((x,j)=>x-b[i][base+j]));
        if (distance(0,3)>1e-4) moved++; else still++;
        if (distance(3,3)>1e-4) normalChanges++;
    }
    return {moved,still,normalChanges};
}
function seek(tick) {
    while (q(18)<tick) {
        const n=Math.min(12,tick-q(18));
        const start=q(18);
        frame(n);
        assert.equal(q(18),start+n);
    }
    assert.equal(q(18),tick);
    assert.equal(q(24),0);
    return {west:part(tick<75?0x2BCEC4:0xFFDB78,tick<75?32:33),east:part(0xFF874C,33)};
}
frame(0,2);
const initial=seek(0);
const before=seek(74);
const trigger=seek(75);
assert.deepEqual(initial.west,before.west);
assert.deepEqual(initial.west,trigger.west);
const active=seek(102);
const finish=seek(165);
const final=seek(313);
const left=compare(trigger.west,active.west);
const right=compare(initial.east,before.east);
for(const c of [left,right]) {
    assert.equal(c.moved,12);
    assert.equal(c.still,12);
    assert.equal(c.normalChanges,12);
}
assert.deepEqual(final.west,finish.west);
assert.equal(q(19),1);
assert.equal(hex(q(20)),'ded754e9');
console.log(JSON.stringify({ok:true,backend:'WASM vertex buffers',rendered:false,
    ticks:q(18),digest:hex(q(20)),content_id:hex(q(30)),left,right,uv_unchanged:true,
    material_change_tick:75,animation_end:165}));
