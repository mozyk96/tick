#ifndef TLGP_GPU_SELECT_H
#define TLGP_GPU_SELECT_H
#include <dirent.h>
#include <limits.h>
#include <sys/stat.h>
typedef struct {char pci[16],vendor[12],device[12],driver[32],name[100]; int boot,score;} Adapter;
static Adapter adapters[64];
static unsigned adapter_count;
static int gpu_locked, strict_adapter;
static uint32_t gpu_preference;
static char requested_pci[16];
static void read_field(const char *dir,const char *field,char *out,size_t size){
  char path[PATH_MAX];if(snprintf(path,sizeof(path),"%s/%s",dir,field)>=(int)sizeof(path))return;
  FILE *f=fopen(path,"r");if(!f)return;
  if(fgets(out,(int)size,f))out[strcspn(out,"\r\n")]=0;
  fclose(f);
}
static int adapter_cmp(const void *a,const void *b){return strcmp(((const Adapter*)a)->pci,((const Adapter*)b)->pci);}
static void scan_adapters(void){
  if(gpu_locked)return;
  adapter_count=0;DIR*d=opendir("/sys/class/drm");if(!d)return;
  struct dirent*entry;
  while((entry=readdir(d))&&adapter_count<64){
    if(strncmp(entry->d_name,"renderD",7))continue;
    char path[PATH_MAX],resolved[PATH_MAX],driver[PATH_MAX];
    if(snprintf(path,sizeof(path),"/sys/class/drm/%s/device",entry->d_name)>=(int)sizeof(path)||!realpath(path,resolved))continue;
    const char*p=strrchr(resolved,'/');if(!p)continue;p++;
    unsigned domain,bus,slot,func;char extra;
    if(sscanf(p,"%4x:%2x:%2x.%1x%c",&domain,&bus,&slot,&func,&extra)!=4||strlen(p)!=12)continue;
    int seen=0;for(unsigned i=0;i<adapter_count;i++)if(!strcmp(adapters[i].pci,p))seen=1;
    if(seen)continue;
    Adapter*a=&adapters[adapter_count++];memset(a,0,sizeof(*a));memcpy(a->pci,p,12);
    read_field(resolved,"vendor",a->vendor,sizeof(a->vendor));read_field(resolved,"device",a->device,sizeof(a->device));
    char boot[8]={0};read_field(resolved,"boot_vga",boot,sizeof(boot));a->boot=!strcmp(boot,"1");
    if(snprintf(path,sizeof(path),"%s/driver",resolved)<(int)sizeof(path)&&realpath(path,driver)){
      const char*z=strrchr(driver,'/');if(z)snprintf(a->driver,sizeof(a->driver),"%.31s",z+1);
    }
    /* Policy is a preference, not a benchmark. NVIDIA PCI devices are
       generally discrete; an Intel/AMD device with boot_vga is preferred for low. */
    a->score=(!strcmp(a->vendor,"0x10de")?30:0)+(a->boot?0:10);
    char name[100];snprintf(name,sizeof(name),"%.12s %.11s:%.11s %.31s%s",a->pci,a->vendor,a->device,a->driver,a->boot?" boot":"");
    memcpy(a->name,name,strlen(name)+1);
  }
  closedir(d);qsort(adapters,adapter_count,sizeof(adapters[0]),adapter_cmp);
}
uint32_t tlgp_native_adapter_count(void){if(!on_thread())return 0;scan_adapters();return adapter_count;}
uint32_t tlgp_native_adapter_byte(uint32_t index,uint32_t offset){
  if(!on_thread()||index>=adapter_count)return 0;
  const char*s=adapters[index].name;return offset<strlen(s)?(unsigned char)s[offset]:0;
}
static int same_gpu_selection(uint32_t policy,uint32_t index){
  return policy==gpu_preference&&(policy!=3||(index<adapter_count&&strict_adapter&&!strcmp(requested_pci,adapters[index].pci)));
}
uint32_t tlgp_native_gpu_select(uint32_t policy,uint32_t index){
  if(!on_thread())return 0;
  if(gpu_locked){if(same_gpu_selection(policy,index))return 1;fail(NULL,"GPU selection must happen before the first GPU window; restart to change adapter");return 0;}
  if(policy>3){fail(NULL,"unknown GPU preference");return 0;}
  scan_adapters();
  gpu_preference=policy;
  strict_adapter=0;
  if(policy==0)return 1;
  if(!adapter_count){if(policy==3){fail(NULL,"no PCI render adapter found");return 0;}return 1;}
  if(policy!=3&&adapter_count==1)return 1;
  if(policy==3&&index>=adapter_count){fail(NULL,"GPU index is out of range");return 0;}
  if(policy!=3){
    index=0;for(unsigned i=1;i<adapter_count;i++)
      if((policy==1&&adapters[i].score<adapters[index].score)||(policy==2&&adapters[i].score>adapters[index].score))index=i;
  }
  Adapter*a=&adapters[index];char prime[32];
  if(policy==3&&!strcmp(a->driver,"nvidia")){
    unsigned n=0;for(unsigned i=0;i<adapter_count;i++)if(!strcmp(adapters[i].driver,"nvidia"))n++;
    if(n>1){fail(NULL,"exact selection among multiple proprietary NVIDIA GPUs is unavailable");return 0;}
  }
  snprintf(prime,sizeof(prime),"pci-%.12s",a->pci);
  for(char*p=prime;*p;p++)if(*p==':'||*p=='.')*p='_';
  if(setenv("DRI_PRIME",prime,1)){fail(NULL,"could not set Mesa GPU preference");return 0;}
  if(!strcmp(a->driver,"nvidia")){
    if(setenv("__NV_PRIME_RENDER_OFFLOAD","1",1)){fail(NULL,"could not set NVIDIA offload preference");return 0;}
  }else if(unsetenv("__NV_PRIME_RENDER_OFFLOAD")){fail(NULL,"could not clear NVIDIA offload preference");return 0;}
  strict_adapter=policy==3;
  memcpy(requested_pci,a->pci,sizeof(requested_pci));
  return 1;
}
uint32_t tlgp_native_gpu_select_backend(uint32_t policy,uint32_t index,uint32_t backend){
  if(backend!=2)return tlgp_native_gpu_select(policy,index);
  if(!on_thread()||policy>3)return 0;
  if(gpu_locked){if(same_gpu_selection(policy,index))return 1;fail(NULL,"GPU selection must happen before the first GPU window; restart to change adapter");return 0;}
  scan_adapters();
  if(policy==3&&index>=adapter_count){fail(NULL,"GPU index is out of range");return 0;}
  gpu_preference=policy;strict_adapter=policy==3;
  if(strict_adapter)memcpy(requested_pci,adapters[index].pci,sizeof(requested_pci));
  return 1;
}
static int verify_adapter(EGLDisplay display){
  if(!strict_adapter)return 1;
  typedef EGLBoolean (*QueryDisplay)(EGLDisplay,EGLint,intptr_t*);
  typedef const char *(*QueryDevice)(void*,EGLint);
  QueryDisplay qd=(QueryDisplay)eglGetProcAddress("eglQueryDisplayAttribEXT");
  QueryDevice qs=(QueryDevice)eglGetProcAddress("eglQueryDeviceStringEXT");
  intptr_t device=0;
  if(!qd||!qs||!qd(display,0x322c,&device)||!device)return 0;
  const char*node=qs((void*)device,0x3377);
  if(!node)node=qs((void*)device,0x3233);
  if(!node||strncmp(node,"/dev/dri/",9)||strchr(node+9,'/'))return 0;
  char path[PATH_MAX],resolved[PATH_MAX];
  if(snprintf(path,sizeof(path),"/sys/class/drm/%s/device",node+9)>=(int)sizeof(path)||!realpath(path,resolved))return 0;
  const char*p=strrchr(resolved,'/');return p&&!strcmp(p+1,requested_pci);
}
#endif
