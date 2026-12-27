#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include "vulkan_shaders.h"
#include "vulkan_builtin_spv.h"
#include "vendor/vulkan/vulkan_core.h"

static int shader(const char*source){
    char error[4096];size_t n=0;
    uint32_t*words=vk_compile_words(source,&n,error,sizeof(error));
    if(!words){fprintf(stderr,"%s\n",error);return 0;}
    int ok=n>=20&&n%4==0&&words[0]==0x07230203;
    printf("SPIR-V %zu bytes\n",n);free(words);return ok;
}
int main(void){
    if(!shader(NULL)||tlgp_builtin_spv[0]!=0x07230203)return 1;
    FILE*f=fopen("examples/aurora.glsl","r");if(!f)return 2;
    char source[65536]={0};fread(source,1,sizeof(source)-1,f);fclose(f);
    if(!shader(source)||!shader("precision mediump float; varying vec2 uv; uniform sampler2D backdrop; void main(){gl_FragColor=texture2D(backdrop,uv);}"))return 3;
    char err[4096];size_t n;uint32_t*bad=vk_compile_words("not a valid shader",&n,err,sizeof(err));if(bad||!err[0]){free(bad);return 4;}
    bad=vk_compile_words("uniform float arbitrary; void main() {}",&n,err,sizeof(err));if(bad||!err[0]){free(bad);return 5;}
    VkApplicationInfo app={.sType=VK_STRUCTURE_TYPE_APPLICATION_INFO,.apiVersion=VK_API_VERSION_1_1};
    VkInstanceCreateInfo ci={.sType=VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO,.pApplicationInfo=&app};VkInstance instance=VK_NULL_HANDLE;
    VkResult r=vkCreateInstance(&ci,NULL,&instance);
    if(r==VK_ERROR_INCOMPATIBLE_DRIVER){puts("Vulkan loader has no compatible ICD");return 77;}
    if(r!=VK_SUCCESS){fprintf(stderr,"vkCreateInstance: %d\n",r);return 6;}
    uint32_t count=0;r=vkEnumeratePhysicalDevices(instance,&count,NULL);vkDestroyInstance(instance,NULL);
    if(r!=VK_SUCCESS)return 7;
    if(!count){puts("Vulkan loader reported no physical devices");return 77;}
    printf("%u Vulkan physical devices\n",count);return 0;
}
