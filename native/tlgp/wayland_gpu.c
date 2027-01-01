#include "wayland_abi.h"
#include "egl_abi.h"
#include "text_abi.h"
#include <stdlib.h>
#include <string.h>
#include <stdio.h>
#include <errno.h>
#include <poll.h>
#include <fcntl.h>
#include <signal.h>
#include <unistd.h>
#include <time.h>
#include <math.h>
#include <pthread.h>
#include <dlfcn.h>
#define MAX_WINDOWS 8
#define MAX_SHADERS 16
#define MAX_SIZE 4096
#define MAX_SOURCE 65536
#define EVENTS 256
#define TEXT_CACHE 32
struct wl_array { size_t size,alloc; void *data; };
typedef struct VkState VkState;
typedef struct {GLuint texture; char *text; char family[256]; int w,h,size,align,valign; uint64_t used;} TextCache;
typedef struct { int32_t kind,a,b,x,y; } Event;
typedef struct {
  uint32_t id; int width,height,pending_w,pending_h,headless,configured,closed,failed;
  int32_t px,py; uint32_t button_serial,clipboard_serial;
  struct wl_display *display; void *registry,*compositor,*wm,*seat,*pointer,*keyboard,*surface,*xdg,*top,*egl_window;
  void *decoration_manager,*decoration;
  uint32_t decoration_mode,pending_decoration_mode; int requested_client_chrome,maximized,pending_maximized;
  void *data_manager,*data_device,*data_source,*data_offer,*pending_offer; int offer_mime,pending_mime; char *clipboard; size_t clipboard_len;
  EGLDisplay ed; EGLContext ec; EGLSurface es;
  GLuint builtin,svg_program,text_program,mesh_program,scene,custom[MAX_SHADERS]; int scene_w,scene_h; TextCache text_cache[TEXT_CACHE]; uint64_t text_clock; char family[256]; uint32_t shader_ids[MAX_SHADERS],next_shader;
  char *source; size_t used; char log[4096];
  Event events[EVENTS],last; unsigned first,count;
  int accelerated,text_align,text_valign,depth; GLfloat mesh_vertices[12]; unsigned mesh_mask; void *key_state; float parameters[8]; VkState *vk;
} Window;
static Window windows[MAX_WINDOWS];
static uint32_t next_id=1;
static int next_client_chrome;
static Window *current_context;
static char global_error[4096];
static pthread_once_t owner_once=PTHREAD_ONCE_INIT;
static pthread_t owner;
static void mark_owner(void){owner=pthread_self();}
static int on_thread(void){pthread_once(&owner_once,mark_owner);return pthread_equal(owner,pthread_self());}
static Window *get(uint32_t id){ if(!on_thread())return NULL; for(unsigned i=0;i<MAX_WINDOWS;i++) if(windows[i].id==id&&id) return &windows[i]; return NULL; }
static void fail(Window *w,const char *s){snprintf(w?w->log:global_error,4096,"%s",s);}
#include "gpu_select.h"
#include "vulkan_backend.h"
static void queue(Window *w,int kind,int a,int b){
  if(kind==3 && w->count && w->events[(w->first+w->count-1)%EVENTS].kind==3){w->events[(w->first+w->count-1)%EVENTS]=(Event){kind,a,b,w->px,w->py};return;}
  if(w->count==EVENTS){w->failed=1;w->closed=1;fail(w,"Wayland input queue overflow");return;}
  w->events[(w->first+w->count)%EVENTS]=(Event){kind,a,b,w->px,w->py};w->count++;
}
static void ping(void *d,void *p,uint32_t serial){(void)d;REQUEST(p,3,serial);}
static void (*wm_listener[])(void)={(void(*)(void))ping};
static void pointer_enter(void *d,void *p,uint32_t serial,void *surf,int32_t x,int32_t y){(void)p;(void)serial;(void)surf; Window*w=d;w->px=x/256;w->py=y/256;queue(w,3,w->px,w->py);}
static void pointer_leave(void *d,void *p,uint32_t serial,void *surf){(void)p;(void)serial;(void)surf;Window*w=d;w->px=-1;w->py=-1;queue(w,7,-1,-1);}
static void pointer_motion(void *d,void *p,uint32_t time,int32_t x,int32_t y){(void)p;(void)time;Window*w=d;w->px=x/256;w->py=y/256;queue(w,3,w->px,w->py);}
static void pointer_button(void *d,void *p,uint32_t serial,uint32_t time,uint32_t button,uint32_t state){(void)p;(void)time;Window*w=d;if(state){w->button_serial=serial;w->clipboard_serial=serial;}queue(w,state?4:5,(int32_t)button,0);}
static void pointer_axis(void *d,void *p,uint32_t time,uint32_t axis,int32_t value){(void)p;(void)time;queue(d,8,(int32_t)axis,value);}
static void (*pointer_listener[])(void)={(void(*)(void))pointer_enter,(void(*)(void))pointer_leave,(void(*)(void))pointer_motion,(void(*)(void))pointer_button,(void(*)(void))pointer_axis};
/* Optional xkbcommon handles the compositor-supplied keyboard layout. */
static struct {
  void*lib;void*(*context)(int);void(*context_unref)(void*);
  void*(*keymap)(void*,const char*,int,int);void(*keymap_unref)(void*);
  void*(*state)(void*);void(*state_unref)(void*);
  uint32_t(*utf32)(void*,uint32_t);
  uint32_t(*mask)(void*,uint32_t,uint32_t,uint32_t,uint32_t,uint32_t,uint32_t);
} xkb;
static int load_xkb(void){
  if(xkb.lib)return 1;
  xkb.lib=dlopen("libxkbcommon.so.0",RTLD_NOW|RTLD_LOCAL);if(!xkb.lib)return 0;
#define XKB(field,name) do{*(void **)(&xkb.field)=dlsym(xkb.lib,name);if(!xkb.field)goto bad;}while(0)
  XKB(context,"xkb_context_new");XKB(context_unref,"xkb_context_unref");
  XKB(keymap,"xkb_keymap_new_from_string");XKB(keymap_unref,"xkb_keymap_unref");
  XKB(state,"xkb_state_new");XKB(state_unref,"xkb_state_unref");
  XKB(utf32,"xkb_state_key_get_utf32");XKB(mask,"xkb_state_update_mask");
#undef XKB
  return 1;
bad:dlclose(xkb.lib);memset(&xkb,0,sizeof(xkb));return 0;
}
static void clear_key_state(Window*w){if(w->key_state){xkb.state_unref(w->key_state);w->key_state=NULL;}}
static void keyboard_keymap(void*d,void*p,uint32_t format,int fd,uint32_t size){
  (void)p;Window*w=d;clear_key_state(w);
  if(format!=1||!size||size>1048576||!load_xkb()){close(fd);return;}
  char*text=malloc((size_t)size+1);if(!text){close(fd);return;}
  size_t done=0;while(done<size){ssize_t n=read(fd,text+done,size-done);if(n<0&&errno==EINTR)continue;if(n<=0)break;done+=(size_t)n;}
  close(fd);text[done]=0;
  if(done==size){void*context=xkb.context(0);if(context){void*map=xkb.keymap(context,text,1,0);if(map){w->key_state=xkb.state(map);xkb.keymap_unref(map);}xkb.context_unref(context);}}
  free(text);
}
static void keyboard_enter(void*d,void*p,uint32_t serial,void*surf,struct wl_array*keys){(void)d;(void)p;(void)serial;(void)surf;(void)keys;}
static void keyboard_leave(void*d,void*p,uint32_t serial,void*surf){(void)p;(void)serial;(void)surf;queue(d,10,0,0);}
static void keyboard_key(void*d,void*p,uint32_t serial,uint32_t time,uint32_t key,uint32_t state){
  (void)p;(void)time;Window*w=d;if(state)w->clipboard_serial=serial;queue(w,9,(int32_t)key,(int32_t)state);
  if(state&&w->key_state&&key<0xffff){uint32_t c=xkb.utf32(w->key_state,key+8);if(c>=32&&c!=127&&c<=0x10ffff&&!(c>=0xd800&&c<=0xdfff))queue(w,11,(int32_t)c,0);}
}
static void keyboard_mod(void*d,void*p,uint32_t serial,uint32_t dep,uint32_t lat,uint32_t lock,uint32_t group){(void)p;(void)serial;Window*w=d;if(w->key_state)xkb.mask(w->key_state,dep,lat,lock,0,0,group);}
static void (*keyboard_listener[])(void)={(void(*)(void))keyboard_keymap,(void(*)(void))keyboard_enter,(void(*)(void))keyboard_leave,(void(*)(void))keyboard_key,(void(*)(void))keyboard_mod};
static void capabilities(void*d,void*p,uint32_t caps){
  Window*w=d;
  if((caps&1)&&!w->pointer){w->pointer=CREATE(p,0,wl_pointer_interface,NULL);if(w->pointer)LISTEN(w->pointer,pointer_listener,w);}
  else if(!(caps&1)&&w->pointer){wl_proxy_destroy(P(w->pointer));w->pointer=NULL;w->px=w->py=-1;queue(w,7,-1,-1);}
  if((caps&2)&&!w->keyboard){w->keyboard=CREATE(p,1,wl_keyboard_interface,NULL);if(w->keyboard)LISTEN(w->keyboard,keyboard_listener,w);}
  else if(!(caps&2)&&w->keyboard){wl_proxy_destroy(P(w->keyboard));w->keyboard=NULL;clear_key_state(w);queue(w,10,0,0);}
}
static void (*seat_listener[])(void)={(void(*)(void))capabilities};
static void *bind(void *r,uint32_t name,const struct wl_interface *iface){return wl_proxy_marshal_flags(P(r),0,iface,1,0,name,iface->name,1,NULL);}
static const char*clipboard_mime(int type){return type==2?"text/plain;charset=utf-8":"text/plain";}
static void offer_type(void*d,void*p,const char*mime){
  Window*w=d;int type=!strcmp(mime,"text/plain;charset=utf-8")?2:!strcmp(mime,"text/plain")?1:0;
  if(p==w->pending_offer&&type>w->pending_mime)w->pending_mime=type;
  if(p==w->data_offer&&type>w->offer_mime)w->offer_mime=type;
}
static void(*offer_listener[])(void)={(void(*)(void))offer_type};
static void data_offer(void*d,void*p,void*offer){
  (void)p;Window*w=d;if(w->pending_offer)DESTROY(w->pending_offer,2);
  w->pending_offer=offer;w->pending_mime=0;if(offer)LISTEN(offer,offer_listener,w);
}
static void data_enter(void*d,void*p,uint32_t serial,void*surface,int32_t x,int32_t y,void*offer){
  (void)p;(void)surface;(void)x;(void)y;Window*w=d;
  if(offer&&offer==w->pending_offer){REQUEST(offer,0,serial,NULL);DESTROY(offer,2);w->pending_offer=NULL;w->pending_mime=0;}
}
static void data_leave(void*d,void*p){(void)d;(void)p;}
static void data_motion(void*d,void*p,uint32_t time,int32_t x,int32_t y){(void)d;(void)p;(void)time;(void)x;(void)y;}
static void data_drop(void*d,void*p){(void)d;(void)p;}
static void data_selection(void*d,void*p,void*offer){
  (void)p;Window*w=d;if(w->data_offer&&w->data_offer!=offer)DESTROY(w->data_offer,2);
  if(offer!=w->data_offer){w->data_offer=offer;w->offer_mime=offer==w->pending_offer?w->pending_mime:0;}
  if(offer==w->pending_offer){w->pending_offer=NULL;w->pending_mime=0;}
}
static void(*device_listener[])(void)={(void(*)(void))data_offer,(void(*)(void))data_enter,(void(*)(void))data_leave,(void(*)(void))data_motion,(void(*)(void))data_drop,(void(*)(void))data_selection};
static void source_target(void*d,void*p,const char*mime){(void)d;(void)p;(void)mime;}
static uint64_t clip_clock(void){struct timespec t;if(clock_gettime(CLOCK_MONOTONIC,&t))return 0;return (uint64_t)t.tv_sec*1000+t.tv_nsec/1000000;}
static void source_send(void*d,void*p,const char*mime,int fd){
  Window*w=d;if(p!=w->data_source||!w->clipboard||(strcmp(mime,clipboard_mime(1))&&strcmp(mime,clipboard_mime(2)))){close(fd);return;}
  int flags=fcntl(fd,F_GETFL);if(flags<0||fcntl(fd,F_SETFL,flags|O_NONBLOCK)<0){close(fd);return;}
  sigset_t mask,old,pending;sigemptyset(&mask);sigaddset(&mask,SIGPIPE);pthread_sigmask(SIG_BLOCK,&mask,&old);sigpending(&pending);
  size_t written=0;uint64_t deadline=clip_clock()+250;
  while(written<w->clipboard_len&&clip_clock()<deadline){
    ssize_t n=write(fd,w->clipboard+written,w->clipboard_len-written);
    if(n>0){written+=(size_t)n;continue;}if(n<0&&errno==EINTR)continue;
    if(n<0&&errno==EAGAIN){struct pollfd f={fd,POLLOUT,0};if(poll(&f,1,25)>0&&(f.revents&POLLOUT))continue;}break;
  }
  if(!sigismember(&pending,SIGPIPE)){struct timespec zero={0,0};sigtimedwait(&mask,NULL,&zero);}
  pthread_sigmask(SIG_SETMASK,&old,NULL);close(fd);
}
static void source_cancel(void*d,void*p){
  Window*w=d;if(p==w->data_source){DESTROY(p,1);w->data_source=NULL;free(w->clipboard);w->clipboard=NULL;w->clipboard_len=0;}
}
static void(*source_listener[])(void)={(void(*)(void))source_target,(void(*)(void))source_send,(void(*)(void))source_cancel};
static void clipboard_init(Window*w){
  if(w->data_manager&&w->seat&&!w->data_device){w->data_device=CREATE(w->data_manager,1,wl_data_device_interface,NULL,w->seat);if(w->data_device)LISTEN(w->data_device,device_listener,w);}
}
static void global(void*d,void*r,uint32_t name,const char*iface,uint32_t version){
  Window*w=d;(void)version;
  if(!strcmp(iface,"wl_compositor")&&!w->compositor)w->compositor=bind(r,name,&wl_compositor_interface);
  else if(!strcmp(iface,"xdg_wm_base")&&!w->wm){w->wm=bind(r,name,&xdg_wm_base_interface);if(w->wm)LISTEN(w->wm,wm_listener,w);}
  else if(!strcmp(iface,"zxdg_decoration_manager_v1")&&!w->decoration_manager)w->decoration_manager=bind(r,name,&zxdg_decoration_manager_v1_interface);
  else if(!strcmp(iface,"wl_seat")&&!w->seat){w->seat=bind(r,name,&wl_seat_interface);if(w->seat)LISTEN(w->seat,seat_listener,w);}
  else if(!strcmp(iface,"wl_data_device_manager")&&!w->data_manager)w->data_manager=bind(r,name,&wl_data_device_manager_interface);
  clipboard_init(w);
}
static void decoration_configure(void*d,void*p,uint32_t mode){(void)p;Window*w=d;w->pending_decoration_mode=mode;}
static void (*decoration_listener[])(void)={(void(*)(void))decoration_configure};
static void global_remove(void*d,void*r,uint32_t name){(void)d;(void)r;(void)name;}
static void (*reg_listener[])(void)={(void(*)(void))global,(void(*)(void))global_remove};
static void toplevel_configure(void*d,void*p,int32_t width,int32_t height,struct wl_array*states){(void)p;Window*w=d;w->pending_w=width;w->pending_h=height;w->pending_maximized=0;
  if(states&&states->data){const uint32_t*values=states->data;for(size_t i=0;i<states->size/sizeof(uint32_t);i++)if(values[i]==1u)w->pending_maximized=1;}}
