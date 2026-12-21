in vec3 wp;
in vec3 wn;
in vec2 uv;
in vec4 albedo;
in vec4 params;
in vec4 sunpos;
uniform highp sampler2DShadow u_shadow;
uniform highp sampler2DArray u_textures;
out vec4 frag;
float cascadePCF(vec2 xy,float z,float tile,float width){
 // Keep all five comparison taps inside their own tile.
 vec2 uv=clamp(xy*.5+.5,vec2(.001),vec2(.999));
 uv.x=(uv.x+tile)*width;
 vec2 a=vec2(.92*width,.34)/2048.,b=vec2(-.34*width,.92)/2048.;
 return texture(u_shadow,vec3(uv,z))*.25+.1875*(
  texture(u_shadow,vec3(uv+a,z))+texture(u_shadow,vec3(uv-a,z))+
  texture(u_shadow,vec3(uv+b,z))+texture(u_shadow,vec3(uv-b,z)));
}
float shadows(vec3 n,vec3 l){
 vec2 farXY=sunpos.xy;
 float edge=max(abs(farXY.x),abs(farXY.y));
 if(edge>=1.||abs(sunpos.z)>1.)return 1.;
 float bias=.00024+.00085*(1.-max(0.,dot(n,l)));
 float z=sunpos.z*.5+.5;
 // The WebGL player retains its square single-map target.
 float width=2048./float(textureSize(u_shadow,0).x);
 vec2 nearXY=farXY*u_d[13].z-u_d[13].xy;
 float depth=dot(wp-u_d[0].xyz,u_d[2].xyz);
 float blend=max(smoothstep(9.,12.,depth),smoothstep(.84,.98,max(abs(nearXY.x),abs(nearXY.y))));
 if(width==1.)blend=1.;
 float k=0.;
 if(blend<1.)k=cascadePCF(nearXY,z-bias/3.,1.,width);
 if(blend>0.)k=mix(k,cascadePCF(farXY,z-bias,0.,width),blend);
 return mix(k,1.,smoothstep(.84,1.,edge));
}
float value(vec2 p){return texture(u_noise,(p+.5)/256.).x;}
vec3 shading(vec3 base,vec3 n,vec3 l,vec3 eye,vec3 energy,float rough,float metal){
 vec3 h=normalize(l+eye);
 float nv=max(0.,dot(n,eye)),nl=max(0.,dot(n,l)),nh=max(0.,dot(n,h)),vh=max(0.,dot(eye,h));
 float a=max(.047,rough*rough);float a2=a*a;
 float f=(nh*a2-nh)*nh+1.;
 float D=a2/(3.14159*f*f+.00001);
 float k=(rough+1.)*(rough+1.)*.125;
 float G=.25/max(.001,(nv*(1.-k)+k)*(nl*(1.-k)+k));
 vec3 f0=mix(vec3(.04),base,metal);
 vec3 F=f0+(1.-f0)*pow(1.-min(1.,vh),5.);
 return (base*(1.-metal)*(1.-F)+D*G*F*1.6)*nl*energy;
}
// Four analytic irradiance probes add stable, low-frequency bounce without
// pretending to be Lumen. Their locations cover the yard, service bay and car
// height. Screen-space contact/bounce remains the higher-frequency term.
vec3 probeIrradiance(vec3 p,vec3 n){
 vec3 q[4]=vec3[4](vec3(0.,0.,.35),vec3(2.5,5.,2.8),vec3(-5.,-6.,1.4),vec3(7.,-2.,3.2));
 vec3 c[4]=vec3[4](u_d[8].rgb*vec3(.82,.93,1.08),u_d[7].rgb*vec3(.26,.34,.46),u_d[6].rgb*vec3(.18,.34,.52),u_d[8].rgb*vec3(1.14,.92,.72));
 vec3 sum=vec3(0.);float total=0.;
 for(int i=0;i<4;i++){
  vec3 d=q[i]-p;float w=1./(1.+dot(d,d)*.018);
  w*=.28+.72*max(0.,dot(n,normalize(d)));
  sum+=c[i]*w;total+=w;
 }
 return sum/max(total,.001);
}
void main(){
 vec3 n=normalize(wn);float t=u_d[0].w;
 vec3 l=u_d[1].xyz;vec3 delta=u_d[0].xyz-wp;float depth=length(delta);vec3 eye=delta/max(depth,.001);
 int kind=int(params.w*255.+.5);
 vec3 base=albedo.rgb;float rough=params.x,metal=params.y,emission=params.z*8.;
 float ao=albedo.w;
 if(kind>=32){vec4 image=texture(u_textures,vec3(uv,float(kind-32)));if(image.a<.35)discard;base*=image.rgb;}
 float wet=0.;
 if(kind==3||kind==4||kind==7||kind==13||kind==14||kind==15){
  vec2 q=wp.xy+wp.z*vec2(.76,.48);if(abs(n.z)<.65){q=vec2(abs(n.x)>abs(n.y)?wp.y:wp.x,wp.z);}
  float grain=value(q*85.)-.5;float pat=value(q*3.8)-.5;float macro=value(q*.53)-.5;
  vec2 detail=texture(u_noise,q*.055).yz-.5;
  if(kind==4||kind==7){
   base*=1.+.14*grain+.09*pat+.10*macro;
   n=normalize(n+vec3(detail*.087,0.));
   if(kind==4){
    float path=1.-smoothstep(.52,1.19,uv.x);
    vec2 c=q*vec2(1.43,1.77);c.y+=.047*sin(c.x*.7)+macro*.034;c.x+=mod(floor(c.y),2.)*.5;
    vec2 tile=.5-abs(fract(c)-.5);float edge=min(tile.x,tile.y);
    float line=1.-smoothstep(.008,.037,edge+.023*pat);
    float stone=smoothstep(.29,.72,value(floor(c)*.64+31.))*path;
    base*=1.+stone*(.074-.28*line+.21*(value(floor(c))-.5));
    n.xy+=stone*line*(fract(c)-.5)*.23;n=normalize(n);
    if(uv.y>.5&&uv.y<1.5){
     float ripple=sin(24.*q.x+9.*q.y+value(q*.4)*5.);base*=1.+ripple*.054*(1.-path*.84);
     n=normalize(n+vec3(.075*ripple,.026*ripple,0.));
    }else if(uv.y>1.5){
     float snow=1.-path;float spark=smoothstep(.982,.999,value(q*144.));
     base+=spark*snow*.41;rough=.77;
    }
   }
   float tide=wp.z-u_d[8].w;wet=1.-smoothstep(.02,.54,tide);base*=mix(1.,.72,wet);
   if(kind==7){base*=1.+.09*pat;rough=.89;}
  }else if(kind==13){
   base*=.95+.18*value(q*vec2(26.,2.2))+.1*macro;
  }else{
   float rock=.13*macro+.15*pat+.105*grain;vec2 coords=q*vec2(1.7,2.4);
   coords.x+=.5*mod(floor(coords.y),2.);vec2 tile=abs(fract(coords)-.5);
   float seam=smoothstep(.458,.494,max(tile.x,tile.y));
   base*=1.+rock;
   if(kind==15){base*=1.-seam*.27;base*=.92+value(floor(coords))*.16;}
   if(kind==14){base*=1.-seam*.32;base*=.91+value(floor(coords))*.18;}
   n=normalize(n+vec3(detail*.09,grain*.082));
   if(kind==3){base=mix(base,base*vec3(.77,.91,.61),sat((macro+pat*.5)*5.)*smoothstep(.3,.85,n.z)*u_d[12].w);}
  }
 }
 if(kind==1||kind==2||kind==6){
  if(dot(n,eye)<0.)n=-n;
  if(kind!=6)n=normalize(n+vec3(0.,0.,kind==1?1.9:.65));
 }
 if(kind==5){
  vec2 w=wp.xy;vec2 n1=texture(u_noise,(w*2.8+vec2(t*.7,t*.15))/256.).yz-.5;
  vec2 n2=texture(u_noise,(w*9.-vec2(t*.82,t*.63))/256.).yz-.5;
  n=normalize(vec3(n1*.158+n2*.087+vec2(cos(w.x*.58+t),cos(w.y*.76-t))*.035,1.));
  vec3 reflected=reflect(-eye,n);float fr=.16+.72*pow(1.-sat(dot(n,eye)),3.);
  vec3 water=mix(u_d[9].rgb*(.84+.16*value(w*.8)),atmosphere(reflected),fr);
  water+=u_d[7].rgb*pow(sat(dot(reflected,l)),280.)*3.1;
  float foam=smoothstep(.8,.96,value(w*vec2(1.3,13.)+n2*.2+vec2(t,t*.5)));
  water+=u_d[6].rgb*.32*foam;
  float fog=1.-exp(-depth*u_d[1].w*.80);
  frag=vec4(packLight(mix(water,u_d[12].rgb,fog)),1.);return;
 }
 float materialStudy=u_d[15].x;
 if(materialStudy>.5 && kind!=5 && kind!=1 && kind!=2 && kind!=6){
  if(materialStudy<1.5)rough=.12;
  else if(materialStudy<2.5)rough=.82;
  else if(materialStudy<3.5)metal=.05;
  else metal=.88;
 }
 base=pow(max(base,vec3(.002)),vec3(2.15));
 float shadow=shadows(n,l);
 float up=n.z*.5+.5;
 vec3 amb=mix(u_d[8].rgb*vec3(.55,.48,.39),u_d[8].rgb*1.24,up);
 vec3 col=shading(base,n,l,eye,u_d[7].rgb*u_d[7].w*shadow,rough,metal);
 col+=amb*base*(1.-metal*.75)*ao;
 vec3 probe=probeIrradiance(wp,n);
 col+=probe*base*(.035+.045*max(n.z,0.))*(1.-metal*.70)*ao;
 // Low-height diffuse bounce approximates a local GI probe without changing
 // the material contract or requiring a second lighting pass.
 float bounce=exp(-max(wp.z,0.)*2.4)*max(n.z,0.);
 col+=u_d[8].rgb*base*(.10+.08*bounce)*(1.-metal*.65)*ao;
 vec3 reflection=reflect(-eye,n);
 col+=mix(vec3(.045),base,metal)*atmosphere(reflection)*mix(.55,.08,rough)*ao;
 float fres=pow(1.-sat(dot(n,eye)),3.);
 col+=u_d[7].rgb*(.07+.14*metal)*fres*max(.0,dot(n,l)+.16)*shadow;
 if(kind==1||kind==2||kind==6){
  float back=pow(max(.0,dot(-eye,l)),3.5);
  col+=base*(.14+back*.75)*u_d[7].rgb*shadow;
 }
 if(kind==4||kind==7){
  vec2 d=wp.xy-u_d[10].xy;
  col*=1.-.47*exp(-dot(d,d)*2.7)*sat(1.-abs(wp.z-u_d[10].z));
 }
 for(int i=0;i<4;i++){
   vec4 q=u_d[16+i];vec3 light=q.xyz-wp;float d=length(light);
   if(q.w>0.&&d<q.w){
    float fall=1.-d/q.w;fall=fall*fall/(1.+d*d*.43);
    col+=shading(base,n,light/max(d,.001),eye,u_d[20+i].rgb*u_d[20+i].w*fall,rough,metal);
   }
 }
 if(kind==10){
  float fold=.5+.5*cos(uv.x*21.+uv.y*4.);float weave=.5+.5*sin(uv.y*440.+sin(uv.x*91.));
  col+=base*(.072+.098*fold+.013*weave)+vec3(.18,.064,.017)*fres;
 }
 col+=base*emission*2.0;
 float f=depth*u_d[1].w*(.61+.38*exp(-max(0.,wp.z)*.16));
 float fog=1.-exp(-max(0.,f-.055));
 vec3 mist=mix(u_d[12].rgb,atmosphere(-eye),.38);
 mist+=u_d[7].rgb*.25*pow(max(dot(-eye,l),0.),8.);
 col=mix(col,mist,fog);
 frag=vec4(packLight(col),1.);
}
