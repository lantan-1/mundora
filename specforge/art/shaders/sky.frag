in vec2 uv;
out vec4 frag;
float hash21(vec2 p){
 vec3 a=fract(vec3(p.xyx)*vec3(.1031,.1030,.0973));
 a+=dot(a,a.yzx+33.33);return fract((a.x+a.y)*a.z);}
float cloudLayer(vec2 p){
 mat2 rot=mat2(1.53,1.36,-1.36,1.53);float v=.54*noise2(p);
 p=rot*p+14.2;v+=.249*noise2(p);p=rot*p+23.34;v+=.125*noise2(p);
 p=rot*p;v+=.0625*noise2(p);p=rot*p;v+=.032*noise2(p);return v;
}
void main(){
 vec2 ndc=uv*2.-1.;
 vec3 ray=normalize(u_d[2].xyz+u_d[3].xyz*(ndc.x*u_d[3].w)+u_d[4].xyz*(ndc.y*u_d[4].w));
 vec3 col=atmosphere(ray);vec3 sun=u_d[1].xyz;float time=u_d[0].w;
 float day=1.-u_d[6].w;float d=dot(ray,sun);float h=max(ray.z,0.);
 if(day<.5){
  vec2 star=ray.xy/(h+.24)*208.;float val=hash21(floor(star));
  float light=smoothstep(.9951,1.,val)*smoothstep(.45,.0+0.46,.5-length(fract(star)-.5)*.28);
  col+=vec3(.62,.88,1.)*light*smoothstep(.0,.24,h)*(1.15+.45*cos(time*1.5+val*6951.));
  float aurora=noise2(vec2(ray.x*3.+ray.y*2.+time*.035,4.7));
  float diff=abs(h-.19-.38*aurora);
  col+=vec3(.03,.47,.36)*exp(-diff*13.)*smoothstep(.02,.20,h)*(.32+.64*noise2(vec2(ray.x*46.+time*.3,ray.y*19.)));
 }
 col+=u_d[7].rgb*(smoothstep(.99939,.9996,d)*mix(3.8,14.,day)+pow(max(d,0.),1200.)*1.65);
 if(ray.z>-.035){
  vec2 proj=ray.xy/(max(ray.z,0.)+.092);vec2 p=proj*1.5+vec2(time*.017+29.,35.)+u_d[0].xy*.002;
  float v=cloudLayer(p);float f=cloudLayer(p+sun.xy*.16+.035);
  float cloud=smoothstep(.46-u_d[5].w*.1,.643,v)*smoothstep(-.03,.15,ray.z);
  vec3 base=mix(u_d[6].rgb*.68,u_d[8].rgb*1.03,.54);
  vec3 lit=u_d[7].rgb*mix(.24,1.8,day)+u_d[6].rgb*.39;
  vec3 c=mix(base,lit,sat(.53+5.1*(v-f)-.96*(v-.54)));
  c+=u_d[7].rgb*pow(max(d,0.),9.)*(.35+.82*(1.-cloud));
  col=mix(col,c,cloud*.94);
  float wisp=cloudLayer(p*vec2(1.1,3.6)+13.);
  col+=u_d[7].rgb*.16*smoothstep(.55,.78,wisp)*smoothstep(.05,.32,ray.z);
 }
 frag=vec4(packLight(col),1.);
}
