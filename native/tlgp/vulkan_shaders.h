#ifndef TLGP_VULKAN_SHADERS_H
#define TLGP_VULKAN_SHADERS_H
#include <dlfcn.h>
#include <ctype.h>
/* One invocation per covered pixel. All framebuffer blending, gradient,
   blur, glass and glyph compositing runs on the compute queue. */
static const char vk_shader_prefix[] =
"#version 450\n"
"layout(local_size_x=8,local_size_y=8) in;\n"
"layout(std430,set=0,binding=0) buffer Target { uint pixels[]; };\n"
"layout(std430,set=0,binding=1) readonly buffer Previous { uint previous[]; };\n"
"layout(std430,set=0,binding=2) readonly buffer Glyphs { uint glyphs[]; };\n"
"layout(std430,set=0,binding=3) buffer Depths { uint tlgp_depth[]; };\n"
"layout(push_constant) uniform Push { vec4 rect; vec4 color; vec4 color2; vec4 frame; vec4 misc; vec4 p0; vec4 p1; ivec4 region; } P;\n"
"vec2 uv; vec4 tlgp_result; vec4 tlgp_fragcoord;\n"
"#define rect P.rect\n#define color P.color\n#define color2 P.color2\n#define resolution P.frame.xy\n#define pointer P.frame.zw\n"
"#define radius P.misc.x\n#define param P.misc.y\n#define mode (int(P.misc.z)&255)\n#define time P.misc.w\n#define params0 P.p0\n#define params1 P.p1\n"
"bool bgra(){return (int(P.misc.z)&256)!=0;}\n"
"vec4 unpack_pixel(uint v){vec4 c=unpackUnorm4x8(v);return bgra()?c.bgra:c;}\n"
"uint pack_pixel(vec4 c){return packUnorm4x8(bgra()?c.bgra:c);}\n"
"vec4 sample_at(ivec2 p){p=clamp(p,ivec2(0),ivec2(resolution)-1);return unpack_pixel(previous[p.y*int(resolution.x)+p.x]);}\n"
"vec4 texture_backdrop(vec2 t){vec2 q=vec2(t.x,1.0-t.y)*resolution-.5;ivec2 p=ivec2(floor(q));vec2 f=fract(q);return mix(mix(sample_at(p),sample_at(p+ivec2(1,0)),f.x),mix(sample_at(p+ivec2(0,1)),sample_at(p+ivec2(1,1)),f.x),f.y);}\n";
static const char vk_builtin_body[] =
"void tlgp_effect(){int m=mode;vec4 c=color;"
"if(m==5){ivec2 g=ivec2(floor(tlgp_fragcoord.xy));int x=int(floor(uv.x*rect.z));int y=int(floor(uv.y*rect.w));"
"c.a*=float(glyphs[int(param)+y*int(rect.z)+x])/255.;tlgp_result=c;return;}"
"vec2 q=abs((uv-.5)*rect.zw)-rect.zw*.5+vec2(radius);float d=length(max(q,0.))+min(max(q.x,q.y),0.)-radius;"
"float edge=1.-smoothstep(-.5,.5,d);"
"if(m==1){float a=radians(param);vec2 v=vec2(cos(a),sin(a));c=mix(color,color2,clamp(dot(uv-.5,v)/(abs(v.x)+abs(v.y))+.5,0.,1.));}"
"if(m==2){float s=max(param,1.);edge=(1.-smoothstep(-s,s,d))*.9;}"
"if(m==3||m==4||m==6){vec2 p=tlgp_fragcoord.xy/resolution;vec2 s=vec2(max(param,1.))/resolution;vec4 b=vec4(0.);"
"for(int i=-1;i<=1;i++)for(int j=-1;j<=1;j++)b+=texture_backdrop(p+vec2(i,j)*s);b/=9.;"
"if(m==4)b=mix(b,texture_backdrop(p+(uv-.5)*s*2.),.25);if(m==6){float rim=1.-smoothstep(0.,4.,max(-d,0.));b=mix(b,texture_backdrop(p+(uv-.5)*s*(1.+rim*4.)),.42);}c=vec4(mix(b.rgb,color.rgb,color.a),1.);if(m==6){float rim=1.-smoothstep(0.,2.,max(-d,0.));c.rgb=mix(c.rgb,vec3(1.),rim*(.12+.20*(1.-uv.y)));c.rgb*=.97+.03*(1.-uv.y);c.a=color2.a;}}"
"tlgp_result=vec4(c.rgb,c.a*edge);}\n";
static const char vk_shader_suffix[] =
"float mesh_edge(vec2 a,vec2 b,vec2 q){vec2 u=b-a,v=q-a;return u.x*v.y-u.y*v.x;}"
"void mesh_pixel(ivec2 p,vec2 q){vec3 a=P.p0.xyz,b=P.p1.xyz,c=color2.xyz;"
"float area=mesh_edge(a.xy,b.xy,c.xy);if(abs(area)<1e-8)return;"
"vec3 weights=vec3(mesh_edge(b.xy,c.xy,q),mesh_edge(c.xy,a.xy,q),mesh_edge(a.xy,b.xy,q))/area;"
"if(any(lessThan(weights,vec3(0.))))return;uint i=uint(p.y*int(resolution.x)+p.x);"
"uint d=floatBitsToUint(clamp(dot(weights,vec3(a.z,b.z,c.z)),0.,1.));"
"if(d<tlgp_depth[i]){tlgp_depth[i]=d;pixels[i]=pack_pixel(color);}}\n"
"void main(){ivec2 local=ivec2(gl_GlobalInvocationID.xy);if(any(greaterThanEqual(local,P.region.zw)))return;"
"ivec2 p=P.region.xy+local;vec2 q=vec2(p)+.5;if(mode==7){mesh_pixel(p,q);return;}uv=(q-rect.xy)/rect.zw;"
"if(any(lessThan(uv,vec2(0.)))||any(greaterThanEqual(uv,vec2(1.))))return;"
"tlgp_fragcoord=vec4(q.x,resolution.y-q.y,0.,1.);tlgp_result=vec4(0.);tlgp_effect();"
"uint i=uint(p.y*int(resolution.x)+p.x);vec4 old=unpack_pixel(pixels[i]);vec4 c=clamp(tlgp_result,0.,1.);"
"pixels[i]=pack_pixel(c*c.a+old*(1.-c.a));}\n";
/* Shaderc is loaded only for Vulkan. No runtime GL -> Vulkan translation. */
typedef struct {
    void *lib;
    void *(*init)(void);
    void (*release)(void *);
    void *(*compile)(void *,const char *,size_t,int,const char *,const char *,const void *);
    int (*status)(const void *);
    size_t (*length)(const void *);
    const char *(*bytes)(const void *);
    const char *(*error)(const void *);
    void (*free_result)(void *);
} VkCompiler;
static VkCompiler vk_compiler;
static int vk_shaderc_load(void){
    if(vk_compiler.lib)return 1;
    void *lib=dlopen("libshaderc.so.1",RTLD_NOW|RTLD_LOCAL);
    if(!lib)lib=dlopen("libshaderc_shared.so.1",RTLD_NOW|RTLD_LOCAL);
    if(!lib)lib=dlopen("libshaderc_shared.so",RTLD_NOW|RTLD_LOCAL);
    if(!lib)lib=dlopen("libshaderc.so",RTLD_NOW|RTLD_LOCAL);
    if(!lib)return 0;
#define LOAD(field,name) do{*(void **)(&vk_compiler.field)=dlsym(lib,name);if(!vk_compiler.field)goto bad;}while(0)
    LOAD(init,"shaderc_compiler_initialize");LOAD(release,"shaderc_compiler_release");
    LOAD(compile,"shaderc_compile_into_spv");LOAD(status,"shaderc_result_get_compilation_status");
    LOAD(length,"shaderc_result_get_length");LOAD(bytes,"shaderc_result_get_bytes");LOAD(error,"shaderc_result_get_error_message");LOAD(free_result,"shaderc_result_release");
#undef LOAD
    vk_compiler.lib=lib;return 1;
bad: dlclose(lib);memset(&vk_compiler,0,sizeof(vk_compiler));return 0;
}
static int vk_word(char c){return isalnum((unsigned char)c)||c=='_';}
static int vk_token_eq(const char *p,size_t n,const char *s){return n==strlen(s)&&!memcmp(p,s,n);}
static int vk_append(char *out,size_t cap,size_t *used,const char *p,size_t n){
    if(n>=cap-*used)return 0;
    memcpy(out+*used,p,n);*used+=n;out[*used]=0;return 1;
}
/* The custom-effect ABI is the existing GLSL ES subset: strip interface
   declarations already supplied by the TLGP shader ABI, reject directives
   and unknown uniforms, and give the effect a compute-shader entry point.
   No implicit desktop-GL extensions or derivatives are emulated. */