static void toplevel_close(void*d,void*p){(void)p;Window*w=d;w->closed=1;queue(w,1,0,0);}
static void (*top_listener[])(void)={(void(*)(void))toplevel_configure,(void(*)(void))toplevel_close};
static void surface_configure(void*d,void*p,uint32_t serial){
  Window*w=d;REQUEST(p,4,serial);
  w->maximized=w->pending_maximized;w->decoration_mode=w->pending_decoration_mode;
  int width=w->pending_w>0?w->pending_w:w->width,height=w->pending_h>0?w->pending_h:w->height;
  if(width>MAX_SIZE||height>MAX_SIZE){w->closed=1;w->failed=1;fail(w,"compositor size exceeds TLGP surface limit");return;}
  if(width!=w->width||height!=w->height){w->width=width;w->height=height;if(w->egl_window)wl_egl_window_resize(w->egl_window,width,height,0,0);queue(w,2,width,height);}
  w->configured=1;
}
static void (*surf_listener[])(void)={(void(*)(void))surface_configure};
static int pump(Window*w,int timeout){
  if(!w->display)return 1;
  while(wl_display_prepare_read(w->display)!=0){if(wl_display_dispatch_pending(w->display)<0)return 0;}
  int fl=wl_display_flush(w->display);if(fl<0&&errno!=EAGAIN){wl_display_cancel_read(w->display);return 0;}
  struct pollfd fd={wl_display_get_fd(w->display),POLLIN|(fl<0?POLLOUT:0),0};
  int n=poll(&fd,1,timeout);
  if(n<0&&errno==EINTR){wl_display_cancel_read(w->display);return 1;}
  if(n<0||(n>0&&(fd.revents&(POLLERR|POLLHUP|POLLNVAL)))){wl_display_cancel_read(w->display);return 0;}
  if(n>0&&(fd.revents&POLLIN)){if(wl_display_read_events(w->display)<0)return 0;}
  else wl_display_cancel_read(w->display);
  if(n>0&&(fd.revents&POLLOUT))wl_display_flush(w->display);
  return wl_display_dispatch_pending(w->display)>=0;
}
static const char *vertex=
 "precision mediump float; attribute vec2 pos; uniform vec2 resolution; uniform vec4 rect; varying vec2 uv;"
 "void main(){uv=pos;vec2 p=rect.xy+pos*rect.zw;gl_Position=vec4(p.x/resolution.x*2.0-1.0,1.0-p.y/resolution.y*2.0,0.0,1.0);}";
