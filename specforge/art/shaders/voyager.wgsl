// WGSL implementation of the five Voyager passes. The mesh and Frame
// layout are shared with the original GLSL renderer and the browser.
struct Frame {
    camera: mat4x4f,
    light: mat4x4f,
    d: array<vec4f,24>,
}
@group(0) @binding(0) var<uniform> u: Frame;
@group(0) @binding(1) var grain_map: texture_2d<f32>;
@group(0) @binding(2) var repeat_sampler: sampler;
@group(0) @binding(3) var shadow_map: texture_depth_2d;
@group(0) @binding(4) var shadow_sampler: sampler_comparison;
@group(0) @binding(5) var surfaces: texture_2d_array<f32>;
@group(0) @binding(6) var scene: texture_2d<f32>;
@group(0) @binding(7) var clamp_sampler: sampler;
@group(0) @binding(8) var zbuffer: texture_depth_2d;
@group(0) @binding(9) var glyphs: texture_2d<f32>;

fn pack_light(c:vec3f) -> vec3f {
    let x=max(c,vec3f(0));
    return sqrt(x/(x+2.0));
}
fn unpack_light(c:vec3f) -> vec3f {
    let x=c*c;
    return 2.0*x/max(vec3f(0.012),1.0-x);
}
fn noise(p:vec2f) -> f32 {
    return textureSampleLevel(grain_map,repeat_sampler,(p+0.5)/256.0,0.0).x;
}
fn atmosphere(ray:vec3f) -> vec3f {
    let high=max(0.0,ray.z);
    let sun=max(0.0,dot(ray,u.d[1].xyz));
    let glow=0.29*pow(sun,6.0)+0.56*pow(sun,32.0)+0.91*pow(sun,180.0);
    return mix(u.d[6].rgb,u.d[5].rgb,pow(saturate(high*1.42),0.54))+
        u.d[7].rgb*glow*(1.0-0.62*u.d[6].w);
}
struct Vertex {
    @location(0) p:vec3f, @location(1) n:vec3f, @location(2) uv:vec2f,
    @location(3) color:vec4f, @location(4) material:vec4f,
}
struct Fragment {
    @builtin(position) clip:vec4f, @location(0) p:vec3f, @location(1) n:vec3f,
    @location(2) uv:vec2f, @location(3) color:vec4f, @location(4) material:vec4f,
    @location(5) sunpos:vec4f,
}
fn animate(a:Vertex) -> vec3f {
    var p=a.p;
    let t=u.d[0].w;
    let kind=i32(a.material.w*255.0+0.5);
    if kind==1 || kind==2 || kind==6 {
        let wind=0.6*sin(dot(p.xy,vec2f(0.37,0.21))-t*1.85)+
                 0.28*cos(p.y*0.61-t*3.3)+0.12*sin(p.x*2.4-t*4.0);
        let w=select(select((1.0-a.uv.y)*0.21,0.12,kind==2),(1.0-a.uv.y)*0.14,kind==1);
        p+=vec3f(0.95,0.3,0.0)*wind*w;
        if kind==1 {
            let delta=p.xy-u.d[10].xy;
            let q=max(0.001,length(delta));
            p+=vec3f(delta/q*(1.0-smoothstep(0.08,0.7,q))*w*1.6,0.0);
        }
    }
    if kind==17 {
        let wave=sin(9.0*p.x+10.0*t+4.0*p.z);
        p+=vec3f(wave*0.032,0.021*cos(14.0*t+p.z*7.0),0.062*wave);
    }
    if kind==5 {p.z+=0.062*sin(p.y*0.61+p.x*0.35+t*0.76)+0.04*sin(p.x*0.69-t*1.12);}
    return p;
}
// The source matrices map depth into [-w,w]. Vulkan clips to [0,w].
fn clip_space(p:vec4f)->vec4f {return vec4f(p.xy,0.5*(p.z+p.w),p.w);}
@vertex fn vs_shadow(a:Vertex,@builtin(instance_index) tile:u32)->@builtin(position) vec4f {
    let p=u.light*vec4f(animate(a),1.0);
    let xy=select(p.xy,p.xy*u.d[13].z-u.d[13].xy,tile==1u);
    return clip_space(vec4f(xy,p.zw));
}
@vertex fn vs_world(a:Vertex)->Fragment {
    let p=animate(a);
    return Fragment(clip_space(u.camera*vec4f(p,1.0)),p,a.n,a.uv,a.color,a.material,u.light*vec4f(p,1.0));
}
struct Quad {
    @builtin(position) clip:vec4f, @location(0) uv:vec2f,
}
@vertex fn vs_full(@builtin(vertex_index) id:u32)->Quad {
    let uv=vec2f(f32((id<<1u)&2u),f32(id&2u));
    return Quad(vec4f(uv*vec2f(2,-2)+vec2f(-1,1),0.0,1.0),uv);
}
fn hash21(p:vec2f)->f32 {
    var a=fract(p.xyx*vec3f(0.1031,0.1030,0.0973));
    a+=vec3f(dot(a,a.yzx+33.33));
    return fract((a.x+a.y)*a.z);
}
fn cloud_layer(input:vec2f)->f32 {
    let rot=mat2x2f(1.53,1.36,-1.36,1.53);
    var p=input;
    var result=0.54*noise(p);
    p=rot*p+14.2;result+=0.249*noise(p);
    p=rot*p+23.34;result+=0.125*noise(p);
    p=rot*p;result+=0.0625*noise(p);
    return result+0.032*noise(rot*p);
}
@fragment fn fs_sky(q:Quad)->@location(0) vec4f {
    let ndc=q.uv*vec2f(2,-2)+vec2f(-1,1);
    let ray=normalize(u.d[2].xyz+u.d[3].xyz*(ndc.x*u.d[3].w)+u.d[4].xyz*(ndc.y*u.d[4].w));
    var col=atmosphere(ray);
    let sun=u.d[1].xyz;
    let t=u.d[0].w;
    let day=1.0-u.d[6].w;
    let d=dot(ray,sun);
    let h=max(ray.z,0.0);
    if day<0.5 {
        let star=ray.xy/(h+0.24)*208.0;
        let v=hash21(floor(star));
        let light=smoothstep(0.9951,1.0,v)*smoothstep(0.45,0.46,0.5-length(fract(star)-0.5)*0.28);
        col+=vec3f(0.62,0.88,1.0)*light*smoothstep(0.0,0.24,h)*(1.15+0.45*cos(t*1.5+v*6951.0));
        let veil=noise(vec2f(ray.x*3.0+ray.y*2.0+t*0.035,4.7));
        let diff=abs(h-0.19-0.38*veil);
        col+=vec3f(0.03,0.47,0.36)*exp(-diff*13.0)*smoothstep(0.02,0.20,h)*
              (0.32+0.64*noise(vec2f(ray.x*46.0+t*0.3,ray.y*19.0)));
    }
    col+=u.d[7].rgb*(smoothstep(0.99939,0.9996,d)*mix(3.8,14.0,day)+pow(max(d,0.0),1200.0)*1.65);
    if ray.z > -0.035 {
        let proj=ray.xy/(h+0.092);
        let p=proj*1.5+vec2f(t*0.017+29.0,35.0)+u.d[0].xy*0.002;
        let v=cloud_layer(p);
        let f=cloud_layer(p+sun.xy*0.16+0.035);
        let cloud=smoothstep(0.46-u.d[5].w*0.1,0.643,v)*smoothstep(-0.03,0.15,ray.z);
        let base=mix(u.d[6].rgb*0.68,u.d[8].rgb*1.03,0.54);
        let lit=u.d[7].rgb*mix(0.24,1.8,day)+u.d[6].rgb*0.39;
        var c=mix(base,lit,saturate(0.53+5.1*(v-f)-0.96*(v-0.54)));
        c+=u.d[7].rgb*pow(max(d,0.0),9.0)*(0.35+0.82*(1.0-cloud));
        col=mix(col,c,cloud*0.94);
        let wisp=cloud_layer(p*vec2f(1.1,3.6)+13.0);
        col+=u.d[7].rgb*0.16*smoothstep(0.55,0.78,wisp)*smoothstep(0.05,0.32,ray.z);
    }
    return vec4f(pack_light(col),1.0);
}

