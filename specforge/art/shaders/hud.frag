in vec2 uv;in vec4 color;uniform sampler2D u_font;out vec4 frag;
void main(){float a=uv.x<0.?1.:texture(u_font,uv).r;frag=vec4(color.rgb,color.a*a);}