static const char *fragment=
 "precision mediump float; varying vec2 uv; uniform vec2 resolution; uniform vec4 rect; uniform vec4 color; uniform vec4 color2;"
 "uniform float radius; uniform float param; uniform int mode; uniform sampler2D backdrop;"
 "float rounddist(vec2 p){vec2 q=abs(p)-rect.zw*.5+vec2(radius);return length(max(q,0.0))+min(max(q.x,q.y),0.0)-radius;}"
 "void main(){float d=rounddist((uv-.5)*rect.zw);float edge=1.0-smoothstep(-.5,.5,d);vec4 c=color;"
 "if(mode==1){float a=param*0.0174532925;vec2 v=vec2(cos(a),sin(a));float t=dot(uv-.5,v)/(abs(v.x)+abs(v.y))+.5;c=mix(color,color2,clamp(t,0.0,1.0));}"
 "if(mode==2){float s=max(param,1.0);edge=(1.0-smoothstep(-s,s,d))*0.9;}"
 "if(mode==3||mode==4||mode==6){vec2 p=vec2(gl_FragCoord.x/resolution.x,gl_FragCoord.y/resolution.y);vec2 s=vec2(max(param,1.0))/resolution;vec4 b=vec4(0.0);"
 "for(int i=-1;i<=1;i++){for(int j=-1;j<=1;j++){b+=texture2D(backdrop,p+vec2(float(i),float(j))*s);}}b/=9.0;"
 "if(mode==4){vec2 refr=(uv-.5)*s*2.0;b=mix(b,texture2D(backdrop,p+refr),.25);}"
 "if(mode==6){float rim=1.0-smoothstep(0.0,4.0,max(-d,0.0));vec2 ref=(uv-.5)*s*(1.0+rim*4.0);b=mix(b,texture2D(backdrop,p+ref),.42);}"
 "c=vec4(mix(b.rgb,color.rgb,color.a),1.0);if(mode==6){float rim=1.0-smoothstep(0.0,2.0,max(-d,0.0));float light=.12+.20*(1.0-uv.y);c.rgb=mix(c.rgb,vec3(1.0),rim*light);c.rgb*=.97+.03*(1.0-uv.y);c.a=color2.a;}}"
 "gl_FragColor=vec4(c.rgb,c.a*edge);}";
