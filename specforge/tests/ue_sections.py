"""Exercise the release CLI with complete synthetic UE 1004 editor packages.

Uses no editor installation and never reads or copies official content.
"""
from pathlib import Path
from struct import pack
import json
import subprocess
import sys
import tempfile

NAMES = ["None", "SkeletalMesh", "Fixture", "Joint", "Slot", "Original"]


def ints(*values):
    return pack("<" + "i" * len(values), *values)


def shorts(*values):
    return pack("<" + "H" * len(values), *values)


def name(label, suffix=0):
    return ints(NAMES.index(label), suffix)


def string(text):
    data = text.encode("ascii") + b"\0"
    return ints(len(data)) + data


def flags(override=False):
    return ints(int(override)) + bytes([2 if override else 3]) + ints(*([0, 0] if override else [1, 1]))


def clothing(present=False):
    return shorts(0 if present else 65535) + bytes(16) + ints(-1)


def fixture(*, slots=4, mat=(1, 3), bones=2, base=(3, 0), first=(0, 3),
            indices=(3, 4, 5, 0, 1, 2), originals=(2, 5), parents=(-1, -1),
            mappings=((0,), (1,)), active=None, local=0, wide=False, sets=(),
            weights=(255,), max_influences=1, overlap=(0, 1), source=(),
            lods=1, sections=2, vertices=6, cloth=False, disabled=False,
            count=3, tris=1, serial_trim=0, version=1004, ref=0,
            versions=(), weight_bits=8, cloth_counts=None, script_start=0, script_delta=0):
    labels = b"".join(string(n) + ints(0) for n in NAMES)
    prefix = pack("<I", 0x9E2A83C1) + ints(-8, 864, 522, version, 0, len(versions))
    for guid, value in versions:
        prefix += pack("<4Ii", *(int(k,16) for k in guid.split("-")), value)
    summary = string("/Game/Fixture") + ints(0)
    extension = bytes(8) if version >= 1008 else b""
    name_offset = len(prefix) + 4 + len(summary) + 40 + len(extension)
    imp_offset = name_offset + len(labels)
    exp_offset = imp_offset + 40
    size = exp_offset + (112 if version >= 1010 else 108)
    header = prefix + ints(size) + summary
    header += ints(len(NAMES), name_offset) + extension + ints(0, 0, 0, 1, exp_offset, 1, imp_offset, size)
    header += labels + name("None") * 2 + ints(0) + name("SkeletalMesh") + name("None") + ints(0)
    script = (bytes(1) if version >= 1011 else b"") + name("None")
    data = bytearray(script + ints(0) + shorts(0) + bytes(56) + ints(slots))
    for slot in range(slots):
        data += ints(ref) + name("Slot", slot + 1) + ints(1) + name("Original", slot + 1) + bytes(24)
    data += ints(bones)
    for i in range(bones):
        data += name("Joint", i + 1) + ints(-1 if not i else 0, 0)
    data += ints(bones) + pack("<10d", 0, 0, 0, 1, 0, 0, 0, 1, 1, 1) * bones + ints(bones)
    for i in reversed(range(bones)):
        data += name("Joint", i + 1) + ints(i)
    data += shorts(0) + ints(lods) + shorts(0) + ints(sections)
    for i in range(2):
        data += shorts(0, mat[i]) + ints(base[i], tris) + flags() + ints(first[i], 3)
        for x, y in [(0, 0), (1, 0), (0, 1)]:
            v = pack("<3f", x + 2 * i, y, 0) + bytes(24) + pack("<6f", 0, 0, 1, 1, x, y)
            v += bytes(28) + shorts(local if i == 0 else 0) + bytes(22)
            v += (shorts(*weights) if weight_bits == 16 else bytes(weights))
            v += bytes((12 - len(weights)) * (weight_bits // 8))
            assert len(v) == 112 + 12 * (weight_bits // 8)
            data += v
        data += ints(int(wide), len(mappings[i])) + shorts(*mappings[i]) + ints(count, max_influences)
        data += ints(0) if cloth_counts is None else ints(len(cloth_counts), *cloth_counts)
        data += clothing(cloth) + ints(1, overlap[0], 1, overlap[1])
        data += ints(int(disabled), -1, originals[i], parents[i])
    data += ints(len(sets))
    for key, disable, cloth_setting in sets:
        data += ints(key) + shorts(0) + flags(True) + ints(int(disable), 0) + clothing(cloth_setting)
    active = range(bones) if active is None else active
    data += ints(len(indices), *indices, len(active)) + shorts(*active) + ints(len(source))
    for n, start in source:
        data += name("Fixture") + ints(n, start)
    data += ints(0, vertices)
    if serial_trim:
        del data[-serial_trim:]
    header += ints(-1, 0, 0, 0) + name("Fixture") + ints(0) + pack("<qq", len(data), size)
    header += bytes(52) + pack("<qq", script_start, len(script)+script_delta) if version >= 1010 else bytes(64)
    assert len(header) == size
    return header + data


def main(tool):
    with tempfile.TemporaryDirectory(prefix="SpecForge sections ") as temp:
        file = Path(temp) / "Fixture.uasset"
        accepted, rejected = [], []

        def inspect(label, *, invalid=False, **params):
            file.write_bytes(fixture(**params))
            p = subprocess.run([tool, "skeleton", file], capture_output=True, timeout=15)
            assert p.returncode == (2 if invalid else 0), (label, p.returncode, p.stderr, p.stdout[:200])
            result = json.loads(p.stderr if invalid else p.stdout)
            if invalid:
                assert not p.stdout and result["ok"] is False and result["code"] == "E_SKELETAL", (label, result)
                rejected.append(label)
            else:
                assert result["ok"] and result["skinned_vertices"] == 6 and len(result["sections"]) == 2
                assert result["mesh"]["triangles"] == 2 and result["max_influences"] == 1
                assert len(result["section_summary"]) == len(result["sections"]) == 2
                for section, summary in zip(result["sections"], result["section_summary"]):
                    assert summary == {
                        "section": section["section"],
                        "material_index": section["material_index"],
                        "triangles": section["triangles"],
                        "vertices": section["vertices"],
                        "bone_map_count": len(section["bone_map"]),
                        "skin_weight_bits": result["skin_weight_bits"],
                        "original_section": section["original_section"],
                        "source_settings_applied": section["source_settings_applied"],
                    }
                accepted.append(label)
            return result

        basic = inspect("sparse_reversed")
        assert basic["mesh"]["used_slots"] == [1, 3]
        assert basic["material_slots"][3] == {"index": 3, "name": "Slot_3", "imported_name": "Original_3"}
        for i, section in enumerate(basic["sections"]):
            assert section["base_index"] == 3 - i * 3 and section["base_vertex_index"] == 3 * i
            assert section["bone_map"] == [i] and section["material_index"] == 1 + 2 * i
            assert section["overlap_entries"] == 1 and not section["source_settings_applied"]
        chunks = dict(mat=(3, 3), originals=(2, 2), parents=(-1, 0))
        shared = inspect("same_slot_chunks", **chunks)
        assert shared["mesh"]["used_slots"] == [3] and shared["sections"][1]["chunk_parent"] == 0
        assert inspect("slot_zero", mat=(0, 0), base=(0, 3), indices=tuple(range(6)))["mesh"]["used_slots"] == [0]
        assert inspect("last_slot", slots=256, mat=(255, 1))["mesh"]["used_slots"] == [1, 255]
        big = dict(bones=257, mappings=(tuple(range(257)), (1,)), local=256)
        large = inspect("wide_bones", **big, wide=True)
        assert large["sections"][0]["use_16bit_bone_index"] and large["sections"][0]["bone_map"][256] == 256
        changed = inspect("original_settings_and_stale_key", **chunks, sets=((5, 1, 1), (2, 0, 0)))
        for s in changed["sections"]:
            assert s["source_settings_applied"] and s["recompute_tangent"] and s["tangent_mask_channel"] == 2
            assert not s["cast_shadow"] and not s["visible_in_ray_tracing"] and s["generate_up_to_lod"] == 0
        src = inspect("source_points", source=((4, 11),), sets=((5, 0, 0),))
        assert src["active_bones"] == [0, 1] and src["source_meshes"] == [
            {"name": "Fixture", "vertices": 4, "start_imported_vertex": 11}]
        assert [s["source_settings_applied"] for s in src["sections"]] == [False, True]
        invalid = {
            "bad_material": dict(mat=(1, 4)), "slot_budget": dict(slots=257), "slot_ref": dict(ref=42),
            "unaligned": dict(base=(1, 0)), "overlapping": dict(base=(0, 0)), "out_of_range": dict(base=(6, 0)),
            "vertex_gap": dict(first=(0, 4)), "vertex_reuse": dict(first=(0, 2)),
            "cross_section": dict(indices=(2, 4, 5, 0, 1, 2)), "negative_index": dict(indices=(-1, 4, 5, 0, 1, 2)),
            "index_count": dict(indices=(3, 4, 5)), "negative_span": dict(base=(-3, 0)),
            "bad_local": dict(local=1), "bad_bone": dict(mappings=((2,), (1,))),
            "empty_map": dict(mappings=((), (1,))), "missing_wide_flag": big,
            "overlap_key": dict(overlap=(3, 0)), "overlap_value": dict(overlap=(1, 3)),
            "disabled": dict(disabled=True), "disabled_source": dict(sets=((2, 1, 0),)),
            "clothing": dict(cloth=True), "clothing_source": dict(sets=((5, 0, 1),)),
            "bad_active": dict(active=(0, 2)), "duplicate_active": dict(active=(0, 0)), "inactive": dict(active=(0,)),
            "parent_forward": dict(parents=(1, -1)), "parent_material": dict(originals=(2, 2), parents=(-1, 0)),
            "parent_source": dict(mat=(3, 3), parents=(-1, 0)), "influence_budget": dict(max_influences=13),
            "too_many_influences": dict(weights=(128, 127)), "bad_sum": dict(weights=(100,)), "empty": dict(weights=()),
            "wrong_count": dict(count=4), "lod_vertices": dict(vertices=5), "no_sections": dict(sections=0),
            "section_budget": dict(sections=1025), "triangle_budget": dict(tris=400001),
            "duplicate_settings": dict(sets=((2, 0, 0), (2, 0, 0))), "multiple_lods": dict(lods=2),
            "negative_source": dict(source=((4, -1),)), "overflow_source": dict(source=((4, 2147483647),)),
            "wrong_version": dict(version=1005),
        }
        for size in (1, 24, 115, 507, 1000):
            invalid[f"trim_{size}"] = dict(serial_trim=size)
        for label, params in invalid.items():
            inspect(label, invalid=True, **params)
        print(json.dumps(dict(ok=True, scope="synthetic_1004", accepted=len(accepted), rejected=len(rejected),
                              valid=accepted, invalid=rejected), indent=2))


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
