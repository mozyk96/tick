/* Private installer fonts: no system-wide font installation or registry changes. */
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
static int register_one(const char *path){
    wchar_t wide[4096];
    if(!MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,path,-1,wide,4096))return 0;
    return AddFontResourceExW(wide,FR_PRIVATE,0)>0;
}
#else
#include <dlfcn.h>
static int register_one(const char *path){
    void *lib=dlopen("libfontconfig.so.1",RTLD_NOW|RTLD_LOCAL);
    if(!lib)return 0;
    typedef int (*add_font_fn)(void *,const unsigned char *);
    add_font_fn add=(add_font_fn)dlsym(lib,"FcConfigAppFontAddFile");
    int ok=add&&add(NULL,(const unsigned char *)path);
    dlclose(lib);
    return ok;
}
#endif

uint32_t setup_register_fonts(const char *ui){
    const char *end=ui;
    for(const char *p=ui;*p;p++)if(*p=='/'||*p=='\\')end=p+1;
    size_t length=(size_t)(end-ui);
    const char *names[]={"fonts/DMSans-Regular.ttf","fonts/DMSans-Bold.ttf"};
    if(length>4000)return 0;
    for(unsigned i=0;i<2;i++){
        char path[4096];memcpy(path,ui,length);
        int n=snprintf(path+length,sizeof(path)-length,"%s",names[i]);
        if(n<0||(size_t)n>=sizeof(path)-length||!register_one(path))return 0;
    }
    return 1;
}