static GLuint compile(Window*w,GLenum type,const char*src){
  GLuint s=glCreateShader(type);if(!s){fail(w,"glCreateShader failed");return 0;}
  glShaderSource(s,1,&src,NULL);glCompileShader(s);GLint good=0;glGetShaderiv(s,GL_COMPILE_STATUS,&good);
  if(!good){glGetShaderInfoLog(s,sizeof(w->log),NULL,w->log);glDeleteShader(s);return 0;}return s;
}
static GLuint program_vertex(Window*w,const char*vertex_src,const char*src){
  GLuint v=compile(w,GL_VERTEX_SHADER,vertex_src);if(!v)return 0;
  GLuint f=compile(w,GL_FRAGMENT_SHADER,src);if(!f){glDeleteShader(v);return 0;}
  GLuint p=glCreateProgram();glAttachShader(p,v);glAttachShader(p,f);glBindAttribLocation(p,0,"pos");glLinkProgram(p);
  glDeleteShader(v);glDeleteShader(f);GLint ok=0;glGetProgramiv(p,GL_LINK_STATUS,&ok);
  if(!ok){glGetProgramInfoLog(p,sizeof(w->log),NULL,w->log);glDeleteProgram(p);return 0;}return p;
}
static GLuint program(Window*w,const char*src){return program_vertex(w,vertex,src);}
static int active(Window*w){
  if(!w||!w->ed||!w->ec||!w->es)return 0;
  if(current_context==w)return 1;
  if(!eglMakeCurrent(w->ed,w->es,w->es,w->ec))return 0;
  current_context=w;return 1;
}
static void cleanup(Window*w){
  vk_cleanup(w);
  if(active(w)){if(w->svg_program)glDeleteProgram(w->svg_program);if(w->builtin)glDeleteProgram(w->builtin);if(w->text_program)glDeleteProgram(w->text_program);if(w->mesh_program)glDeleteProgram(w->mesh_program);for(int i=0;i<TEXT_CACHE;i++)if(w->text_cache[i].texture)glDeleteTextures(1,&w->text_cache[i].texture);for(int i=0;i<MAX_SHADERS;i++)if(w->custom[i])glDeleteProgram(w->custom[i]);if(w->scene)glDeleteTextures(1,&w->scene);}
  for(int i=0;i<TEXT_CACHE;i++)free(w->text_cache[i].text);
  if(w->ed){if(current_context==w){eglMakeCurrent(w->ed,NULL,NULL,NULL);current_context=NULL;}if(w->es)eglDestroySurface(w->ed,w->es);if(w->ec)eglDestroyContext(w->ed,w->ec);int shared=0;for(int i=0;i<MAX_WINDOWS;i++)if(&windows[i]!=w&&windows[i].id&&windows[i].ed==w->ed)shared=1;if(!shared)eglTerminate(w->ed);}
  if(w->egl_window)wl_egl_window_destroy(w->egl_window);
  if(w->display){
    if(w->decoration)DESTROY(w->decoration,0);
    if(w->decoration_manager)DESTROY(w->decoration_manager,0);
    if(w->top)DESTROY(w->top,0);
    if(w->xdg)DESTROY(w->xdg,0);
    if(w->surface)DESTROY(w->surface,0);
    if(w->pointer)wl_proxy_destroy(P(w->pointer));
    if(w->keyboard)wl_proxy_destroy(P(w->keyboard));
    if(w->data_source)DESTROY(w->data_source,1);
    if(w->data_offer)DESTROY(w->data_offer,2);
    if(w->pending_offer)DESTROY(w->pending_offer,2);
    if(w->data_device)wl_proxy_destroy(P(w->data_device));
    if(w->data_manager)wl_proxy_destroy(P(w->data_manager));
    if(w->seat)wl_proxy_destroy(P(w->seat));
    if(w->wm)DESTROY(w->wm,0);
    if(w->compositor)wl_proxy_destroy(P(w->compositor));
    if(w->registry)wl_proxy_destroy(P(w->registry));
    wl_display_flush(w->display);wl_display_disconnect(w->display);
  }
  clear_key_state(w);free(w->clipboard);free(w->source);memset(w,0,sizeof(*w));
}
static int init_wayland(Window*w){
  w->display=wl_display_connect(NULL);if(!w->display){fail(w,"cannot connect to WAYLAND_DISPLAY");return 0;}
  w->registry=wl_proxy_marshal_flags(P(w->display),1,&wl_registry_interface,1,0,NULL);
  if(!w->registry||LISTEN(w->registry,reg_listener,w)<0||wl_display_roundtrip(w->display)<0||!w->compositor||!w->wm){fail(w,"Wayland compositor lacks wl_compositor or xdg_wm_base");return 0;}
  w->surface=CREATE(w->compositor,0,wl_surface_interface,NULL);if(!w->surface)return 0;
  w->xdg=CREATE(w->wm,2,xdg_surface_interface,NULL,w->surface);if(!w->xdg||LISTEN(w->xdg,surf_listener,w)<0)return 0;
  w->top=CREATE(w->xdg,1,xdg_toplevel_interface,NULL);if(!w->top||LISTEN(w->top,top_listener,w)<0)return 0;
  if(w->decoration_manager){
    w->decoration=CREATE(w->decoration_manager,1,zxdg_toplevel_decoration_v1_interface,NULL,w->top);
    if(!w->decoration||LISTEN(w->decoration,decoration_listener,w)<0){fail(w,"Wayland decoration initialization failed");return 0;}
    REQUEST(w->decoration,1,w->requested_client_chrome?1u:2u);
  }
  REQUEST(w->top,2,"Tick");REQUEST(w->top,3,"org.tick.tlgp");REQUEST(w->surface,6);
  for(int i=0;i<50&&!w->configured&&!w->closed;i++)if(!pump(w,100)){fail(w,"Wayland initial configure failed");return 0;}
  if(!w->configured||w->closed){fail(w,"Wayland initial configure timeout or closed");return 0;}
  return 1;
}
static int init_egl(Window*w){
  if(!w->headless&&!w->egl_window){w->egl_window=wl_egl_window_create(w->surface,w->width,w->height);if(!w->egl_window){fail(w,"wl_egl_window_create failed");return 0;}}
  w->ed=eglGetPlatformDisplay(w->headless?EGL_PLATFORM_SURFACELESS_MESA:EGL_PLATFORM_WAYLAND_KHR,w->display,NULL);
  if(!w->ed&&!w->headless)w->ed=eglGetDisplay(w->display);
  if(!w->ed||!eglInitialize(w->ed,NULL,NULL)||!eglBindAPI(EGL_OPENGL_ES_API)){fail(w,"EGL initialization failed");return 0;}
  EGLint attrs[]={EGL_SURFACE_TYPE,w->headless?EGL_PBUFFER_BIT:EGL_WINDOW_BIT,EGL_RENDERABLE_TYPE,EGL_OPENGL_ES2_BIT,EGL_RED_SIZE,8,EGL_GREEN_SIZE,8,EGL_BLUE_SIZE,8,EGL_ALPHA_SIZE,8,EGL_DEPTH_SIZE,24,EGL_NONE};
  EGLConfig cfg=NULL;EGLint n=0;
  if(!eglChooseConfig(w->ed,attrs,&cfg,1,&n)||!n){attrs[13]=16;n=0;if(!eglChooseConfig(w->ed,attrs,&cfg,1,&n)||!n){attrs[13]=0;n=0;if(!eglChooseConfig(w->ed,attrs,&cfg,1,&n)||!n){fail(w,"no compatible EGL configuration");return 0;}}}
  w->depth=attrs[13]>0;
  EGLint context[]={EGL_CONTEXT_CLIENT_VERSION,2,EGL_NONE};
  w->ec=eglCreateContext(w->ed,cfg,NULL,context);
  EGLint pbuf[]={EGL_WIDTH,w->width,EGL_HEIGHT,w->height,EGL_NONE};
  w->es=w->headless?eglCreatePbufferSurface(w->ed,cfg,pbuf):eglCreateWindowSurface(w->ed,cfg,w->egl_window,NULL);
  if(!active(w)){fail(w,"EGL context/surface creation failed");return 0;}
  if(!verify_adapter(w->ed)){fail(w,"EGL cannot verify the explicitly selected PCI adapter");return 0;}
  const char *renderer=(const char*)glGetString(GL_RENDERER);
  w->accelerated=renderer&&!strstr(renderer,"llvmpipe")&&!strstr(renderer,"softpipe")&&!strstr(renderer,"swrast")&&!strstr(renderer,"Software")&&!strstr(renderer,"SwiftShader")&&!strstr(renderer,"lavapipe");
  w->builtin=program(w,fragment);if(!w->builtin)return 0;
  w->text_program=program(w,"precision mediump float; varying vec2 uv; uniform vec4 color; uniform sampler2D glyphs; void main(){gl_FragColor=vec4(color.rgb,color.a*texture2D(glyphs,uv).a);}");if(!w->text_program)return 0;
  strcpy(w->family,"sans-serif");
  glGenTextures(1,&w->scene);glBindTexture(GL_TEXTURE_2D,w->scene);
  glTexParameteri(GL_TEXTURE_2D,GL_TEXTURE_MIN_FILTER,GL_LINEAR);glTexParameteri(GL_TEXTURE_2D,GL_TEXTURE_MAG_FILTER,GL_LINEAR);glTexParameteri(GL_TEXTURE_2D,GL_TEXTURE_WRAP_S,GL_CLAMP_TO_EDGE);glTexParameteri(GL_TEXTURE_2D,GL_TEXTURE_WRAP_T,GL_CLAMP_TO_EDGE);
  eglSwapInterval(w->ed,1);return glGetError()==0;
}
uint32_t tlgp_native_open_backend(uint32_t width,uint32_t height,uint32_t headless,uint32_t backend,uint32_t hardware){
  if(!on_thread())return 0;
  int requested_client_chrome=next_client_chrome;next_client_chrome=0;
  global_error[0]=0;if(!width||!height||width>MAX_SIZE||height>MAX_SIZE||headless>1||backend>2){fail(NULL,"invalid surface dimensions or mode");return 0;}
  Window*w=NULL;for(int i=0;i<MAX_WINDOWS;i++)if(!windows[i].id){w=&windows[i];break;}
  if(!w||!next_id){fail(NULL,"window capacity exhausted");return 0;}
  w->id=next_id++;w->next_shader=1;w->width=width;w->height=height;w->headless=headless;w->requested_client_chrome=requested_client_chrome;w->px=w->py=-1;
  scan_adapters();gpu_locked=1;
  if(!headless&&!init_wayland(w)){fail(NULL,w->log[0]?w->log:"Wayland initialization failed");cleanup(w);return 0;}
  int ok=0;
  if(backend!=0){ok=vk_init(w);if(ok&&backend==1&&hardware&&!w->accelerated)ok=0;if(!ok){vk_cleanup(w);if(backend==2){fail(NULL,w->log[0]?w->log:"Vulkan initialization failed");cleanup(w);return 0;}}}
  if(!ok){w->log[0]=0;ok=init_egl(w);}
  if(!ok){fail(NULL,w->log[0]?w->log:"native surface initialization failed");cleanup(w);return 0;}
  return w->id;
}
uint32_t tlgp_native_open(uint32_t width,uint32_t height,uint32_t headless){return tlgp_native_open_backend(width,height,headless,0,0);}
uint32_t tlgp_native_close(uint32_t id){Window*w=get(id);if(!w)return 0;cleanup(w);return 1;}
uint32_t tlgp_native_width(uint32_t id){Window*w=get(id);return w?w->width:0;}
uint32_t tlgp_native_height(uint32_t id){Window*w=get(id);return w?w->height:0;}
uint32_t tlgp_native_accelerated(uint32_t id){Window*w=get(id);return w?w->accelerated:0;}
uint32_t tlgp_native_alive(uint32_t id){Window*w=get(id);return w&&!w->closed&&!w->failed;}
uint32_t tlgp_native_poll(uint32_t id,uint32_t timeout){Window*w=get(id);if(!w||timeout>1000)return 0;if(!pump(w,(int)timeout)){w->failed=1;w->closed=1;fail(w,"Wayland connection failed");return 0;}return !w->failed;}
int32_t tlgp_native_next(uint32_t id){Window*w=get(id);if(!w)return -1;if(!w->count)return 0;w->last=w->events[w->first];w->first=(w->first+1)%EVENTS;w->count--;return w->last.kind;}
int32_t tlgp_native_event_a(uint32_t id){Window*w=get(id);return w?w->last.a:0;}
int32_t tlgp_native_event_b(uint32_t id){Window*w=get(id);return w?w->last.b:0;}
int32_t tlgp_native_event_x(uint32_t id){Window*w=get(id);return w?w->last.x:-1;}
int32_t tlgp_native_event_y(uint32_t id){Window*w=get(id);return w?w->last.y:-1;}
uint32_t tlgp_native_move(uint32_t id){Window*w=get(id);if(!w||!w->top||!w->seat||!w->button_serial)return 0;REQUEST(w->top,5,w->seat,w->button_serial);w->button_serial=0;return 1;}
uint32_t tlgp_native_min_size(uint32_t id,uint32_t width,uint32_t height){Window*w=get(id);if(!w||!w->top||width>MAX_SIZE||height>MAX_SIZE)return 0;REQUEST(w->top,8,(int32_t)width,(int32_t)height);REQUEST(w->surface,6);return 1;}
uint32_t tlgp_native_maximize(uint32_t id,uint32_t yes){Window*w=get(id);if(!w||!w->top)return 0;if(yes)REQUEST(w->top,9);else REQUEST(w->top,10);return 1;}
uint32_t tlgp_native_prefer_client_chrome(void){if(!on_thread())return 0;next_client_chrome=1;return 1;}
uint32_t tlgp_native_client_chrome(uint32_t id){Window*w=get(id);return w&&w->top&&(!w->decoration_manager||w->decoration_mode==1u);}
uint32_t tlgp_native_maximized(uint32_t id){Window*w=get(id);return w&&w->top&&w->maximized;}
uint32_t tlgp_native_minimize(uint32_t id){Window*w=get(id);if(!w||!w->top)return 0;REQUEST(w->top,13);return 1;}
int32_t tlgp_native_x(uint32_t id){Window*w=get(id);return w?w->px:-1;}
int32_t tlgp_native_y(uint32_t id){Window*w=get(id);return w?w->py:-1;}
uint32_t tlgp_native_log_byte(uint32_t id,uint32_t i){if(!on_thread())return 0;Window*w=get(id);const char*s=w?w->log:global_error;return i<strlen(s)?(unsigned char)s[i]:0;}
uint32_t tlgp_native_stage_reset(uint32_t id){Window*w=get(id);if(!w)return 0;if(!w->source)w->source=malloc(MAX_SOURCE+1);if(!w->source)return 0;w->used=0;w->source[0]=0;return 1;}
uint32_t tlgp_native_stage_byte(uint32_t id,uint32_t b){Window*w=get(id);if(!w||!w->source||!b||b>255||w->used>=MAX_SOURCE)return 0;w->source[w->used++]=(char)b;w->source[w->used]=0;return 1;}
uint32_t tlgp_native_title(uint32_t id){Window*w=get(id);if(!w||!w->source||w->used>4096||!w->top)return 0;REQUEST(w->top,2,w->source);return 1;}
static int shader_slot(Window*w,uint32_t id){if(!w||!id)return -1;for(int i=0;i<MAX_SHADERS;i++)if(w->shader_ids[i]==id)return i;return -1;}
uint32_t tlgp_native_shader(uint32_t id){Window*w=get(id);
  if(w&&w->vk){if(!w->source||!w->used||!w->next_shader)return 0;for(int i=0;i<MAX_SHADERS;i++)if(!w->vk->custom[i]){
      VkPipeline p=vk_pipeline(w,w->source);if(!p)return 0;w->vk->custom[i]=p;w->shader_ids[i]=w->next_shader++;return w->shader_ids[i];}
  fail(w,"shader capacity exhausted");return 0;}
  if(!w||!w->source||!w->used||!active(w)||!w->next_shader)return 0;
  for(int i=0;i<MAX_SHADERS;i++)if(!w->custom[i]){GLuint p=program(w,w->source);if(!p)return 0;w->custom[i]=p;w->shader_ids[i]=w->next_shader++;return w->shader_ids[i];}
  fail(w,"shader capacity exhausted");return 0;}
