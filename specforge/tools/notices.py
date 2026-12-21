"""Collect unmodified dependency notices for the Linux x86-64 native tools."""
from pathlib import Path
from subprocess import check_output
import json

root=Path(__file__).resolve().parents[1]
platform='x86_64-unknown-linux-gnu'
metadata=json.loads(check_output(['cargo','metadata','--manifest-path',str(root/'linux/Cargo.toml'),
        '--format-version','1','--offline','--locked','--filter-platform',platform]))
entries, texts, inventory = [], {}, []
for crate in sorted(metadata['packages'],key=lambda p:(p['name'],p['version'])):
    if not crate['source']:
        continue
    name=crate['name']
    path=Path(crate['manifest_path']).parent
    files=sorted(f for f in path.iterdir() if f.is_file() and f.name.lower().startswith(
            ('license','licence','notice','copyright','copying','legal')))
    # These archives declare Apache-2.0 but do not include a top-level license.
    source="crate"
    if not files:
        if name not in ('profiling','spirv') or 'Apache-2.0' not in crate['license']:
            raise RuntimeError(f'Check notices for {name}')
        files=[Path('/usr/share/common-licenses/Apache-2.0')]
        source="Apache-2.0, system copy"
    refs=[]
    for f in files:
        content=f.read_text(encoding='utf8')
        index=texts.setdefault(content,len(texts)+1)
        refs.append(f"{f.name} [{index}]")
    inventory.append(dict(name=name,version=crate['version'],license=crate['license'],
                          repository=crate['repository'],source=source,notices=refs))
    entries.append(f"{name} {crate['version']}   {crate['license']}\n"
                   f"  {crate['repository'] or crate['homepage'] or 'https://crates.io/crates/'+name}\n"
                   f"  {source}   {', '.join(refs)}")
intro="""SpecForge 0.3.0   Linux x86-64   Rust dependency notices

This inventory includes build-time crates resolved for the Linux target.
The numbers in brackets refer to the full texts below. Identical texts are
included once. The crates profiling and spirv declare Apache-2.0 and their
archives do not contain a top-level license, so a standard copy is supplied.
The Rust standard library has its own copyright inventory. Unreal Engine
terms are in the accompanying UE license. System libraries including SDL2,
Cairo and GdkPixbuf, GPU drivers and optional FFmpeg are installed separately.
No driver, SDL2 library, FFmpeg binary or font file is bundled here.

"""
payload=intro+"\n\n".join(entries)+"\n\n"
for content,index in texts.items():
    payload+=f"===== [{index}] =====\n"+content+"\n\n"
(root/'linux/THIRD-PARTY.txt').write_text(payload)
(root/'linux/dependencies.json').write_text(json.dumps(inventory,indent=2,ensure_ascii=False)+'\n')
print(json.dumps(dict(crates=len(inventory),texts=len(texts),platform=platform)))

