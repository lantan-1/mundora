// Real 1004 / 1010 / 1011 skeletal meshes in one local-only archive.
import fs from 'node:fs';
import assert from 'node:assert/strict';
const archive = fs.readFileSync(0);
const {instance:{exports:m}} = await WebAssembly.instantiate(fs.readFileSync(process.argv[2]), {});
const q = n => m.query(n) >>> 0;
const hex = n => n.toString(16).padStart(8,'0');
const ok = n => assert.equal(n,1,new TextDecoder().decode(new Uint8Array(m.memory.buffer,q(90),q(91))));
const ptr = m.reserve(archive.length);
assert.ok(ptr);
new Uint8Array(m.memory.buffer,ptr,archive.length).set(archive);
ok(m.start(0));
assert.equal(q(21),90);
m.release_static();
ok(m.frame(0,0,0,0,2,640,360));
const names=['cube','indexPad','touchPad','biped'];
const rgb=[0x347da2,0xce8132,0x18a88a,0x9d67db];
const counts=[24,7447,11418,6];

function pose(tick){
    while(q(18)<tick){
        const start=q(18), n=Math.min(12,tick-start);
        ok(m.frame(n/60,0,0,0,0,640,360));
        assert.equal(q(18),start+n);
    }
    assert.equal(q(24),0);
    const bytes=new DataView(m.memory.buffer,q(5),q(6)*40);
    const parts=counts.map(n=>new Float32Array(n*8));
    const emitted=[0,0,0,0];
    for(let off=0;off<bytes.byteLength;off+=40){
        const k=rgb.indexOf(bytes.getUint32(off+32,false)>>>8);
        if(k<0)continue;
        const base=8*emitted[k]++;
        const p=parts[k];
        for(let i=0;i<8;i++) {
            p[base+i]=bytes.getFloat32(off+i*4,true);
            assert.ok(Number.isFinite(p[base+i]));
        }
        assert.ok(Math.abs(Math.hypot(p[base+3],p[base+4],p[base+5])-1)<1e-4);
    }
    assert.deepEqual(emitted,counts);
    return parts;
}

const initial=pose(0);
assert.deepEqual(initial,pose(15));
const end=pose(75);
assert.deepEqual(end,pose(90));
const motions=initial.map((a,k)=>{
    const b=end[k];
    let moved=0,normals=0;
    for(let i=0;i<a.length;i+=8){
        const delta=j=>Math.hypot(a[j]-b[j],a[j+1]-b[j+1],a[j+2]-b[j+2]);
        if(delta(i)>1e-5)moved++;
        if(delta(i+3)>1e-5)normals++;
        assert.equal(a[i+6],b[i+6]);
        assert.equal(a[i+7],b[i+7]);
    }
    assert.ok(moved>0,names[k]);
    if(k===1||k===2)assert.ok(moved<counts[k] && normals>0);
    if(k===3)assert.ok(moved===6 && normals===0);
    return {id:names[k],vertices:counts[k],moved,normals};
});
assert.equal(q(19),1);
assert.equal(hex(q(20)),'ef5bdc26');
console.log(JSON.stringify({ok:true,content_id:hex(q(30)),ticks:q(18),digest:hex(q(20)),
    backend:'WASM vertex buffers',motions,uv_unchanged:true}));