uint32_t tlgp_native_shader_delete(uint32_t id,uint32_t shader){Window*w=get(id);int slot=shader_slot(w,shader);if(slot<0)return 0;if(w->vk){if(!vk_submit(w,0))return 0;vkDestroyPipeline(w->vk->device,w->vk->custom[slot],NULL);w->vk->custom[slot]=VK_NULL_HANDLE;w->shader_ids[slot]=0;return 1;}if(!active(w))return 0;glDeleteProgram(w->custom[slot]);w->custom[slot]=0;w->shader_ids[slot]=0;return 1;}
static void color_uniform(GLuint p,const char *name,uint32_t rgba){glUniform4f(glGetUniformLocation(p,name),((rgba>>24)&255)/255.f,((rgba>>16)&255)/255.f,((rgba>>8)&255)/255.f,(rgba&255)/255.f);}
uint32_t tlgp_native_clear(uint32_t id,uint32_t rgba){Window*w=get(id);if(w&&w->vk)return !w->closed&&vk_clear(w,rgba);if(!active(w)||w->closed)return 0;glViewport(0,0,w->width,w->height);glClearColor(((rgba>>24)&255)/255.f,((rgba>>16)&255)/255.f,((rgba>>8)&255)/255.f,(rgba&255)/255.f);glClear(GL_COLOR_BUFFER_BIT|(w->depth?GL_DEPTH_BUFFER_BIT:0));return glGetError()==0;}
static int draw(Window*w,GLuint p,float x,float y,float width,float height,uint32_t c,uint32_t c2,float radius,float param,int mode,float time,int backdrop){
  if(!active(w)||w->closed||!isfinite(x)||!isfinite(y)||!isfinite(width)||!isfinite(height)||!isfinite(radius)||!isfinite(param)||!isfinite(time)||width<=0||height<=0||radius<0||param<0)return 0;
  if(radius>fminf(width,height)*.5f)radius=fminf(width,height)*.5f;
  glViewport(0,0,w->width,w->height);glUseProgram(p);
  if(backdrop){glActiveTexture(GL_TEXTURE0);glBindTexture(GL_TEXTURE_2D,w->scene);if(w->scene_w!=w->width||w->scene_h!=w->height){glTexImage2D(GL_TEXTURE_2D,0,GL_RGBA,w->width,w->height,0,GL_RGBA,GL_UNSIGNED_BYTE,NULL);w->scene_w=w->width;w->scene_h=w->height;}glCopyTexSubImage2D(GL_TEXTURE_2D,0,0,0,0,0,w->width,w->height);glUniform1i(glGetUniformLocation(p,"backdrop"),0);}
  glUniform2f(glGetUniformLocation(p,"resolution"),w->width,w->height);glUniform4f(glGetUniformLocation(p,"rect"),x,y,width,height);
  glUniform2f(glGetUniformLocation(p,"pointer"),w->px,w->py);glUniform1f(glGetUniformLocation(p,"time"),time);
  glUniform4f(glGetUniformLocation(p,"params0"),w->parameters[0],w->parameters[1],w->parameters[2],w->parameters[3]);glUniform4f(glGetUniformLocation(p,"params1"),w->parameters[4],w->parameters[5],w->parameters[6],w->parameters[7]);
  glUniform1f(glGetUniformLocation(p,"radius"),radius);glUniform1f(glGetUniformLocation(p,"param"),param);glUniform1i(glGetUniformLocation(p,"mode"),mode);
  color_uniform(p,"color",c);color_uniform(p,"color2",c2);
  static const GLfloat vertices[]={0,0,1,0,0,1,1,1};
  glEnable(GL_BLEND);glBlendFunc(GL_SRC_ALPHA,GL_ONE_MINUS_SRC_ALPHA);glEnableVertexAttribArray(0);glVertexAttribPointer(0,2,GL_FLOAT,0,0,vertices);glDrawArrays(GL_TRIANGLE_STRIP,0,4);
  return glGetError()==0;
}
uint32_t tlgp_native_mesh_supported(uint32_t id){Window*w=get(id);return w&&(w->vk||w->depth);}
uint32_t tlgp_native_mesh_vertex(uint32_t id,uint32_t index,float x,float y,float z,float v){
  Window*w=get(id);if(!w||(!w->vk&&!w->depth)||index>=3||!isfinite(x)||!isfinite(y)||!isfinite(z)||!isfinite(v))return 0;
  w->mesh_vertices[index*4]=x;w->mesh_vertices[index*4+1]=y;w->mesh_vertices[index*4+2]=z;w->mesh_vertices[index*4+3]=v;w->mesh_mask|=1u<<index;return 1;
}
uint32_t tlgp_native_mesh_draw(uint32_t id,uint32_t rgba){
  Window*w=get(id);if(!w||(!w->vk&&!w->depth)||w->mesh_mask!=7||w->closed)return 0;
  w->mesh_mask=0;
  if(w->vk)return vk_mesh(w,w->mesh_vertices,rgba);
  if(!active(w))return 0;
  if(!w->mesh_program)w->mesh_program=program_vertex(w,"attribute vec4 pos;void main(){gl_Position=pos;}","precision mediump float;uniform vec4 color;void main(){gl_FragColor=color;}");
  if(!w->mesh_program)return 0;
  glViewport(0,0,w->width,w->height);glUseProgram(w->mesh_program);color_uniform(w->mesh_program,"color",rgba);
  glDisable(GL_BLEND);glEnable(GL_DEPTH_TEST);
  glEnableVertexAttribArray(0);glVertexAttribPointer(0,4,GL_FLOAT,0,0,w->mesh_vertices);glDrawArrays(GL_TRIANGLES,0,3);
  glDisable(GL_DEPTH_TEST);return glGetError()==0;
}
uint32_t tlgp_native_rect(uint32_t id,float x,float y,float width,float height,uint32_t c,uint32_t c2,float radius,float param,uint32_t mode){Window*w=get(id);if(w&&w->vk)return (mode<=4||mode==6)&&vk_draw(w,w->vk->builtin,x,y,width,height,c,c2,radius,param,mode,0,mode>=3);return w&&(mode<=4||mode==6)&&draw(w,w->builtin,x,y,width,height,c,c2,radius,param,mode,0,mode>=3);}
uint32_t tlgp_native_effect(uint32_t id,uint32_t shader,float x,float y,float width,float height,float time,float param,uint32_t color){Window*w=get(id);int slot=shader_slot(w,shader);if(slot>=0&&w->vk)return vk_draw(w,w->vk->custom[slot],x,y,width,height,color,0,0,param,0,time,1);return slot>=0&&draw(w,w->custom[slot],x,y,width,height,color,0,0,param,0,time,1);}
uint32_t tlgp_native_present(uint32_t id){Window*w=get(id);if(w&&w->vk)return vk_present_frame(w);return active(w)&&!w->closed&&eglSwapBuffers(w->ed,w->es);}
uint32_t tlgp_native_pixel(uint32_t id,uint32_t x,uint32_t y){Window*w=get(id);if(w&&w->vk&&x<(uint32_t)w->width&&y<(uint32_t)w->height)return vk_pixel(w,x,y);if(!active(w)||x>=(uint32_t)w->width||y>=(uint32_t)w->height)return 0;unsigned char p[4]={0};glReadPixels(x,w->height-1-y,1,1,GL_RGBA,GL_UNSIGNED_BYTE,p);return ((uint32_t)p[0]<<24)|((uint32_t)p[1]<<16)|((uint32_t)p[2]<<8)|p[3];}

