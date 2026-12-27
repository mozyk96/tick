#ifndef TLGP_TEXT_ABI_H
#define TLGP_TEXT_ABI_H
/* Opaque system Pango/Cairo APIs: Unicode shaping and glyph alpha masks. */
typedef struct _cairo cairo_t;
typedef struct _cairo_surface cairo_surface_t;
typedef struct _PangoLayout PangoLayout;
typedef struct _PangoFontDescription PangoFontDescription;
extern cairo_surface_t *cairo_image_surface_create(int,int,int);
extern int cairo_surface_status(cairo_surface_t *);
extern cairo_t *cairo_create(cairo_surface_t *);
extern int cairo_status(cairo_t *);
extern void cairo_move_to(cairo_t *,double,double);
extern void cairo_set_source_rgba(cairo_t *,double,double,double,double);
extern void cairo_surface_flush(cairo_surface_t *);
extern unsigned char *cairo_image_surface_get_data(cairo_surface_t *);
extern void cairo_destroy(cairo_t *);
extern void cairo_surface_destroy(cairo_surface_t *);
extern PangoLayout *pango_cairo_create_layout(cairo_t *);
extern void pango_cairo_show_layout(cairo_t *,PangoLayout *);
extern void pango_layout_set_text(PangoLayout *,const char *,int);
extern void pango_layout_set_alignment(PangoLayout *,int);
extern void pango_layout_get_pixel_size(PangoLayout *,int *,int *);
extern void pango_layout_set_width(PangoLayout *,int);
extern void pango_layout_set_single_paragraph_mode(PangoLayout *,int);
extern void pango_layout_set_ellipsize(PangoLayout *,int);
extern void pango_layout_set_font_description(PangoLayout *,const PangoFontDescription *);
extern PangoFontDescription *pango_font_description_new(void);
extern PangoFontDescription *pango_font_description_from_string(const char *);
extern void pango_font_description_set_family(PangoFontDescription *,const char *);
extern void pango_font_description_set_absolute_size(PangoFontDescription *,double);
extern void pango_font_description_free(PangoFontDescription *);
extern void g_object_unref(void *);
#endif
