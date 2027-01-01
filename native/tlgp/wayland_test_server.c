/* Isolated protocol integration fixture, not a production compositor. */
#include "wayland_abi.h"
#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#include <dlfcn.h>
struct wl_client;
struct wl_resource;
struct wl_global;
struct wl_array { size_t size,alloc; void *data; };
extern const struct wl_interface wl_region_interface,wl_callback_interface;
extern struct wl_display *wl_display_create(void);
extern struct wl_client *wl_client_create(struct wl_display *,int);
extern const char *wl_display_add_socket_auto(struct wl_display *);
extern void wl_display_run(struct wl_display *);
extern void wl_display_destroy(struct wl_display *);
extern void wl_display_terminate(struct wl_display *);
extern int wl_display_init_shm(struct wl_display *);
extern uint32_t wl_display_next_serial(struct wl_display *);
extern struct wl_global *wl_global_create(struct wl_display *,const struct wl_interface *,int,void*,void(*)(struct wl_client*,void*,uint32_t,uint32_t));
extern struct wl_resource *wl_resource_create(struct wl_client *,const struct wl_interface *,int,uint32_t);
extern void wl_resource_set_implementation(struct wl_resource *,const void *,void *,void(*)(struct wl_resource*));
extern void wl_resource_destroy(struct wl_resource *);
extern void *wl_resource_get_user_data(struct wl_resource *);
extern struct wl_client *wl_resource_get_client(struct wl_resource *);
extern void wl_resource_post_event(struct wl_resource *,uint32_t,...);
extern void wl_client_post_no_memory(struct wl_client *);
static struct wl_display *display;
static struct wl_resource *pointers[16],*keyboard,*clipboard_device;
static struct wl_resource *client_pointer(struct wl_client*c){for(unsigned i=0;i<16;i++)if(pointers[i]&&wl_resource_get_client(pointers[i])==c)return pointers[i];return NULL;}
static unsigned surface_count;
static int stagger_close;
static unsigned forced_decoration;
static FILE*clipboard_capture;
static int clipboard_mode,clipboard_sent;
static int keyboard_enabled,keyboard_tab,fixture_scroll;
static int fixture_width=96,fixture_height=64,click_x=24,click_y=32,close_frame=2;
typedef struct {struct wl_resource *surface,*xdg,*top,*buffer,*callback,*decoration;int configured,acked,frames,entered;unsigned ordinal,decoration_mode;} Surface;
static void destroy_req(struct wl_client*c,struct wl_resource*r){(void)c;wl_resource_destroy(r);}
static void region_rect(struct wl_client*c,struct wl_resource*r,int32_t x,int32_t y,int32_t w,int32_t h){(void)c;(void)r;(void)x;(void)y;(void)w;(void)h;}
static void (*region_impl[])(void)={(void(*)(void))destroy_req,(void(*)(void))region_rect,(void(*)(void))region_rect};
static void attach(struct wl_client*c,struct wl_resource*r,struct wl_resource*b,int32_t x,int32_t y){(void)c;(void)x;(void)y;Surface*s=wl_resource_get_user_data(r);s->buffer=b;}
static void damage(struct wl_client*c,struct wl_resource*r,int32_t x,int32_t y,int32_t w,int32_t h){region_rect(c,r,x,y,w,h);}
static void frame(struct wl_client*c,struct wl_resource*r,uint32_t id){Surface*s=wl_resource_get_user_data(r);s->callback=wl_resource_create(c,&wl_callback_interface,1,id);}
static void region(struct wl_client*c,struct wl_resource*r,struct wl_resource*b){(void)c;(void)r;(void)b;}
static void offer_accept(struct wl_client*c,struct wl_resource*r,uint32_t serial,const char*mime){(void)c;(void)r;(void)serial;(void)mime;}
static void offer_receive(struct wl_client*c,struct wl_resource*r,const char*mime,int fd){
 (void)c;(void)r;(void)mime;const char*text="clipboard external";size_t n=strlen(text);if(write(fd,text,n)!=(ssize_t)n)fprintf(stderr,"ERROR clipboard receive\n");close(fd);
}
static void(*offer_impl[])(void)={(void(*)(void))offer_accept,(void(*)(void))offer_receive,(void(*)(void))destroy_req};
static void clipboard_offer(struct wl_client*c){
 if(!clipboard_device)return;
 struct wl_resource*offer=wl_resource_create(c,&wl_data_offer_interface,1,0);
 wl_resource_set_implementation(offer,offer_impl,NULL,NULL);
 wl_resource_post_event(clipboard_device,0,offer);wl_resource_post_event(offer,0,"text/plain;charset=utf-8");wl_resource_post_event(clipboard_device,5,offer);
}
static void source_offer(struct wl_client*c,struct wl_resource*r,const char*mime){(void)c;(void)r;(void)mime;}
static void(*source_impl[])(void)={(void(*)(void))source_offer,(void(*)(void))destroy_req};
static void create_source(struct wl_client*c,struct wl_resource*r,uint32_t id){(void)r;struct wl_resource*s=wl_resource_create(c,&wl_data_source_interface,1,id);wl_resource_set_implementation(s,source_impl,NULL,NULL);}
static void start_drag(struct wl_client*c,struct wl_resource*r,struct wl_resource*s,struct wl_resource*o,struct wl_resource*i,uint32_t serial){(void)c;(void)r;(void)s;(void)o;(void)i;(void)serial;}
static void set_selection(struct wl_client*c,struct wl_resource*r,struct wl_resource*source,uint32_t serial){
 (void)c;(void)r;if(!source||!serial)return;
 if(clipboard_capture)fclose(clipboard_capture);
 clipboard_capture=tmpfile();if(clipboard_capture)wl_resource_post_event(source,1,"text/plain;charset=utf-8",fileno(clipboard_capture));
}
static void(*data_device_impl[])(void)={(void(*)(void))start_drag,(void(*)(void))set_selection};
static void get_data_device(struct wl_client*c,struct wl_resource*r,uint32_t id,struct wl_resource*seat){
 (void)r;(void)seat;clipboard_device=wl_resource_create(c,&wl_data_device_interface,1,id);wl_resource_set_implementation(clipboard_device,data_device_impl,NULL,NULL);
}
static void(*manager_impl[])(void)={(void(*)(void))create_source,(void(*)(void))get_data_device};
static void manager_bind(struct wl_client*c,void*d,uint32_t version,uint32_t id){(void)d;(void)version;struct wl_resource*r=wl_resource_create(c,&wl_data_device_manager_interface,1,id);wl_resource_set_implementation(r,manager_impl,NULL,NULL);}
static void commit(struct wl_client*c,struct wl_resource*r){
 (void)c;Surface*s=wl_resource_get_user_data(r);
 if(s->xdg&&s->top&&!s->configured){if(s->decoration)wl_resource_post_event(s->decoration,0,forced_decoration?forced_decoration:(s->decoration_mode?s->decoration_mode:2u));struct wl_array states={0,0,NULL};wl_resource_post_event(s->top,0,fixture_width,fixture_height,&states);wl_resource_post_event(s->xdg,0,wl_display_next_serial(display));s->configured=1;fprintf(stderr,"configure\n");}
 if(s->buffer){
  if(!s->acked){fprintf(stderr,"ERROR buffer before ack\n");wl_display_terminate(display);return;}
  s->frames++;fprintf(stderr,"frame %d\n",s->frames);
  if(clipboard_mode&&s->frames==1)clipboard_offer(c);
  if(clipboard_capture&&!clipboard_sent){char text[128];if(fseek(clipboard_capture,0,SEEK_SET)==0){size_t n=fread(text,1,sizeof(text)-1,clipboard_capture);text[n]=0;if(!strcmp(text,"Привіт")){clipboard_sent=1;fprintf(stderr,"clipboard sent\n");}clearerr(clipboard_capture);}}
  if(keyboard&&!s->entered){struct wl_array keys={0,0,NULL};uint32_t serial=wl_display_next_serial(display);wl_resource_post_event(keyboard,1,serial,r,&keys);wl_resource_post_event(keyboard,4,serial,0u,0u,0u,0u);if(keyboard_tab){wl_resource_post_event(keyboard,3,serial,0u,15u,1u);wl_resource_post_event(keyboard,3,serial,0u,15u,0u);}wl_resource_post_event(keyboard,3,serial,1u,30u,1u);wl_resource_post_event(keyboard,3,serial,2u,30u,0u);wl_resource_post_event(keyboard,4,serial,0u,0u,0u,1u);wl_resource_post_event(keyboard,3,serial,3u,30u,1u);wl_resource_post_event(keyboard,3,serial,4u,30u,0u);}
  struct wl_resource*pointer=client_pointer(c);
  if(pointer&&!s->entered){uint32_t serial=wl_display_next_serial(display);wl_resource_post_event(pointer,0,serial,r,(click_x-4)*256,(click_y-2)*256);wl_resource_post_event(pointer,2,4,click_x*256,click_y*256);if(fixture_scroll)wl_resource_post_event(pointer,4,4u,0u,2560);wl_resource_post_event(pointer,3,serial,5,272,1);wl_resource_post_event(pointer,3,wl_display_next_serial(display),6,272,0);s->entered=1;}
  wl_resource_post_event(s->buffer,0);s->buffer=NULL;
  if(stagger_close)fprintf(stderr,"surface %u frame %d\n",s->ordinal,s->frames);
  if(s->frames==close_frame+(stagger_close?(int)s->ordinal*3:0))wl_resource_post_event(s->top,1);
 }
 if(s->callback){wl_resource_post_event(s->callback,0,16*s->frames);wl_resource_destroy(s->callback);s->callback=NULL;}
}
static void (*surface_impl[])(void)={(void(*)(void))destroy_req,(void(*)(void))attach,(void(*)(void))damage,(void(*)(void))frame,(void(*)(void))region,(void(*)(void))region,(void(*)(void))commit};
static void free_surface(struct wl_resource*r){free(wl_resource_get_user_data(r));}
static void create_surface(struct wl_client*c,struct wl_resource*r,uint32_t id){(void)r;Surface*s=calloc(1,sizeof(*s));if(!s){wl_client_post_no_memory(c);return;}s->ordinal=surface_count++;s->surface=wl_resource_create(c,&wl_surface_interface,1,id);if(!s->surface){free(s);wl_client_post_no_memory(c);return;}wl_resource_set_implementation(s->surface,surface_impl,s,free_surface);}
static void create_region(struct wl_client*c,struct wl_resource*r,uint32_t id){(void)r;struct wl_resource*n=wl_resource_create(c,&wl_region_interface,1,id);wl_resource_set_implementation(n,region_impl,NULL,NULL);}
static void (*compositor_impl[])(void)={(void(*)(void))create_surface,(void(*)(void))create_region};
static void compositor_bind(struct wl_client*c,void*d,uint32_t version,uint32_t id){(void)d;(void)version;struct wl_resource*r=wl_resource_create(c,&wl_compositor_interface,1,id);wl_resource_set_implementation(r,compositor_impl,NULL,NULL);}
static void str_req(struct wl_client*c,struct wl_resource*r,const char*s){(void)c;(void)r;fprintf(stderr,"metadata %s\n",s);}
static void pair_req(struct wl_client*c,struct wl_resource*r,int a,int b){(void)c;(void)r;(void)a;(void)b;}
static void noop(struct wl_client*c,struct wl_resource*r){(void)c;(void)r;}
static void move_req(struct wl_client*c,struct wl_resource*r,struct wl_resource*seat,uint32_t serial){(void)c;(void)r;(void)seat;(void)serial;fprintf(stderr,"move\n");}
static void configure_maximized(struct wl_resource*r,uint32_t maximized){
 Surface*s=wl_resource_get_user_data(r);uint32_t value=1;struct wl_array states={maximized?sizeof(value):0,maximized?sizeof(value):0,maximized?&value:NULL};
 wl_resource_post_event(r,0,fixture_width,fixture_height,&states);wl_resource_post_event(s->xdg,0,wl_display_next_serial(display));
 fprintf(stderr,"maximized %u\n",maximized);
}
static void maximize_req(struct wl_client*c,struct wl_resource*r){(void)c;fprintf(stderr,"maximize\n");configure_maximized(r,1);}
static void restore_req(struct wl_client*c,struct wl_resource*r){(void)c;fprintf(stderr,"restore\n");configure_maximized(r,0);}
static void minimize_req(struct wl_client*c,struct wl_resource*r){(void)c;(void)r;fprintf(stderr,"minimize\n");}
static void (*top_impl[])(void)={(void(*)(void))destroy_req,NULL,(void(*)(void))str_req,(void(*)(void))str_req,NULL,(void(*)(void))move_req,NULL,(void(*)(void))pair_req,(void(*)(void))pair_req,(void(*)(void))maximize_req,(void(*)(void))restore_req,NULL,(void(*)(void))noop,(void(*)(void))minimize_req};
static void get_top(struct wl_client*c,struct wl_resource*r,uint32_t id){Surface*s=wl_resource_get_user_data(r);s->top=wl_resource_create(c,&xdg_toplevel_interface,1,id);wl_resource_set_implementation(s->top,top_impl,s,NULL);}
static void ack(struct wl_client*c,struct wl_resource*r,uint32_t serial){(void)c;(void)serial;Surface*s=wl_resource_get_user_data(r);s->acked=1;fprintf(stderr,"ack\n");}
static void (*xdg_impl[])(void)={(void(*)(void))destroy_req,(void(*)(void))get_top,NULL,(void(*)(void))region_rect,(void(*)(void))ack};
static void get_xdg(struct wl_client*c,struct wl_resource*r,uint32_t id,struct wl_resource*surface){(void)r;Surface*s=wl_resource_get_user_data(surface);s->xdg=wl_resource_create(c,&xdg_surface_interface,1,id);wl_resource_set_implementation(s->xdg,xdg_impl,s,NULL);}
static void pong(struct wl_client*c,struct wl_resource*r,uint32_t serial){(void)c;(void)r;(void)serial;}
static void (*wm_impl[])(void)={(void(*)(void))destroy_req,NULL,(void(*)(void))get_xdg,(void(*)(void))pong};
static void wm_bind(struct wl_client*c,void*d,uint32_t version,uint32_t id){(void)d;(void)version;struct wl_resource*r=wl_resource_create(c,&xdg_wm_base_interface,1,id);wl_resource_set_implementation(r,wm_impl,NULL,NULL);}
static void decoration_mode(struct wl_client*c,struct wl_resource*r,uint32_t mode){(void)c;Surface*s=wl_resource_get_user_data(r);s->decoration_mode=mode;fprintf(stderr,"decoration mode %u\n",mode);}
static void (*decoration_impl[])(void)={(void(*)(void))destroy_req,(void(*)(void))decoration_mode,(void(*)(void))noop};
static void decoration_get(struct wl_client*c,struct wl_resource*r,uint32_t id,struct wl_resource*top){(void)r;Surface*s=wl_resource_get_user_data(top);s->decoration=wl_resource_create(c,&zxdg_toplevel_decoration_v1_interface,1,id);wl_resource_set_implementation(s->decoration,decoration_impl,s,NULL);}
static void (*decoration_manager_impl[])(void)={(void(*)(void))destroy_req,(void(*)(void))decoration_get};
static void decoration_bind(struct wl_client*c,void*d,uint32_t version,uint32_t id){(void)d;(void)version;struct wl_resource*r=wl_resource_create(c,&zxdg_decoration_manager_v1_interface,1,id);wl_resource_set_implementation(r,decoration_manager_impl,NULL,NULL);}
static void set_cursor(struct wl_client*c,struct wl_resource*r,uint32_t serial,struct wl_resource*surf,int32_t x,int32_t y){(void)c;(void)r;(void)serial;(void)surf;(void)x;(void)y;}
static void (*pointer_impl[])(void)={(void(*)(void))set_cursor};
static void pointer_destroy(struct wl_resource*r){for(unsigned i=0;i<16;i++)if(pointers[i]==r)pointers[i]=NULL;}
static void get_pointer(struct wl_client*c,struct wl_resource*r,uint32_t id){(void)r;for(unsigned i=0;i<16;i++)if(!pointers[i]){struct wl_resource*p=wl_resource_create(c,&wl_pointer_interface,1,id);if(!p){wl_client_post_no_memory(c);return;}pointers[i]=p;wl_resource_set_implementation(p,pointer_impl,NULL,pointer_destroy);return;}wl_client_post_no_memory(c);}
struct xkb_names { const char*rules,*model,*layout,*variant,*options; };
static void get_keyboard(struct wl_client*c,struct wl_resource*r,uint32_t id){
 (void)r;keyboard=wl_resource_create(c,&wl_keyboard_interface,1,id);wl_resource_set_implementation(keyboard,NULL,NULL,NULL);
 void*lib=dlopen("libxkbcommon.so.0",RTLD_NOW);if(!lib)return;
 void*(*context)(int)=dlsym(lib,"xkb_context_new");
 void*(*keymap)(void*,const struct xkb_names*,int)=dlsym(lib,"xkb_keymap_new_from_names");
 char*(*string)(void*,int)=dlsym(lib,"xkb_keymap_get_as_string");
 void(*unmap)(void*)=dlsym(lib,"xkb_keymap_unref");void(*uncontext)(void*)=dlsym(lib,"xkb_context_unref");
 if(context&&keymap&&string&&unmap&&uncontext){
  void*ctx=context(0);struct xkb_names names={NULL,NULL,"us,ua",NULL,NULL};void*map=ctx?keymap(ctx,&names,0):NULL;
  if(map){char*text=string(map,1);if(text){FILE*f=tmpfile();if(f){size_t n=strlen(text)+1;if(fwrite(text,1,n,f)==n&&fflush(f)==0&&fseek(f,0,SEEK_SET)==0)wl_resource_post_event(keyboard,0,1u,fileno(f),(uint32_t)n);fclose(f);}free(text);}unmap(map);}if(ctx)uncontext(ctx);
 }
 dlclose(lib);
}
static void (*seat_impl[])(void)={(void(*)(void))get_pointer,(void(*)(void))get_keyboard,NULL};
static void seat_bind(struct wl_client*c,void*d,uint32_t version,uint32_t id){(void)d;(void)version;struct wl_resource*r=wl_resource_create(c,&wl_seat_interface,1,id);wl_resource_set_implementation(r,seat_impl,NULL,NULL);wl_resource_post_event(r,0,keyboard_enabled?3u:1u);}
int main(int argc,char**argv){
 const char*width=getenv("TLGP_FIXTURE_WIDTH"),*height=getenv("TLGP_FIXTURE_HEIGHT");if(width)fixture_width=atoi(width);if(height)fixture_height=atoi(height);
 const char*x=getenv("TLGP_FIXTURE_CLICK_X"),*y=getenv("TLGP_FIXTURE_CLICK_Y"),*frames=getenv("TLGP_FIXTURE_CLOSE_FRAME");if(x)click_x=atoi(x);if(y)click_y=atoi(y);if(frames)close_frame=atoi(frames);
 const char*mode=getenv("TLGP_FIXTURE_DECORATION");if(mode&&(!strcmp(mode,"1")||!strcmp(mode,"2")))forced_decoration=(unsigned)atoi(mode);
 stagger_close=getenv("TLGP_FIXTURE_STAGGER")!=NULL;keyboard_enabled=getenv("TLGP_FIXTURE_KEYBOARD")!=NULL;keyboard_tab=getenv("TLGP_FIXTURE_TAB")!=NULL;fixture_scroll=getenv("TLGP_FIXTURE_SCROLL")!=NULL;clipboard_mode=getenv("TLGP_FIXTURE_CLIPBOARD")!=NULL;
 display=wl_display_create();if(!display)return 1;
 if(wl_display_init_shm(display)<0){perror("wl_display_init_shm");return 3;}
 wl_global_create(display,&wl_compositor_interface,1,NULL,compositor_bind);
 wl_global_create(display,&xdg_wm_base_interface,1,NULL,wm_bind);
 if(!getenv("TLGP_FIXTURE_NO_DECORATION"))wl_global_create(display,&zxdg_decoration_manager_v1_interface,1,NULL,decoration_bind);
 wl_global_create(display,&wl_seat_interface,1,NULL,seat_bind);
 if(clipboard_mode)wl_global_create(display,&wl_data_device_manager_interface,1,NULL,manager_bind);
 if(argc>=2){for(int i=1;i<argc;i++){int fd=atoi(argv[i]);if(fd<3||!wl_client_create(display,fd))return 4;}}
 else {const char*socket=wl_display_add_socket_auto(display);if(!socket){perror("wl_display_add_socket_auto");return 2;}printf("%s\n",socket);fflush(stdout);}
 wl_display_run(display);wl_display_destroy(display);return 0;
}
