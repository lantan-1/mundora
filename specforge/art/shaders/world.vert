layout(location=0) in vec3 a_p;
layout(location=1) in vec3 a_n;
layout(location=2) in vec2 a_uv;
layout(location=3) in vec4 a_color;
layout(location=4) in vec4 a_material;
uniform mat4 u_vp;
uniform mat4 u_light;
uniform int u_cascade;
uniform vec4 u_d[24];
out vec3 wp;
out vec3 wn;
out vec2 uv;
out vec4 albedo;
out vec4 params;
out vec4 sunpos;
void main(){
 vec3 p=a_p;
 float t=u_d[0].w;
 int kind=int(a_material.w*255.0+0.5);
 if(kind==1||kind==2||kind==6){
  float wind=0.6*sin(dot(p.xy,vec2(.37,.21))-t*1.85)+.28*cos(p.y*.61-t*3.3)+.12*sin(p.x*2.4-t*4.);
  float w=kind==1?(1.-a_uv.y)*.14:kind==2?.12:(1.-a_uv.y)*.21;
  p.xy+=vec2(.95,.3)*wind*w;
  if(kind==1){vec2 d=p.xy-u_d[10].xy;float q=max(.001,length(d));p.xy+=d/q*(1.-smoothstep(.08,.7,q))*w*1.6;}
 }
 if(kind==17){float a=sin(9.*p.x+10.*t+4.*p.z);p.x+=a*.032;p.y+=.021*cos(14.*t+p.z*7.);p.z+=.062*a;}
 if(kind==5){p.z+=.062*sin(p.y*.61+p.x*.35+t*.76)+.04*sin(p.x*.69-t*1.12);}
 wp=p;wn=a_n;uv=a_uv;albedo=a_color;params=a_material;
 sunpos=u_light*vec4(p,1.);
 #ifdef DEPTH_PASS
 gl_Position=sunpos;
 if(u_cascade==1)gl_Position.xy=sunpos.xy*u_d[13].z-u_d[13].xy;
 #else
 gl_Position=u_vp*vec4(p,1.);
 #endif
}
