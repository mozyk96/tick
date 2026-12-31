#ifndef TLGP_WAYLAND_ABI_H
#define TLGP_WAYLAND_ABI_H
/* ABI subset of libwayland-client and stable xdg-shell v1.
   Uses system libraries; no bundled compositor or replacement graphics driver. */
#include <stdint.h>
#include <stddef.h>
struct wl_proxy;
struct wl_display;
struct wl_array { size_t size,alloc; void *data; };
struct wl_interface;
struct wl_message { const char *name, *signature; const struct wl_interface **types; };
struct wl_interface { const char *name; int version, method_count; const struct wl_message *methods; int event_count; const struct wl_message *events; };
extern const struct wl_interface wl_registry_interface, wl_compositor_interface, wl_surface_interface, wl_seat_interface, wl_pointer_interface, wl_keyboard_interface;
extern const struct wl_interface wl_data_device_manager_interface, wl_data_device_interface, wl_data_source_interface, wl_data_offer_interface;
extern struct wl_display *wl_display_connect(const char *);
extern void wl_display_disconnect(struct wl_display *);
extern int wl_display_roundtrip(struct wl_display *);
extern int wl_display_dispatch_pending(struct wl_display *);
extern int wl_display_prepare_read(struct wl_display *);
extern int wl_display_read_events(struct wl_display *);
extern void wl_display_cancel_read(struct wl_display *);
extern int wl_display_flush(struct wl_display *);
extern int wl_display_get_fd(struct wl_display *);
extern void *wl_proxy_marshal_flags(struct wl_proxy *, uint32_t, const struct wl_interface *, uint32_t, uint32_t, ...);
extern uint32_t wl_proxy_get_version(struct wl_proxy *);
extern int wl_proxy_add_listener(struct wl_proxy *, void (**)(void), void *);
extern void wl_proxy_destroy(struct wl_proxy *);
extern void *wl_egl_window_create(void *, int, int);
extern void wl_egl_window_resize(void *, int, int, int, int);
extern void wl_egl_window_destroy(void *);

#define P(p) ((struct wl_proxy *)(p))
#define V(p) wl_proxy_get_version(P(p))
#define LISTEN(p,l,d) wl_proxy_add_listener(P(p),(void (**)(void))(l),(d))
#define REQUEST(p,op,...) wl_proxy_marshal_flags(P(p),(op),0,V(p),0,##__VA_ARGS__)
#define CREATE(p,op,iface,...) wl_proxy_marshal_flags(P(p),(op),&(iface),V(p),0,##__VA_ARGS__)
#define DESTROY(p,op) wl_proxy_marshal_flags(P(p),(op),0,V(p),1)

/* Stable xdg-shell v1 signatures, kept at v1 to avoid unhandled newer events. */
static const struct wl_interface xdg_wm_base_interface, xdg_surface_interface, xdg_toplevel_interface, xdg_positioner_interface, xdg_popup_interface;
static const struct wl_interface *wm_positioner_types[]={&xdg_positioner_interface};
static const struct wl_interface *wm_surface_types[]={&xdg_surface_interface,&wl_surface_interface};
static const struct wl_message wm_requests[]={{"destroy","",0},{"create_positioner","n",wm_positioner_types},{"get_xdg_surface","no",wm_surface_types},{"pong","u",0}};
static const struct wl_message wm_events[]={{"ping","u",0}};
static const struct wl_interface xdg_wm_base_interface={"xdg_wm_base",1,4,wm_requests,1,wm_events};
static const struct wl_interface *surf_top_types[]={&xdg_toplevel_interface};
static const struct wl_interface *surf_popup_types[]={&xdg_popup_interface,&xdg_surface_interface,&xdg_positioner_interface};
static const struct wl_message surf_requests[]={{"destroy","",0},{"get_toplevel","n",surf_top_types},{"get_popup","n?oo",surf_popup_types},{"set_window_geometry","iiii",0},{"ack_configure","u",0}};
static const struct wl_message surf_events[]={{"configure","u",0}};
static const struct wl_interface xdg_surface_interface={"xdg_surface",1,5,surf_requests,1,surf_events};
static const struct wl_interface *top_parent_types[]={&xdg_toplevel_interface};
static const struct wl_interface *top_seat_types[]={&wl_seat_interface,0,0,0};
static const struct wl_message top_requests[]={{"destroy","",0},{"set_parent","?o",top_parent_types},{"set_title","s",0},{"set_app_id","s",0},{"show_window_menu","ouii",top_seat_types},{"move","ou",top_seat_types},{"resize","ouu",top_seat_types},{"set_max_size","ii",0},{"set_min_size","ii",0},{"set_maximized","",0},{"unset_maximized","",0},{"set_fullscreen","?o",0},{"unset_fullscreen","",0},{"set_minimized","",0}};
static const struct wl_message top_events[]={{"configure","iia",0},{"close","",0}};
static const struct wl_interface xdg_toplevel_interface={"xdg_toplevel",1,14,top_requests,2,top_events};
static const struct wl_interface xdg_positioner_interface={"xdg_positioner",1,0,0,0,0};
static const struct wl_interface xdg_popup_interface={"xdg_popup",1,0,0,0,0};
/* Optional xdg-decoration v1: compositor-owned titlebar and window controls. */
static const struct wl_interface zxdg_toplevel_decoration_v1_interface;
static const struct wl_interface *decoration_get_types[]={&zxdg_toplevel_decoration_v1_interface,&xdg_toplevel_interface};
static const struct wl_message decoration_manager_requests[]={{"destroy","",0},{"get_toplevel_decoration","no",decoration_get_types}};
static const struct wl_interface zxdg_decoration_manager_v1_interface={"zxdg_decoration_manager_v1",1,2,decoration_manager_requests,0,0};
static const struct wl_message decoration_requests[]={{"destroy","",0},{"set_mode","u",0},{"unset_mode","",0}};
static const struct wl_message decoration_events[]={{"configure","u",0}};
static const struct wl_interface zxdg_toplevel_decoration_v1_interface={"zxdg_toplevel_decoration_v1",1,3,decoration_requests,1,decoration_events};
#endif
