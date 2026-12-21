"""Synthetic UE editor packages for independent serialization streams and script bounds."""
import json
from pathlib import Path
import sys
import tempfile

from ue_sections import fixture
from ue_source import command

MAIN = "697DD581-E64F41AB-AA4A51EC-BEB7B628"
RELEASE = "D89B5E42-24BD4D46-8412ACA8-DF641779"
BRANCH = "601D1886-AC644F84-AA16D3DE-0DEAC7D6"
VERSIONS = {
    MAIN:118, RELEASE:47, BRANCH:124,
    "AF43A65D-7FD34947-98733E8E-D9C1BB05":15,
    "D78A4A00-E8584697-BAA819B5-487D46B4":18,
    "12F88B9F-88754AFC-A67CD90C-383ABD29":48,
    "E4B068ED-F49442E9-A231DA0B-2E46BB41":40,
    "5579F886-933A4C1F-83BA087B-6361B92F":2,
    "612FBE52-DA53400B-910D4F91-9FB1857C":1,
    "9C54D522-A8264FBE-94210746-61B482D0":44,
}


def main(tool):
    with tempfile.TemporaryDirectory(prefix="specforge-custom-") as temp:
        asset = Path(temp) / "Synthetic.uasset"
        accepted, rejected = [], []
        default = dict(version=1010, versions=tuple(VERSIONS.items()), weight_bits=16, weights=(65535,))

        def check(label, ok=False, **options):
            settings = default | options
            asset.write_bytes(fixture(**settings))
            if not ok:
                report = command(tool, "skeleton", asset, error="E_SKELETAL")
                rejected.append([label,report["message"]])
                return
            report = command(tool, "skeleton", asset)
            assert report["ue5"] == settings["version"]
            assert report["skin_weight_bits"] == settings["weight_bits"]
            assert report["limits"]["soft_vertex_bytes"] == 112+12*settings["weight_bits"]//8
            assert report["mesh"]["used_slots"] == [1,3] and report["skinned_vertices"] == 6
            assert all(s["cloth_mapping_lods"] == len(settings.get("cloth_counts", ())) for s in report["sections"])
            probe = command(tool, "probe", asset)["asset"]
            assert probe["custom_versions"] == dict(settings["versions"])
            accepted.append(label)

        def custom(key, value):
            return tuple((VERSIONS | {key:value}).items())

        check("streams_1010", True)
        check("streams_1011", True, version=1011, versions=tuple(reversed(tuple(VERSIONS.items()))))
        check("u8_before_90", True, versions=custom(MAIN,89), weight_bits=8, weights=(255,))
        check("u16_from_90", True, versions=custom(MAIN,90))
        check("minimum_full_layout", True, version=1004, versions=custom(MAIN,58), weight_bits=8, weights=(255,))
        check("two_empty_lod_arrays", True, cloth_counts=(0,0))
        check("sub_byte_influence", True, weights=(1,65534), max_influences=2)
        check("full_precision_pair", True, weights=(32543,32992), max_influences=2)
        check("empty_versions", versions=())
        for key in VERSIONS:
            check("missing_"+key,versions=tuple((k,v) for k,v in VERSIONS.items() if k!=key))
        check("duplicate_guid",versions=(*VERSIONS.items(),(MAIN,89)))
        check("old_main",versions=custom(MAIN,57))
        check("future_main",versions=custom(MAIN,120))
        check("future_release",versions=custom(RELEASE,52))
        check("old_branch",versions=custom(BRANCH,21))
        check("future_wireframe",versions=custom(BRANCH,171))
        check("u8_claims_u16",weight_bits=8,weights=(255,))
        check("u16_claims_u8",versions=custom(MAIN,89))
        check("cloth_payload",cloth_counts=(0,1))
        check("negative_mapping",cloth_counts=(-1,))
        check("excessive_bias_count",cloth_counts=(0,)*65)
        check("cloth_binding",cloth=True)
        check("cloth_source",sets=((2,0,1),))
        check("script_prefix",script_start=1)
        check("script_overrun",script_delta=1)
        check("script_short",script_delta=-1)
        check("script_out_of_export",script_delta=50000)
        check("zero_script",script_delta=-8)
        check("invalid_ext_version",version=1012)
        check("weight_sum",weights=(30000,100),max_influences=2)
        check("too_many_influences",weights=(1,65534))
        check("truncated",serial_trim=1000)
        print(json.dumps(dict(ok=True, accepted=len(accepted), rejected=len(rejected),
                              valid=accepted, invalid=rejected), ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
