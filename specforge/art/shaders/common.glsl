uniform vec4 u_d[24];
uniform sampler2D u_noise;
float sat(float x){return clamp(x,0.,1.);}
vec3 packLight(vec3 c){c=max(c,vec3(0.));return sqrt(c/(c+vec3(2.)));}
vec3 lightFrom(vec3 x){x*=x;return 2.*x/max(vec3(.012),1.-x);}
float noise2(vec2 p){return textureLod(u_noise,(p+.5)/256.,0.).x;}
vec3 atmosphere(vec3 ray){
 float h=max(ray.z,0.);
 float facing=max(dot(ray,u_d[1].xyz),0.);
 vec3 col=mix(u_d[6].rgb,u_d[5].rgb,pow(sat(h*1.42),.54));
 col+=u_d[7].rgb*(pow(facing,6.)*.29+pow(facing,32.)*.56+pow(facing,180.)*.91)*(1.-u_d[6].w*.62);
 return col;
}
