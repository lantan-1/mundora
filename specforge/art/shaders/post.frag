in vec2 uv;
out vec4 frag;
uniform sampler2D u_image;
uniform sampler2D u_depth;
float lum(vec3 c){return dot(c,vec3(.25,.61,.14));}
float zdist(vec2 p){float z=textureLod(u_depth,p,0.).r;return .09/(1.-z*(1.-.09/640.));}
vec3 fxaa(vec2 uv,vec2 px){
 vec3 c=textureLod(u_image,uv,0.).rgb;
 vec3 nw=textureLod(u_image,uv+px*vec2(-1.,1.),0.).rgb;
 vec3 ne=textureLod(u_image,uv+px,0.).rgb;
 vec3 sw=textureLod(u_image,uv-px,0.).rgb;
 vec3 se=textureLod(u_image,uv+px*vec2(1.,-1.),0.).rgb;
 float a=lum(nw),b=lum(ne),d=lum(sw),e=lum(se),f=lum(c);
 float lo=min(f,min(min(a,b),min(d,e))),hi=max(f,max(max(a,b),max(d,e)));
 if(hi-lo<.041)return c;
 vec2 dir=vec2(d+e-a-b,a+d-b-e);
 float rcp=1./(min(abs(dir.x),abs(dir.y))+max((a+b+d+e)*.035,.008));
 dir=clamp(dir*rcp,vec2(-5.),vec2(5.))*px;
 vec3 inner=(textureLod(u_image,uv-dir*.18,0.).rgb+textureLod(u_image,uv+dir*.18,0.).rgb)*.5;
 vec3 outer=inner*.5+.25*(textureLod(u_image,uv-dir*.48,0.).rgb+textureLod(u_image,uv+dir*.48,0.).rgb);
 float g=lum(outer);return mix(c,g<lo||g>hi?inner:outer,.86);
}
vec3 tonemap(vec3 x){return clamp((x*(2.51*x+.03))/(x*(2.43*x+.59)+.14),0.,1.);}
#ifndef GL_ES
// Use the nearer depth derivative on each axis so a silhouette does not
// turn the receiver normal towards distant geometry. All lengths in metres.
vec3 viewPoint(vec2 p){
 return vec3((2.*p-1.)*vec2(u_d[3].w,u_d[4].w),1.)*zdist(p);
}
vec3 tangentAt(vec2 p,vec3 center,vec2 d){
 vec3 a=viewPoint(p+d)-center,b=center-viewPoint(p-d);
 return abs(a.z)<abs(b.z)?a:b;
}
vec3 indirect(vec3 color,vec2 p,vec2 px,float mode){
 vec3 center=viewPoint(p);
 vec3 n=cross(tangentAt(p,center,vec2(0.,px.y)),tangentAt(p,center,vec2(px.x,0.)));
 n*=inversesqrt(max(dot(n,n),1e-20));
 float radius=min(96.,0.60/(center.z*px.y*u_d[4].w));
 vec2 dir=vec2(.92388,.38268);
 float occ=0.;vec3 bounce=vec3(0.);
 for(int i=0;i<16;i++){
  float t=(float(i)+.5)/16.;
  vec2 q=p+round(dir*(2.+radius*t*t))*px;
  dir=mat2(-.737369,.675490,-.675490,-.737369)*dir;
  if(any(lessThan(q,px*.5))||any(greaterThan(q,1.-px*.5)))continue;
  vec3 ray=viewPoint(q)-center;
  float d2=dot(ray,ray);
  float weight=max(0.,(dot(n,ray)-.006)*inversesqrt(max(d2,.0001))-.035)
              *(1.-smoothstep(.045,1.44,d2));
  // Accept only a sample nearer to the camera than the receiver.
  // This bounded horizon gate prevents silhouette leaks into distant surfaces.
  weight*=smoothstep(.001,.12,center.z-zdist(q));
  occ+=weight;
  if(mode>1.5 && weight>0.){
   vec3 source=lightFrom(textureLod(u_image,q,0.).rgb);
   bounce+=min(source,vec3(1.6))*weight;
  }
 }
 float fade=1.-smoothstep(35.,90.,center.z);
 return color*(1.-fade*min(.54,occ*.125))+fade*min(bounce*.085,vec3(.24))*sqrt(clamp(color,0.,1.));
}
#endif
void main(){
 vec2 px=u_d[11].zw;
 vec3 rgb=lightFrom(fxaa(uv,px));float z=zdist(uv);
#ifndef GL_ES
 if(u_d[14].x>.5){
  if(z<90.)rgb=indirect(rgb,uv,px,u_d[14].x);
 }else
#endif
 if(z<112.){
  float radius=clamp(105./z,2.,22.);float sum=0.;
  vec2 spiral=vec2(.4,.02);
  for(int i=0;i<6;i++){
   vec2 stepv=spiral*px*radius;
   float a=z-zdist(uv+stepv);float b=z-zdist(uv-stepv);
   float r=.24+z*.024;
   float occ=smoothstep(.003,.084,(a+b)*.5)*(1.-smoothstep(r*.3,r,max(abs(a),abs(b))));
   sum+=occ;spiral=mat2(-.809,.588,-.588,-.809)*spiral*1.18;
  }
  rgb*=1.-sum*.066;
 }
 vec3 blur=lightFrom(textureLod(u_image,uv,3.).rgb)*.44+lightFrom(textureLod(u_image,uv,4.5).rgb)*.34+lightFrom(textureLod(u_image,uv,6.).rgb)*.22;
 rgb+=max(vec3(0.),blur-vec3(.36))*.18+blur*.023;
 vec2 p=(uv-.5)*vec2(1.25,1.);float q=dot(p,p);
 rgb*=1.-.33*q;rgb*=u_d[2].w;
 rgb=tonemap(rgb);
 float l=lum(rgb);rgb=mix(vec3(l),rgb,1.13);
 rgb=pow(max(rgb,vec3(.0)),vec3(.463));
 rgb+=vec3(.006,.012,.024)*(1.-l);
 rgb=mix(rgb,vec3(.93,.12,.045),u_d[10].w*smoothstep(.025,.52,q)*.78);
 rgb+=(textureLod(u_noise,gl_FragCoord.xy/256.,0.).x-.5)*.009;
 frag=vec4(rgb,1.);
}
