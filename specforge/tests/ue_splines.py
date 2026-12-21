"""Local numerical comparison for FSplineCurves::GetSegmentLength.

Only the named method from the authorized local source is compiled. The
temporary harness supplies a double vector and the position table, and
reconstructs a ten-step distance-to-key lookup independently of Rust.
"""
import argparse
from pathlib import Path
import json
import math
import subprocess
import tempfile

EYE = [(-8,-12,4),(-2,-8,6),(5,-9,5),(8,-5,4)]
AIM = [(-4,1,2),(-3,3,4),(2,2,5),(4,6,2)]
SHIM = r"""
#include <cassert>
#include <cstdint>
#include <cmath>
#include <iostream>
#include <iomanip>
#include <vector>
#include <algorithm>
using int32=std::int32_t;
#define check(x) assert(x)
struct FVector {
    double x,y,z;
    FVector operator+(FVector o)const{return {x+o.x,y+o.y,z+o.z};}
    FVector operator-(FVector o)const{return {x-o.x,y-o.y,z-o.z};}
    FVector operator*(FVector o)const{return {x*o.x,y*o.y,z*o.z};}
    FVector operator*(double s)const{return {x*s,y*s,z*s};}
    double Size()const{return std::sqrt(x*x+y*y+z*z);}
};
enum { CIM_Linear,CIM_Constant,CIM_CurveAuto };
struct Point{FVector OutVal,LeaveTangent,ArriveTangent;int InterpMode;};
struct PointArray:std::vector<Point>{int Num()const{return int(size());}};
struct FSplineCurves{
    struct Curve{PointArray Points;} Position;
    float GetSegmentLength(int32,float,bool,const FVector&)const;
};
"""
MAIN = r"""
int main(){
    std::cout<<std::setprecision(12);
    int n;
    while(std::cin>>n){
        std::vector<FVector> points(n);
        for(auto &p:points)std::cin>>p.x>>p.y>>p.z;
        FSplineCurves curve;
        for(int i=0;i<n;i++){
            auto t=(points[std::min(n-1,i+1)]-points[std::max(0,i-1)])*(i==0||i==n-1?1.:.5);
            curve.Position.Points.push_back({points[i],t,t,CIM_CurveAuto});
        }
        std::vector<float> distances={0.f};
        for(int i=0;i+1<n;i++){
            float start=distances.back();
            for(int j=1;j<=10;j++)
                distances.push_back(start+curve.GetSegmentLength(i,j/10.f,false,{1,1,1}));
        }
        std::cout<<distances.back()<<'\n';
        for(int i=0;i<=120;i++){
            float d=distances.back()*(i/120.f);
            int hi=std::max(1,int(std::lower_bound(distances.begin(),distances.end(),d)-distances.begin()));
            int lo=hi-1, seg=lo/10;
            double t=(lo%10+(d-distances[lo])/(distances[hi]-distances[lo]))/10.;
            auto a=curve.Position.Points[seg], b=curve.Position.Points[seg+1];
            FVector p=a.OutVal*(2*t*t*t-3*t*t+1)+b.OutVal*(-2*t*t*t+3*t*t)
                 +a.LeaveTangent*(t*t*t-2*t*t+t)+b.ArriveTangent*(t*t*t-t*t);
            std::cout<<p.x<<" "<<p.y<<" "<<p.z<<'\n';
        }
    }
}
"""


def coordinates(points):
    return " ".join(str(x) for p in points for x in p)


def reference(root, temp):
    source = (root / "Engine/Source/Runtime/Engine/Private/Components/SplineComponent.cpp").read_text()
    first = source.index("float FSplineCurves::GetSegmentLength(")
    end = source.index("float USplineComponent::GetSegmentLength(", first)
    notice = "\n".join(source.splitlines()[:2])
    # The source stays in memory and is supplied to g++ via stdin.
    program = notice + "\n" + SHIM + source[first:end] + MAIN
    exe = temp / "length"
    subprocess.run(["g++","-std=c++17","-ffp-contract=off","-O1","-x","c++","-","-o",exe],
                   input=program, text=True, check=True, timeout=60)
    data = "".join(f"{len(p)} {coordinates(p)}\n" for p in [EYE,AIM])
    rows = subprocess.check_output([exe], input=data, text=True, timeout=20).splitlines()
    assert len(rows) == 244
    return [(float(rows[k]), [list(map(float,row.split())) for row in rows[k+1:k+122]]) for k in (0,122)]