fn shadow_tap(uv:vec2f,z:f32)->f32 {
    return textureSampleCompareLevel(shadow_map,shadow_sampler,uv,z);
}
fn cascade_pcf(xy:vec2f,z:f32,tile:f32)->f32 {
    let local=clamp(xy*vec2f(0.5,-0.5)+0.5,vec2f(0.001),vec2f(0.999));
    let uv=vec2f((local.x+tile)*0.5,local.y);
    let a=vec2f(0.46,-0.34)/2048.0;
    let b=vec2f(-0.17,-0.92)/2048.0;
    return shadow_tap(uv,z)*0.25+0.1875*(shadow_tap(uv+a,z)+shadow_tap(uv-a,z)
              +shadow_tap(uv+b,z)+shadow_tap(uv-b,z));
}
fn visibility(sunpos:vec4f,n:vec3f,l:vec3f,depth:f32)->f32 {
    let edge=max(abs(sunpos.x),abs(sunpos.y));
    if edge>=1.0 || abs(sunpos.z)>1.0 {return 1.0;}
    let z=sunpos.z*0.5+0.5;
    let bias=0.00024+0.00085*(1.0-max(0.0,dot(n,l)));
    let near_xy=sunpos.xy*u.d[13].z-u.d[13].xy;
    let blend=max(smoothstep(9.0,12.0,depth),smoothstep(0.84,0.98,max(abs(near_xy.x),abs(near_xy.y))));
    var k=0.0;
    if blend<1.0 {k=cascade_pcf(near_xy,z-bias/3.0,1.0);}
    if blend>0.0 {k=mix(k,cascade_pcf(sunpos.xy,z-bias,0.0),blend);}
    return mix(k,1.0,smoothstep(0.84,1.0,edge));
}
fn shading(base:vec3f,n:vec3f,l:vec3f,eye:vec3f,energy:vec3f,rough:f32,metal:f32)->vec3f {
    let h=normalize(l+eye);
    let nv=max(0.0,dot(n,eye));let nl=max(0.0,dot(n,l));
    let nh=max(0.0,dot(n,h));let vh=max(0.0,dot(eye,h));
    let a=max(0.047,rough*rough);let a2=a*a;
    let f=(nh*a2-nh)*nh+1.0;
    let distribution=a2/(3.14159*f*f+0.00001);
    let k=(rough+1.0)*(rough+1.0)*0.125;
    let geom=0.25/max(0.001,(nv*(1.0-k)+k)*(nl*(1.0-k)+k));
    let f0=mix(vec3f(0.04),base,metal);
    let fresnel=f0+(1.0-f0)*pow(1.0-min(1.0,vh),5.0);
    return (base*(1.0-metal)*(1.0-fresnel)+distribution*geom*fresnel*1.6)*nl*energy;
}
// Four analytic irradiance probes provide low-frequency bounce. This is a
// bounded approximation and remains clearly below a full Lumen solution.
fn probe_irradiance(p:vec3f,n:vec3f)->vec3f {
    let q=array<vec3f,4>(vec3f(0.0,0.0,0.35),vec3f(2.5,5.0,2.8),vec3f(-5.0,-6.0,1.4),vec3f(7.0,-2.0,3.2));
    let c=array<vec3f,4>(u.d[8].rgb*vec3f(0.82,0.93,1.08),u.d[7].rgb*vec3f(0.26,0.34,0.46),u.d[6].rgb*vec3f(0.18,0.34,0.52),u.d[8].rgb*vec3f(1.14,0.92,0.72));
    var sum=vec3f(0.0);var total=0.0;
    for(var i=0u;i<4u;i=i+1u){
        let d=q[i]-p;var w=1.0/(1.0+dot(d,d)*0.018);
        w*=0.28+0.72*max(0.0,dot(n,normalize(d)));
        sum+=c[i]*w;total+=w;
    }
    return sum/max(total,0.001);
}
fn water_pixel(p:vec2f,t:f32,eye:vec3f,l:vec3f,depth:f32)->vec4f {
    let n1=textureSampleLevel(grain_map,repeat_sampler,(p*2.8+vec2f(t*0.7,t*0.15))/256.0,0.0).yz-0.5;
    let n2=textureSampleLevel(grain_map,repeat_sampler,(p*9.0-vec2f(t*0.82,t*0.63))/256.0,0.0).yz-0.5;
    let n=normalize(vec3f(n1*0.158+n2*0.087+vec2f(cos(p.x*0.58+t),cos(p.y*0.76-t))*0.035,1.0));
    let reflected=reflect(-eye,n);
    let fr=0.16+0.72*pow(1.0-saturate(dot(n,eye)),3.0);
    var water=mix(u.d[9].rgb*(0.84+0.16*noise(p*0.8)),atmosphere(reflected),fr);
    water+=u.d[7].rgb*pow(saturate(dot(reflected,l)),280.0)*3.1;
    let foam=smoothstep(0.8,0.96,noise(p*vec2f(1.3,13.0)+n2*0.2+vec2f(t,t*0.5)));
    water+=u.d[6].rgb*0.32*foam;
    let fog=1.0-exp(-depth*u.d[1].w*0.8);
    return vec4f(pack_light(mix(water,u.d[12].rgb,fog)),1.0);
}
@fragment fn fs_world(a:Fragment)->@location(0) vec4f {
    var n=normalize(a.n);
    let t=u.d[0].w;
    let l=u.d[1].xyz;
    let delta=u.d[0].xyz-a.p;
    let depth=length(delta);
    let eye=delta/max(depth,0.001);
    let kind=i32(a.material.w*255.0+0.5);
    var base=a.color.rgb;
    var rough=a.material.x;
    var metal=a.material.y;
    let emission=a.material.z*8.0;
    let ao=a.color.w;
    let dx=dpdx(a.uv);
    let dy=dpdy(a.uv);
    let footprint=max(length(dpdx(a.p)),length(dpdy(a.p)));
    if kind>=32 {
        let image=textureSampleGrad(surfaces,repeat_sampler,a.uv,kind-32,dx,dy);
        if image.a<0.35 {discard;}
        base*=image.rgb;
    }
    if kind==5 {return water_pixel(a.p.xy,t,eye,l,depth);}
    if kind==3 || kind==4 || kind==7 || kind==13 || kind==14 || kind==15 {
        var q=a.p.xy+a.p.z*vec2f(0.76,0.48);
        if abs(n.z)<0.65 {q=vec2f(select(a.p.x,a.p.y,abs(n.x)>abs(n.y)),a.p.z);}
        let grain=(noise(q*85.0)-0.5)*(1.0-smoothstep(0.01,0.09,footprint));
        let pat=noise(q*3.8)-0.5;
        let large=noise(q*0.53)-0.5;
        let detail=textureSampleLevel(grain_map,repeat_sampler,q*0.055,0.0).yz-0.5;
        if kind==4 || kind==7 {
            base*=1.0+0.14*grain+0.09*pat+0.10*large;
            n=normalize(n+vec3f(detail*0.087,0.0));
            if kind==4 {
                let path=1.0-smoothstep(0.52,1.19,a.uv.x);
                var c=q*vec2f(1.43,1.77);
                c.y+=0.047*sin(c.x*0.7)+large*0.034;
                c.x+=fract(floor(c.y)*0.5);
                let tile=0.5-abs(fract(c)-0.5);
                let line=1.0-smoothstep(0.008,0.037,min(tile.x,tile.y)+0.023*pat);
                let stone=smoothstep(0.29,0.72,noise(floor(c)*0.64+31.0))*path;
                base*=1.0+stone*(0.074-0.28*line+0.21*(noise(floor(c))-0.5));
                n=normalize(n+vec3f(stone*line*(fract(c)-0.5)*0.23,0.0));
                if a.uv.y>0.5 && a.uv.y<1.5 {
                    let ripple=sin(24.0*q.x+9.0*q.y+noise(q*0.4)*5.0);
                    base*=1.0+ripple*0.054*(1.0-path*0.84);
                    n=normalize(n+vec3f(0.075*ripple,0.026*ripple,0.0));
                } else if a.uv.y>1.5 {
                    base+=vec3f(smoothstep(0.982,0.999,noise(q*144.0))*(1.0-path)*0.41);
                    rough=0.77;
                }
            }
            let wet=1.0-smoothstep(0.02,0.54,a.p.z-u.d[8].w);
            base*=mix(1.0,0.72,wet);
            if kind==7 {base*=1.0+0.09*pat;rough=0.89;}
        } else if kind==13 {
            base*=0.95+0.18*noise(q*vec2f(26.0,2.2))+0.1*large;
        } else {
            var coords=q*vec2f(1.7,2.4);
            coords.x+=fract(floor(coords.y)*0.5);
            let tile=abs(fract(coords)-0.5);
            let seam=smoothstep(0.458,0.494,max(tile.x,tile.y));
            base*=1.0+0.13*large+0.15*pat+0.105*grain;
            if kind==15 {base*=(1.0-seam*0.27)*(0.92+noise(floor(coords))*0.16);}
            if kind==14 {base*=(1.0-seam*0.32)*(0.91+noise(floor(coords))*0.18);}
            n=normalize(n+vec3f(detail*0.09,grain*0.082));
            if kind==3 {
                base=mix(base,base*vec3f(0.77,0.91,0.61),saturate((large+pat*0.5)*5.0)*smoothstep(0.3,0.85,n.z)*u.d[12].w);
            }
        }
    }
    let material_study=u.d[15].x;
    if material_study>0.5 && kind!=5 && kind!=1 && kind!=2 && kind!=6 {
        if material_study<1.5 {rough=0.12;}
        else if material_study<2.5 {rough=0.82;}
        else if material_study<3.5 {metal=0.05;}
        else {metal=0.88;}
    }
    let foliage=kind==1 || kind==2 || kind==6;
    if foliage {
        if dot(n,eye)<0.0 {n=-n;}
        if kind!=6 {n=normalize(n+vec3f(0,0,select(0.65,1.9,kind==1)));}
    }
    base=pow(max(base,vec3f(0.002)),vec3f(2.15));
    let shadow=visibility(a.sunpos,n,l,dot(-delta,u.d[2].xyz));
    let amb=mix(u.d[8].rgb*vec3f(0.55,0.48,0.39),u.d[8].rgb*1.24,n.z*0.5+0.5);
    var col=shading(base,n,l,eye,u.d[7].rgb*u.d[7].w*shadow,rough,metal);
    col+=amb*base*(1.0-metal*0.75)*ao;
    let probe=probe_irradiance(a.p,n);
    col+=probe*base*(0.035+0.045*max(n.z,0.0))*(1.0-metal*0.70)*ao;
    // Low-height diffuse bounce approximates a local GI probe without changing
    // the material contract or requiring a second lighting pass.
    let bounce=exp(-max(a.p.z,0.0)*2.4)*max(n.z,0.0);
    col+=u.d[8].rgb*base*(0.10+0.08*bounce)*(1.0-metal*0.65)*ao;
    col+=mix(vec3f(0.045),base,metal)*atmosphere(reflect(-eye,n))*mix(0.55,0.08,rough)*ao;
    let fres=pow(1.0-saturate(dot(n,eye)),3.0);
    col+=u.d[7].rgb*(0.07+0.14*metal)*fres*max(0.0,dot(n,l)+0.16)*shadow;
    if foliage {
        let back=pow(max(0.0,dot(-eye,l)),3.5);
        col+=base*(0.14+back*0.75)*u.d[7].rgb*shadow;
    }
    if kind==4 || kind==7 {
        let dist=a.p.xy-u.d[10].xy;
        col*=1.0-0.47*exp(-dot(dist,dist)*2.7)*saturate(1.0-abs(a.p.z-u.d[10].z));
    }
    for(var i=0;i<4;i++){
        let q=u.d[16+i];
        let light=q.xyz-a.p;
        let d=length(light);
        if q.w>0.0 && d<q.w {
            let fall=1.0-d/q.w;
            let energy=u.d[20+i].rgb*u.d[20+i].w*(fall*fall/(1.0+d*d*0.43));
            col+=shading(base,n,light/max(d,0.001),eye,energy,rough,metal);
        }
    }
    if kind==10 {
        let fold=0.5+0.5*cos(a.uv.x*21.0+a.uv.y*4.0);
        let weave=0.5+0.5*sin(a.uv.y*440.0+sin(a.uv.x*91.0));
        col+=base*(0.072+0.098*fold+0.013*weave)+vec3f(0.18,0.064,0.017)*fres;
    }
    col+=base*emission*2.0;
    let f=depth*u.d[1].w*(0.61+0.38*exp(-max(0.0,a.p.z)*0.16));
    let fog=1.0-exp(-max(0.0,f-0.055));
    let mist=mix(u.d[12].rgb,atmosphere(-eye),0.38)+u.d[7].rgb*0.25*pow(max(dot(-eye,l),0.0),8.0);
    return vec4f(pack_light(mix(col,mist,fog)),1.0);
}