uint32_t tlgp_native_clipboard_write(uint32_t id){
  Window*w=get(id);if(!w||!w->data_device||!w->clipboard_serial||!w->source||memchr(w->source,0,w->used))return 0;
  char*copy=malloc(w->used+1);if(!copy)return 0;memcpy(copy,w->source,w->used+1);
  void*source=CREATE(w->data_manager,0,wl_data_source_interface,NULL);
  if(!source||LISTEN(source,source_listener,w)<0){if(source)DESTROY(source,1);free(copy);return 0;}
  if(w->data_source)DESTROY(w->data_source,1);
  free(w->clipboard);w->clipboard=copy;w->clipboard_len=w->used;w->data_source=source;
  REQUEST(source,0,clipboard_mime(1));REQUEST(source,0,clipboard_mime(2));
  REQUEST(w->data_device,1,source,w->clipboard_serial);
  int flushed=wl_display_flush(w->display);return flushed>=0||errno==EAGAIN;
}
uint32_t tlgp_native_clipboard_read(uint32_t id){
  Window*w=get(id);if(!w||!w->data_device)return UINT32_MAX;
  if(w->data_source&&w->clipboard){
    if(!tlgp_native_stage_reset(id))return UINT32_MAX;
    memcpy(w->source,w->clipboard,w->clipboard_len+1);w->used=w->clipboard_len;return (uint32_t)w->used;
  }
  if(!w->data_offer||!w->offer_mime)return UINT32_MAX;
  int fds[2];if(pipe(fds))return UINT32_MAX;
  if(fcntl(fds[0],F_SETFL,O_NONBLOCK)<0){close(fds[0]);close(fds[1]);return UINT32_MAX;}
  char*copy=malloc(MAX_SOURCE+1);if(!copy){close(fds[0]);close(fds[1]);return UINT32_MAX;}
  REQUEST(w->data_offer,1,clipboard_mime(w->offer_mime),fds[1]);close(fds[1]);
  int flushed=wl_display_flush(w->display);
  if(flushed<0&&errno==EAGAIN){struct pollfd output={wl_display_get_fd(w->display),POLLOUT,0};if(poll(&output,1,50)>0)flushed=wl_display_flush(w->display);}
  size_t used=0;int ok=0;uint64_t deadline=clip_clock()+500;
  while(flushed>=0&&clip_clock()<deadline&&used<=MAX_SOURCE){
    ssize_t n=read(fds[0],copy+used,MAX_SOURCE+1-used);
    if(n==0){ok=1;break;}if(n>0){used+=(size_t)n;continue;}if(errno==EINTR)continue;
    if(errno!=EAGAIN&&errno!=EWOULDBLOCK)break;
    struct pollfd input={fds[0],POLLIN,0};if(poll(&input,1,25)<0&&errno!=EINTR)break;
  }
  close(fds[0]);if(!ok||used>MAX_SOURCE||memchr(copy,0,used)||!tlgp_native_stage_reset(id)){free(copy);return UINT32_MAX;}
  memcpy(w->source,copy,used);w->source[used]=0;w->used=used;free(copy);return (uint32_t)used;
}
uint32_t tlgp_native_clipboard_byte(uint32_t id,uint32_t at){Window*w=get(id);return w&&at<w->used?(unsigned char)w->source[at]:0;}