static char *vk_translate(const char *input,char *error,size_t error_size){
    if(!input)return strdup(vk_builtin_body);
    size_t n=strlen(input),cap=n*3+4096,used=0;char*out=calloc(1,cap);
    if(!out)return NULL;
    for(size_t i=0;i<n;){
        if(input[i]=='#'){snprintf(error,error_size,"Vulkan effects do not accept preprocessor directives");goto bad;}
        if(input[i]=='/'&&i+1<n&&input[i+1]=='/'){while(i<n&&input[i]!='\n')i++;continue;}
        if(input[i]=='/'&&i+1<n&&input[i+1]=='*'){i+=2;while(i+1<n&&(input[i]!='*'||input[i+1]!='/'))i++;if(i+1>=n)goto bad;i+=2;continue;}
        if(!vk_word(input[i])){if(!vk_append(out,cap,&used,input+i,1))goto bad;i++;continue;}
        size_t start=i;while(i<n&&vk_word(input[i]))i++;size_t len=i-start;
        if(vk_token_eq(input+start,len,"precision")||vk_token_eq(input+start,len,"varying")||vk_token_eq(input+start,len,"uniform")){
            size_t end=i;while(end<n&&input[end]!=';')end++;
            if(end==n||end-i>160)goto bad;
            char decl[161];memcpy(decl,input+i,end-i);decl[end-i]=0;
            char a[64],b[64],extra[64];int fields=sscanf(decl,"%63s %63s %63s",a,b,extra);
            int ok=0;
            if(vk_token_eq(input+start,len,"precision"))ok=fields==2&&(!strcmp(a,"mediump")||!strcmp(a,"highp")||!strcmp(a,"lowp"))&&(!strcmp(b,"float")||!strcmp(b,"int"));
            else if(vk_token_eq(input+start,len,"varying"))ok=fields==2&&!strcmp(a,"vec2")&&!strcmp(b,"uv");
            else if(fields==2){
                const char*names[]={"resolution","rect","pointer","color","color2","radius","param","time","mode","params0","params1","backdrop"};
                const char*types[]={"vec2","vec4","vec2","vec4","vec4","float","float","float","int","vec4","vec4","sampler2D"};
                for(unsigned k=0;k<sizeof(names)/sizeof(names[0]);k++)if(!strcmp(b,names[k])&&!strcmp(a,types[k]))ok=1;
            }
            if(!ok){snprintf(error,error_size,"Unsupported Vulkan GLSL interface: %.150s",decl);goto bad;}
            i=end+1;if(!vk_append(out,cap,&used,"\n",1))goto bad;continue;
        }
        const char *replace=NULL;
        if(vk_token_eq(input+start,len,"main"))replace="tlgp_effect";
        else if(vk_token_eq(input+start,len,"gl_FragColor"))replace="tlgp_result";
        else if(vk_token_eq(input+start,len,"gl_FragCoord"))replace="tlgp_fragcoord";
        else if(vk_token_eq(input+start,len,"texture2D")||vk_token_eq(input+start,len,"texture")){
            size_t j=i;while(j<n&&isspace((unsigned char)input[j]))j++;
            if(j>=n||input[j++]!='(')goto bad;
            while(j<n&&isspace((unsigned char)input[j]))j++;
            if(j+8>n||memcmp(input+j,"backdrop",8))goto bad;
            j+=8;while(j<n&&isspace((unsigned char)input[j]))j++;
            if(j>=n||input[j++]!=',')goto bad;
            i=j;replace="texture_backdrop(";
        }
        if(replace){if(!vk_append(out,cap,&used,replace,strlen(replace)))goto bad;}
        else if(!vk_append(out,cap,&used,input+start,len))goto bad;
    }
    return out;
bad: if(!error[0])snprintf(error,error_size,"Invalid or unsupported Vulkan effect syntax");free(out);return NULL;
}
static uint32_t *vk_compile_words(const char *effect,size_t *length,char *error,size_t error_size){
    *length=0;error[0]=0;
    if(!vk_shaderc_load()){snprintf(error,error_size,"Vulkan effects require system libshaderc");return NULL;}
    char*body=vk_translate(effect,error,error_size);if(!body)return NULL;
    size_t len=strlen(vk_shader_prefix)+strlen(body)+strlen(vk_shader_suffix);
    char *source=malloc(len+1);
    if(!source){free(body);return NULL;}
    snprintf(source,len+1,"%s%s%s",vk_shader_prefix,body,vk_shader_suffix);free(body);
    void*c=vk_compiler.init();if(!c){free(source);return NULL;}
    void*r=vk_compiler.compile(c,source,len,2,"tlgp.comp","main",NULL);free(source);
    uint32_t*out=NULL;
    if(r&&vk_compiler.status(r)==0){
        size_t bytes=vk_compiler.length(r);
        if(bytes>=20&&bytes%4==0&&(out=malloc(bytes))){memcpy(out,vk_compiler.bytes(r),bytes);*length=bytes;}
    }else snprintf(error,error_size,"%s",r?vk_compiler.error(r):"Shaderc returned no result");
    if(r)vk_compiler.free_result(r);
    vk_compiler.release(c);
    return out;
}
#endif
