"""Local-only UE editor source and previously cooked geometry regression.
Usage: python3 tests/ue_samples.py COMPILER UE_ROOT OLD_PACK_DIR NEW_REPORT_DIR
"""
from pathlib import Path
import subprocess, sys, json

compiler,engine,old,artifacts=map(lambda v:Path(v).resolve(),sys.argv[1:5])
artifacts.mkdir(parents=True,exist_ok=False)
content=engine/"Engine/Content"

def invoke(*args,save=None,expect=True):
    p=subprocess.run([str(compiler),*map(str,args)],text=True,capture_output=True)
    try:
        value=json.loads(p.stdout or p.stderr)
    except ValueError as e:
        raise AssertionError((args,p.returncode,p.stdout[:240],p.stderr[:240])) from e
    if save:
        (artifacts/save).write_text(json.dumps(value,indent=2,ensure_ascii=False)+"\n")
    assert value["ok"]==(p.returncode==0), (args,value)
    if expect:
        assert value["ok"], (args,value)
    return value

def inspect_catalog():
    out=[]
    for f in sorted([*content.rglob('*.uasset'),*content.rglob('*.umap')]):
        info=invoke('catalog',f,'--properties')
        out.append(dict(path=f.relative_to(content).as_posix(),report=info))
    (artifacts/'catalog.json').write_text(json.dumps(out,ensure_ascii=False))
    tables=sum(i['report']['property_tables_read'] for i in out)
    exports=sum(i['report']['export_count'] for i in out)
    print('packages',len(out),'property_tables',tables,'exports',exports)
    assert tables==exports
    return {'packages':len(out),'property_tables':tables,'exports':exports}

def map_one(file,count,external):
    name=file.stem
    meta=invoke("map-info",file,engine,save=name+"-metadata.json")
    assert not meta['mesh_payloads_read'] and not meta['original_scripts']
    assert meta['external_actor_packages']==external,(name,meta)
    game=artifacts/(name+".game")
    packed=old/(name+"-a.sfp")
    result=invoke("import-map",file,game,engine,"--reuse",packed,save=name+"-conversion.json")
    assert result['converted']==count, (name,result['converted'],result['skipped'])
    assert result['validation']['verified_win'] and not result['original_scripts']
    assert result['external_actor_packages']==external
    previous=json.loads((old/(name+"-a.json")).read_text('utf-8-sig'))
    previous={i['component']:i for i in previous['instances']}
    for obj in result['instances']:
        ref=previous[obj['component']]
        assert obj['asset']==ref['asset'] and obj['packed_mesh']
        assert all(abs(a-b)<.0001 for a,b in zip(obj['pivot_m'],ref['pivot_m']))
        assert all(abs(a-b)<.0001 for aa,bb in zip(obj['aabb_m'],ref['aabb_m']) for a,b in zip(aa,bb))
    cooked=invoke("cook",game,artifacts/(name+".sfp"),engine,"--reuse",packed,"--strict",save=name+"-cook.json")
    assert cooked['verified_win']
    meshes=cooked['chapters'][0]['imported_meshes']
    assert all(m['source']=='packed_asset' and not m['source_revision_checked'] for m in meshes)
    assert len(meshes)==len({i['asset'] for i in result['instances']})
    return dict(name=name,external=external,converted=count,unique_meshes=len(meshes),
                applied=result['overrides_applied'],fallback=result['override_fallbacks'],
                skipped=len(result['skipped']),digest=cooked['chapters'][0]['digest'])

summary=dict(catalog=inspect_catalog(),mesh_source="local SFP supplied by --reuse",
             fresh_oodle_decode=False,maps=[])
basic=invoke("material",content/"BasicShapes/BasicShapeMaterial.uasset",save="basic-material.json")
assert "F3F3F3" in basic["suggested_spec"] and not basic["computed_graph"]
for path,count,external in [('Maps/Templates/Template_Default',1,0),('Maps/Templates/TimeOfDay_Default',2,0),
                            ('Maps/Templates/VR-Basic',16,0),('WorldPartition/UnitTests/FourCubes',6,8)]:
    row=map_one(content/(path+'.umap'),count,external)
    print(row,flush=True)
    summary["maps"].append(row)
assert summary['maps'][-1]['applied']>0
summary['ok']=True
(artifacts/'summary.json').write_text(json.dumps(summary,indent=2,ensure_ascii=False)+'\n')
