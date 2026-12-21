"""Compare the actual UE 5.9 CurveEvaluation.cpp to the installed agent.

Builds the licensed source locally through a small compatibility header,
substituting standard math for engine intrinsics absent from the source subset.
No engine source, reference executable or compiled game leaves the temporary test.
"""
from pathlib import Path
import argparse
import json
import math
import subprocess
import tempfile

HEADER = r"""
#pragma once
#include <cmath>
#include <limits>
#include <cstdint>
using int32 = std::int32_t;
constexpr double UE_DOUBLE_SMALL_NUMBER = 1.e-8;
constexpr double UE_DOUBLE_PI = 3.14159265358979323846;
template<class T> struct TNumericLimits {
    static T Lowest(){return std::numeric_limits<T>::lowest();}
};
struct FMath {
    static bool IsNearlyZero(double x){return std::abs(x)<=UE_DOUBLE_SMALL_NUMBER;}
    static bool IsNearlyEqual(double x,double y){return IsNearlyZero(x-y);}
    static float Atan(float x){return std::atan(x);}
    static void SinCos(float* s,float* c,float x){*s=std::sin(x);*c=std::cos(x);}
    static float Sqrt(float x){return std::sqrt(x);}
    static float Lerp(float a,float b,float t){return a+(b-a)*t;}
};
enum ERichCurveTangentWeightMode {
    RCTWM_WeightedNone, RCTWM_WeightedArrive, RCTWM_WeightedLeave, RCTWM_WeightedBoth
};
enum { RCTM_None, RCIM_Constant, RCIM_Linear, RCIM_Cubic };
struct FRichCurveKey {
    float Time=0,Value=0,LeaveTangent=0,ArriveTangent=0,LeaveTangentWeight=0,ArriveTangentWeight=0;
    int TangentMode=1,InterpMode=RCIM_Cubic;
    ERichCurveTangentWeightMode TangentWeightMode=RCTWM_WeightedNone;
};
namespace UE::Curves {
    float EvalForTwoKeys(const FRichCurveKey&, const FRichCurveKey&, float);
    inline float BezierInterp(float a,float b,float c,float d,double u) {
        double v=1.-u;
        return float(v*v*v*a + 3*v*v*u*b + 3*v*u*u*c + u*u*u*d);
    }
}
"""
MAIN = r"""
#include "Curves/CurveEvaluation.h"
#include <iostream>
#include <iomanip>
int main(){
    FRichCurveKey a,b;
    int tick;
    b.Time=1;
    while(std::cin >> tick >> a.Value >> b.Value >> a.LeaveTangent >> b.ArriveTangent >>
          a.LeaveTangentWeight >> b.ArriveTangentWeight){
        a.TangentWeightMode=a.LeaveTangentWeight<0?RCTWM_WeightedNone:RCTWM_WeightedLeave;
        b.TangentWeightMode=b.ArriveTangentWeight<0?RCTWM_WeightedNone:RCTWM_WeightedArrive;
        std::cout << std::setprecision(10) << UE::Curves::EvalForTwoKeys(a,b,float(tick)*(1.f/60.f)) << '\n';
    }
}
"""
# value0, value1, slope0, slope1, outgoing length, incoming length. -1 means auto.
CASES = [
    (0, 3, 0, 0, 0.1, 0.6), (0, 4, 2, -3, 0.4, -1), (-1, 2, 4, 1, -1, 0.8),
    (0.5, 1, 0, 0, 0, 0), (0, 1, 0, 0, 2, 2), (1, -1, -0.5, 3, 2.2, 1.4),
    (-2, 1, 0.01, -0.02, 0.2, 0.15), (2, -3, -9, -6, 1.1, 3.5),
    (0, 1, 0, 0, 0.2, -1), (0, 1, 0, 0, -1, 0.75), (2, 6, 4, 4, -1, -1)
]