def scene():
    return f"""spec 2
title 沿光而行
world meadow 30 0 -2
density 0
spawn 0 -12 0
part ship box 9F21DE -4 1 =2 2 1 0.6 0 none
spline high open cubic {coordinates(EYE)}
spline low open cubic {coordinates(AIM)}
travel ship low 2 once linear face
railshot flight 2.0166667 linear high low 62 44
timer bell 0.5
timer finish 3
on bell play ship
on bell checkpoint
on bell shot flight
on finish win
route bell finish
"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler", type=Path)
    parser.add_argument("ue_root", type=Path)
    parser.add_argument("--wasm", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="SpecForge spline ") as td:
        temp = Path(td)
        (eye_len, eyes), (aim_len, aims) = reference(args.ue_root.resolve(), temp)
        archive = temp / "spline.sfp"
        tool = args.compiler.resolve()
        report = json.loads(subprocess.check_output([tool,"cook","-",archive,"--strict"],
                                                     input=scene(), text=True, timeout=90))
        assert report["verified_win"] and report["chapters"][0]["ticks"] == 180
        reqs = [dict(cmd="replay",tick=29),dict(cmd="inspect")]
        for i in range(121):
            reqs += [dict(cmd="wait",frames=1),dict(cmd="inspect")]
        reqs += [dict(cmd="wait",frames=1),dict(cmd="inspect"),dict(cmd="retry"),dict(cmd="inspect"),
                 dict(cmd="step",frames=1,keys=["W"]),dict(cmd="inspect"),dict(cmd="quit")]
        transcript = subprocess.check_output([tool,"agent",archive],input="".join(json.dumps(r)+"\n" for r in reqs),
                                              text=True, timeout=120)
        records = [json.loads(line) for line in transcript.splitlines()]
        assert len(records) == len(reqs)+1 and all(r["ok"] for r in records)
        assert records[2]["camera"]["shot"] is None and records[2]["parts"][0]["play_tick"] is None
        samples = {}
        errors = []
        for i,r in enumerate(records[4:245:2]):
            shot = r["camera"]["shot"]
            flight = r["parts"][0]["travel"]
            assert shot["elapsed_ticks"] == i and shot["duration_ticks"] == 121
            assert shot["eye_spline"] == "high" and shot["aim_spline"] == "low"
            assert r["parts"][0]["play_tick"] == 30 and flight["spline"] == "low"
            assert abs(flight["progress"] - i/120) < 1e-6
            assert abs(shot["length_m"] - eye_len) < 0.00002 and abs(flight["length_m"] - aim_len) < 0.00002
            errors += [math.dist(r["camera"]["eye"],eyes[i]), math.dist(shot["target"],aims[i]),
                       math.dist(flight["origin"],aims[i])]
            samples[r["tick"]] = dict(eye=r["camera"]["eye"],direction=r["camera"]["direction"],
                                      fov=r["camera"]["fov_deg"],origin=flight["origin"],yaw=flight["yaw_deg"])
        assert len(samples) == 121 and max(errors) < 0.00012, max(errors)
        assert records[246]["camera"]["shot"] is None and records[246]["tick"] == 151
        assert records[248]["camera"]["eye"] == samples[30]["eye"] and records[248]["tick"] == 30
        assert records[250]["tick"] == 31 and records[250]["camera"]["shot"] is None
        assert records[250]["parts"][0]["play_tick"] == 30
        result = dict(ok=True, reference="UE FSplineCurves::GetSegmentLength + local vector/table shims",
                      eye_m=eye_len, aim_m=aim_len, comparisons=len(errors), max_m=max(errors),
                      end_tick=180, end_digest=report["chapters"][0]["digest"], retry=True, takeover=True)
        if args.wasm:
            result["wasm"] = json.loads(subprocess.check_output(
                ["node",Path(__file__).with_name("splines.mjs"),args.wasm.resolve(),archive],
                input=json.dumps(samples),text=True,timeout=120))
            assert result["wasm"]["digest"] == result["end_digest"]
        print(json.dumps(result,indent=2))


if __name__ == "__main__":
    main()