fn sample_scene(p:vec2f,level:f32)->vec3f {
    return textureSampleLevel(scene,clamp_sampler,p,level).rgb;
}
@fragment fn fs_down(q:Quad)->@location(0) vec4f {
    return vec4f(sample_scene(q.uv,0.0),1.0);
}
fn luma(c:vec3f)->f32 {return dot(c,vec3f(0.25,0.61,0.14));}
fn zdist(uv:vec2f)->f32 {
    let size=vec2i(textureDimensions(zbuffer));
    let point=clamp(vec2i(uv*vec2f(size)),vec2i(0),size-vec2i(1));
    let z=textureLoad(zbuffer,point,0);
    return 0.09/(1.0-z*(1.0-0.09/640.0));
}
fn fxaa(uv:vec2f,px:vec2f)->vec3f {
    let c=sample_scene(uv,0.0);
    let a=luma(sample_scene(uv+px*vec2f(-1,1),0.0));
    let b=luma(sample_scene(uv+px,0.0));
    let d=luma(sample_scene(uv-px,0.0));
    let e=luma(sample_scene(uv+px*vec2f(1,-1),0.0));
    let f=luma(c);
    let lo=min(f,min(min(a,b),min(d,e)));
    let hi=max(f,max(max(a,b),max(d,e)));
    if hi-lo<0.041 {return c;}
    var dir=vec2f(d+e-a-b,a+d-b-e);
    let rcp=1.0/(min(abs(dir.x),abs(dir.y))+max((a+b+d+e)*0.035,0.008));
    dir=clamp(dir*rcp,vec2f(-5),vec2f(5))*px;
    let inner=(sample_scene(uv-dir*0.18,0.0)+sample_scene(uv+dir*0.18,0.0))*0.5;
    let outer=inner*0.5+0.25*(sample_scene(uv-dir*0.48,0.0)+sample_scene(uv+dir*0.48,0.0));
    let g=luma(outer);
    return mix(c,select(outer,inner,g<lo || g>hi),0.86);
}
// Match native GLSL. Screen Y is reversed, including the sampling spiral.
fn view_point(p:vec2f)->vec3f {
    return vec3f((2.0*p-1.0)*vec2f(u.d[3].w,u.d[4].w),1.0)*zdist(p);
}
fn tangent_at(p:vec2f,center:vec3f,d:vec2f)->vec3f {
    let a=view_point(p+d)-center;
    let b=center-view_point(p-d);
    return select(b,a,abs(a.z)<abs(b.z));
}
fn indirect(color:vec3f,p:vec2f,px:vec2f,mode:f32)->vec3f {
    let center=view_point(p);
    var n=cross(tangent_at(p,center,vec2f(0,px.y)),tangent_at(p,center,vec2f(px.x,0)));
    n*=inverseSqrt(max(dot(n,n),1e-20));
    let radius=min(96.0,0.60/(center.z*px.y*u.d[4].w));
    var dir=vec2f(0.92388,-0.38268);
    var occ=0.0;
    var bounce=vec3f(0.0);
    for(var i=0;i<16;i++){
        let t=(f32(i)+0.5)/16.0;
        let q=p+round(dir*(2.0+radius*t*t))*px;
        dir=mat2x2f(-0.737369,-0.675490,0.675490,-0.737369)*dir;
        if any(q<px*0.5)||any(q>1.0-px*0.5){continue;}
        let ray=view_point(q)-center;
        let d2=dot(ray,ray);
        var weight=max(0.0,(dot(n,ray)-0.006)*inverseSqrt(max(d2,0.0001))-0.035)
                  *(1.0-smoothstep(0.045,1.44,d2));
        // Reject samples farther than the receiver to avoid silhouette leaks.
        weight*=smoothstep(0.001,0.12,center.z-zdist(q));
        occ+=weight;
        if mode>1.5 && weight>0.0 {
            let source=unpack_light(sample_scene(q,0.0));
            bounce+=min(source,vec3f(1.6))*weight;
        }
    }
    let fade=1.0-smoothstep(35.0,90.0,center.z);
    return color*(1.0-fade*min(0.54,occ*0.125))+fade*min(bounce*0.085,vec3f(0.24))*sqrt(saturate(color));
}
@fragment fn fs_post(q:Quad)->@location(0) vec4f {
    let px=u.d[11].zw;
    let uv=q.uv;
    var rgb=unpack_light(fxaa(uv,px));
    let z=zdist(uv);
    if u.d[14].x>0.5 {
        if z<90.0 {rgb=indirect(rgb,uv,px,u.d[14].x);}
    } else if z<112.0 {
        let radius=clamp(105.0/z,2.0,22.0);
        var sum=0.0;
        var spiral=vec2f(0.4,0.02);
        for(var i=0;i<6;i++){
            let delta=spiral*px*radius;
            let a=z-zdist(uv+delta);
            let b=z-zdist(uv-delta);
            let r=0.24+z*0.024;
            sum+=smoothstep(0.003,0.084,(a+b)*0.5)*(1.0-smoothstep(r*0.3,r,max(abs(a),abs(b))));
            spiral=mat2x2f(-0.809,0.588,-0.588,-0.809)*spiral*1.18;
        }
        rgb*=1.0-sum*0.066;
    }
    let blur=unpack_light(sample_scene(uv,3.0))*0.44+unpack_light(sample_scene(uv,4.5))*0.34+
             unpack_light(sample_scene(uv,6.0))*0.22;
    rgb+=max(vec3f(0.0),blur-0.36)*0.18+blur*0.023;
    let p=(uv-0.5)*vec2f(1.25,1.0);
    let r2=dot(p,p);
    rgb*=(1.0-0.33*r2)*u.d[2].w;
    rgb=saturate((rgb*(2.51*rgb+0.03))/(rgb*(2.43*rgb+0.59)+0.14));
    let y=luma(rgb);
    rgb=mix(vec3f(y),rgb,1.13);
    rgb=pow(max(rgb,vec3f(0.0)),vec3f(0.463));
    rgb+=vec3f(0.006,0.012,0.024)*(1.0-y);
    rgb=mix(rgb,vec3f(0.93,0.12,0.045),u.d[10].w*smoothstep(0.025,0.52,r2)*0.78);
    rgb+=vec3f((noise(q.clip.xy-0.5)-0.5)*0.009);
    return vec4f(rgb,1.0);
}
struct Overlay {
    @builtin(position) clip:vec4f, @location(0) uv:vec2f, @location(1) color:vec4f,
}
@vertex fn vs_ui(@location(0) p:vec2f,@location(1) uv:vec2f,@location(2) color:vec4f)->Overlay {
    return Overlay(vec4f(p.x/800.0-1.0,1.0-p.y/450.0,0,1),uv,color);
}
@fragment fn fs_ui(q:Overlay)->@location(0) vec4f {
    let alpha=textureSample(glyphs,clamp_sampler,q.uv).r;
    return vec4f(q.color.rgb,q.color.a*select(alpha,1.0,q.uv.x<0.0));
}