def scene():
    def weight(n):
        return str(n) if n >= 0 else "auto"
    rows = ["spec 2", "title 星轨", "density 0", "world meadow 18 0 -3", "spawn 0 -8 0",
            "timer cue 0.25", "timer finish 1.5"]
    for i, (a, b, l, r, x, y) in enumerate(CASES):
        rows += [f"part c{i} box {0xA92D40 + i:06X} {i-5} 1 =4 0.6 0.7 0.8 0 none",
                 f"track c{i} z once cubic 0:{a}:0:{l}:auto:{weight(x)} 1:{b}:{r}:0:{weight(y)}:auto",
                 f"on cue play c{i}"]
    return "\n".join([*rows, "on finish win", "route cue finish", ""])


def reference(root, temp):
    src = root / "Engine/Source/Runtime/Engine/Private/Curves/CurveEvaluation.cpp"
    headers = temp / "Curves"
    headers.mkdir()
    (headers / "CurveEvaluation.h").write_text(HEADER)
    (headers / "RichCurve.h").write_text('#include "CurveEvaluation.h"\n')
    exe = temp / "compare"
    subprocess.run(["g++", "-std=c++17", "-O1", "-ffp-contract=off", "-ftrivial-auto-var-init=zero",
                    "-I", temp, src, "-x", "c++", "-", "-o", exe],
                   check=True, text=True, input=MAIN, timeout=120)
    data = "\n".join(" ".join(map(str, (tick, *case))) for tick in range(1, 60) for case in CASES)
    values = subprocess.check_output([exe], input=data, text=True, timeout=30)
    return list(map(float, values.splitlines()))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler", type=Path)
    parser.add_argument("ue_root", type=Path)
    parser.add_argument("--wasm", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="SpecForge curves ") as td:
        temp = Path(td)
        expected = reference(args.ue_root.resolve(), temp)
        archive = temp / "weighted.sfp"
        tool = args.compiler.resolve()
        r = subprocess.run([tool, "cook", "-", archive, "--strict"], input=scene(), text=True,
                           capture_output=True, timeout=60)
        assert r.returncode == 0, (r.stdout, r.stderr)
        report = json.loads(r.stdout)
        assert report["verified_win"] and report["chapters"][0]["ticks"] == 90
        requests = []
        for tick in range(14, 77):
            requests += [dict(cmd="replay", tick=tick), dict(cmd="inspect")]
        requests.append(dict(cmd="quit"))
        log = subprocess.check_output([tool, "agent", archive], text=True, timeout=120,
                                      input="".join(json.dumps(r) + "\n" for r in requests))
        records = [json.loads(s) for s in log.splitlines()]
        assert len(records) == len(requests) + 1 and all(r["ok"] for r in records)
        values = {}
        for r in records[2:-1:2]:
            tick = r["tick"]
            assert len(r["parts"]) == len(CASES)
            vals = []
            for i, part in enumerate(r["parts"]):
                assert part["id"] == f"c{i}" and part["play_tick"] == (15 if tick >= 15 else None)
                tr, = part["tracks"]
                assert tr["weighted"] == (i != len(CASES) - 1) and tr["curve"] == "cubic"
                vals.append(tr["value"])
            values[tick] = vals
        assert values[14] == values[15] == [c[0] for c in CASES]
        assert values[75] == values[76] == [c[1] for c in CASES]
        actual = [value for tick in range(16, 75) for value in values[tick]]
        assert len(actual) == len(expected) == 59 * len(CASES)
        diffs = [abs(a-b) for a, b in zip(actual, expected)]
        assert all(map(math.isfinite, diffs))
        worst = max(range(len(diffs)), key=diffs.__getitem__)
        assert diffs[worst] < 0.00002, (worst//len(CASES)+1, worst%len(CASES),
                                       actual[worst], expected[worst], diffs[worst])
        result = dict(ok=True, scope="local UE CurveEvaluation.cpp with standard math shims",
                      tracks=len(CASES), samples=len(diffs), max_abs_error=max(diffs),
                      mean_abs_error=sum(diffs)/len(diffs), cue_tick=15, end_tick=90,
                      digest=report["chapters"][0]["digest"])
        if args.wasm:
            js = Path(__file__).with_name("weighted.mjs")
            result["wasm"] = json.loads(subprocess.check_output(
                ["node", js, args.wasm.resolve(), archive], input=json.dumps(values), text=True, timeout=120))
        print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