uint32_t tlgp_native_font(uint32_t id){
  Window*w=get(id);if(!w||!w->source||!w->used||w->used>=sizeof(w->family))return 0;
  memcpy(w->family,w->source,w->used+1);return 1;
}
static TextCache *text_texture(Window*w,int width,int height,int size){
  TextCache *slot=NULL;
  for(int i=0;i<TEXT_CACHE;i++){
    TextCache*c=&w->text_cache[i];
    if(c->texture&&c->w==width&&c->h==height&&c->size==size&&c->align==w->text_align&&c->valign==w->text_valign&&!strcmp(c->family,w->family)&&!strcmp(c->text,w->source)){
      c->used=++w->text_clock;return c;
    }
    if(!slot||!c->texture||c->used<slot->used)slot=c;
  }
  cairo_surface_t *surface=cairo_image_surface_create(2,width,height);
  if(!surface||cairo_surface_status(surface)){if(surface)cairo_surface_destroy(surface);return NULL;}
  cairo_t *cr=cairo_create(surface);
  if(!cr||cairo_status(cr)){if(cr)cairo_destroy(cr);cairo_surface_destroy(surface);return NULL;}
  PangoLayout*layout=pango_cairo_create_layout(cr);
  PangoFontDescription*font=pango_font_description_from_string(w->family);
  if(!layout||!font){if(layout)g_object_unref(layout);if(font)pango_font_description_free(font);cairo_destroy(cr);cairo_surface_destroy(surface);return NULL;}
  pango_font_description_set_absolute_size(font,size*1024.0);
  pango_layout_set_font_description(layout,font);
  pango_layout_set_text(layout,w->source,(int)w->used);
  pango_layout_set_width(layout,width*1024);
  pango_layout_set_alignment(layout,w->text_align);
  pango_layout_set_single_paragraph_mode(layout,1);
  pango_layout_set_ellipsize(layout,3);
  if(w->text_valign){int line=0;pango_layout_get_pixel_size(layout,NULL,&line);cairo_move_to(cr,0,(height-line)/2.0);}
  cairo_set_source_rgba(cr,1,1,1,1);pango_cairo_show_layout(cr,layout);
  cairo_surface_flush(surface);
  char *copy=strdup(w->source);
  if(!copy){g_object_unref(layout);pango_font_description_free(font);cairo_destroy(cr);cairo_surface_destroy(surface);return NULL;}
  if(slot->texture)glDeleteTextures(1,&slot->texture);
  free(slot->text);memset(slot,0,sizeof(*slot));
  glGenTextures(1,&slot->texture);glBindTexture(GL_TEXTURE_2D,slot->texture);
  glTexParameteri(GL_TEXTURE_2D,GL_TEXTURE_MIN_FILTER,GL_LINEAR);glTexParameteri(GL_TEXTURE_2D,GL_TEXTURE_MAG_FILTER,GL_LINEAR);glTexParameteri(GL_TEXTURE_2D,GL_TEXTURE_WRAP_S,GL_CLAMP_TO_EDGE);glTexParameteri(GL_TEXTURE_2D,GL_TEXTURE_WRAP_T,GL_CLAMP_TO_EDGE);
  /* Cairo A8 stride is rounded to four bytes, matching default unpack alignment. */
  glTexImage2D(GL_TEXTURE_2D,0,GL_ALPHA,width,height,0,GL_ALPHA,GL_UNSIGNED_BYTE,cairo_image_surface_get_data(surface));
  slot->text=copy;strcpy(slot->family,w->family);slot->w=width;slot->h=height;slot->size=size;slot->align=w->text_align;slot->valign=w->text_valign;slot->used=++w->text_clock;
  g_object_unref(layout);pango_font_description_free(font);cairo_destroy(cr);cairo_surface_destroy(surface);
  if(glGetError()){glDeleteTextures(1,&slot->texture);free(slot->text);memset(slot,0,sizeof(*slot));return NULL;}
  return slot;
}
/* Same font and paragraph settings as the actual glyph texture. */
uint32_t tlgp_native_text_width(uint32_t id,uint32_t size){
  Window*w=get(id);if(!w||!w->source||size<7||size>112)return UINT32_MAX;
  cairo_surface_t*surface=cairo_image_surface_create(2,1,1);
  if(!surface||cairo_surface_status(surface)){if(surface)cairo_surface_destroy(surface);return UINT32_MAX;}
  cairo_t*cr=cairo_create(surface);
  if(!cr||cairo_status(cr)){if(cr)cairo_destroy(cr);cairo_surface_destroy(surface);return UINT32_MAX;}
  PangoLayout*layout=pango_cairo_create_layout(cr);
  PangoFontDescription*font=pango_font_description_from_string(w->family);
  int width=-1;
  if(layout&&font){
    pango_font_description_set_absolute_size(font,size*1024.0);
    pango_layout_set_font_description(layout,font);
    pango_layout_set_text(layout,w->source,(int)w->used);
    pango_layout_set_single_paragraph_mode(layout,1);
    pango_layout_get_pixel_size(layout,&width,NULL);
  }
  if(font)pango_font_description_free(font);
  if(layout)g_object_unref(layout);
  cairo_destroy(cr);cairo_surface_destroy(surface);
  return width>=0?(uint32_t)width:UINT32_MAX;
}

uint32_t tlgp_native_text(uint32_t id,uint32_t x,uint32_t y,uint32_t width,uint32_t height,uint32_t size,uint32_t rgba){
  Window*w=get(id);if(!w||(!w->vk&&!active(w))||!w->source||width>MAX_SIZE||height>MAX_SIZE||x>MAX_SIZE||y>MAX_SIZE||size<7||size>112)return 0;
  if(!width||!height||!w->used)return 1;
  if(height>size*2){if(w->text_valign)y+=(height-size*2)/2;height=size*2;}
  if(w->vk)return vk_text(w,x,y,width,height,size,rgba);
  TextCache *cache=text_texture(w,width,height,size);if(!cache){fail(w,"text shaping or glyph texture upload failed");return 0;}
  glViewport(0,0,w->width,w->height);glUseProgram(w->text_program);
  glActiveTexture(GL_TEXTURE0);glBindTexture(GL_TEXTURE_2D,cache->texture);glUniform1i(glGetUniformLocation(w->text_program,"glyphs"),0);
  glUniform2f(glGetUniformLocation(w->text_program,"resolution"),w->width,w->height);
  glUniform4f(glGetUniformLocation(w->text_program,"rect"),x,y,width,height);color_uniform(w->text_program,"color",rgba);
  static const GLfloat vertices[]={0,0,1,0,0,1,1,1};
  glEnable(GL_BLEND);glBlendFunc(GL_SRC_ALPHA,GL_ONE_MINUS_SRC_ALPHA);glEnableVertexAttribArray(0);glVertexAttribPointer(0,2,GL_FLOAT,0,0,vertices);glDrawArrays(GL_TRIANGLE_STRIP,0,4);
  return glGetError()==0;
}

