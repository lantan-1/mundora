layout(location=0)in vec2 a_p;
layout(location=1)in vec2 a_uv;
layout(location=2)in vec4 a_color;
out vec2 uv;
out vec4 color;
void main(){uv=a_uv;color=a_color;gl_Position=vec4(a_p.x/800.-1.,1.-a_p.y/450.,0.,1.);}