uint32_t tlgp_native_renderer_byte(uint32_t id,uint32_t index){Window*w=get(id);if(w&&w->vk){const char*s=w->vk->renderer;return index<strlen(s)?(unsigned char)s[index]:0;}if(!active(w))return 0;const char*s=(const char*)glGetString(GL_RENDERER);return s&&index<strlen(s)?(unsigned char)s[index]:0;}

uint32_t tlgp_native_vsync(uint32_t id,uint32_t enabled){Window*w=get(id);if(w&&w->vk&&enabled<=1){if(w->vk->vsync!=(int)enabled){w->vk->vsync=enabled;w->vk->dirty=1;}return 1;}return enabled<=1&&active(w)&&eglSwapInterval(w->ed,enabled);}
uint32_t tlgp_native_parameter(uint32_t id,uint32_t index,float value){Window*w=get(id);if(!w||index>=8||!isfinite(value))return 0;w->parameters[index]=value;return 1;}

// Explicit headless framebuffer capture for visual verification.
uint32_t tlgp_capture_ppm(uint32_t id,const char *path){
  Window*w=get(id);if(!w||w->vk||!active(w)||!path)return 0;
  size_t stride=(size_t)w->width*4,n=stride*(size_t)w->height;
  unsigned char *data=malloc(n);if(!data)return 0;
  glReadPixels(0,0,w->width,w->height,GL_RGBA,GL_UNSIGNED_BYTE,data);
  if(glGetError()){free(data);return 0;}
  FILE*f=fopen(path,"wb");if(!f){free(data);return 0;}
  int ok=fprintf(f,"P6\n%d %d\n255\n",w->width,w->height)>0;
  for(int y=w->height-1;y>=0&&ok;y--)for(int x=0;x<w->width;x++)
    if(fwrite(data+(size_t)y*stride+(size_t)x*4,1,3,f)!=3){ok=0;break;}
  free(data);return fclose(f)==0&&ok;
}

uint32_t tlgp_native_text_centered(uint32_t id,uint32_t x,uint32_t y,uint32_t width,uint32_t height,uint32_t size,uint32_t rgba){Window*w=get(id);if(!w)return 0;w->text_align=1;uint32_t ok=tlgp_native_text(id,x,y,width,height,size,rgba);w->text_align=0;return ok;}

uint32_t tlgp_native_text_box(uint32_t id,uint32_t x,uint32_t y,uint32_t width,uint32_t height,uint32_t size,uint32_t rgba,uint32_t align){
  Window*w=get(id);if(!w||align>2)return 0;
  w->text_align=(int)align;w->text_valign=1;
  uint32_t ok=tlgp_native_text(id,x,y,width,height,size,rgba);
  w->text_align=0;w->text_valign=0;return ok;
}
uint32_t tlgp_native_text_right(uint32_t id,uint32_t x,uint32_t y,uint32_t width,uint32_t height,uint32_t size,uint32_t rgba){Window*w=get(id);if(!w)return 0;w->text_align=2;uint32_t ok=tlgp_native_text(id,x,y,width,height,size,rgba);w->text_align=0;return ok;}

// Trusted inline SVG. No base URI is supplied for resolving adjacent files.
// The existing per-window LRU owns the textures. Size -1 distinguishes icons.
typedef struct { double x,y,width,height; } SvgViewport;
static TextCache *svg_texture(Window *w,int width,int height){
  TextCache *slot=NULL;
  for(int i=0;i<TEXT_CACHE;i++){
    TextCache *c=&w->text_cache[i];
    if(c->texture && c->size==-1 && c->w==width && c->h==height && !strcmp(c->text,w->source)){
      c->used=++w->text_clock;
      return c;
    }
    if(!slot || c->used<slot->used)slot=c;
  }
  static void *lib;
  if(!lib)lib=dlopen("librsvg-2.so.2",RTLD_LOCAL|RTLD_NOW);
  if(!lib)return NULL;
  void *(*load)(const unsigned char*,size_t,void*)=dlsym(lib,"rsvg_handle_new_from_data");
  int (*render)(void*,cairo_t*,const SvgViewport*,void*)=dlsym(lib,"rsvg_handle_render_document");
  if(!load || !render)return NULL;
  void *doc=load((const unsigned char*)w->source,w->used,NULL);
  if(!doc)return NULL;
  cairo_surface_t *s=cairo_image_surface_create(0,width,height);
  cairo_t *cr=cairo_create(s);
  SvgViewport viewport={0,0,width,height};
  int ok=render(doc,cr,&viewport,NULL) && !cairo_status(cr) && !cairo_surface_status(s);
  g_object_unref(doc);
  cairo_destroy(cr);
  cairo_surface_flush(s);
  char *key=ok?strdup(w->source):NULL;
  if(!key){cairo_surface_destroy(s);return NULL;}
  GLuint tex=0;
  glGenTextures(1,&tex);
  glBindTexture(GL_TEXTURE_2D,tex);
  glTexParameteri(GL_TEXTURE_2D,GL_TEXTURE_MIN_FILTER,GL_LINEAR);
  glTexParameteri(GL_TEXTURE_2D,GL_TEXTURE_MAG_FILTER,GL_LINEAR);
  glTexParameteri(GL_TEXTURE_2D,GL_TEXTURE_WRAP_S,GL_CLAMP_TO_EDGE);
  glTexParameteri(GL_TEXTURE_2D,GL_TEXTURE_WRAP_T,GL_CLAMP_TO_EDGE);
  glTexImage2D(GL_TEXTURE_2D,0,GL_RGBA,width,height,0,GL_RGBA,GL_UNSIGNED_BYTE,cairo_image_surface_get_data(s));
  cairo_surface_destroy(s);
  if(glGetError()){glDeleteTextures(1,&tex);free(key);return NULL;}
  if(slot->texture)glDeleteTextures(1,&slot->texture);
  free(slot->text);
  *slot=(TextCache){.texture=tex,.text=key,.w=width,.h=height,.size=-1,.used=++w->text_clock};
  return slot;
}

uint32_t tlgp_native_svg(uint32_t id,uint32_t x,uint32_t y,uint32_t width,uint32_t height,uint32_t tint,uint32_t symbolic){
  Window *w=get(id);
  if(!w||w->vk||!active(w)||!w->source||!w->used||!width||!height||
     width>512||height>512||x>MAX_SIZE||y>MAX_SIZE)return 0;
  glActiveTexture(GL_TEXTURE0);
  TextCache *c=svg_texture(w,width,height);
  if(!c)return 0;
  if(!w->svg_program)w->svg_program=program(w,
    "precision mediump float; varying vec2 uv; uniform sampler2D icon; uniform vec4 color; uniform int mask;"
    "void main(){vec4 p=texture2D(icon,uv).bgra;gl_FragColor=mask==1?vec4(color.rgb,1.)*color.a*p.a:p;}");
  GLuint p=w->svg_program;
  if(!p)return 0;
  glViewport(0,0,w->width,w->height);
  glUseProgram(p);
  glBindTexture(GL_TEXTURE_2D,c->texture);
  glUniform1i(glGetUniformLocation(p,"icon"),0);
  glUniform1i(glGetUniformLocation(p,"mask"),symbolic);
  glUniform2f(glGetUniformLocation(p,"resolution"),w->width,w->height);
  glUniform4f(glGetUniformLocation(p,"rect"),x,y,width,height);
  color_uniform(p,"color",tint);
  static const GLfloat vertices[]={0,0,1,0,0,1,1,1};
  glEnable(GL_BLEND);
  glBlendFunc(1,GL_ONE_MINUS_SRC_ALPHA);
  glEnableVertexAttribArray(0);
  glVertexAttribPointer(0,2,GL_FLOAT,0,0,vertices);
  glDrawArrays(GL_TRIANGLE_STRIP,0,4);
  glBlendFunc(GL_SRC_ALPHA,GL_ONE_MINUS_SRC_ALPHA);
  return !glGetError();
}
