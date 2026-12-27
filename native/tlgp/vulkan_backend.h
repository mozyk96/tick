#ifndef TLGP_VULKAN_BACKEND_H
#define TLGP_VULKAN_BACKEND_H
#include "vendor/vulkan/vulkan_core.h"
#include "vendor/vulkan/vulkan_wayland.h"
#include "vulkan_shaders.h"
#include "vulkan_builtin_spv.h"
#include "mesh_clip.h"

typedef struct { VkBuffer buffer; VkDeviceMemory memory; void *mapped; VkDeviceSize size; } VkStorage;
struct VkState {
    VkInstance instance;
    VkPhysicalDevice physical;
    VkDevice device;
    VkQueue queue;
    uint32_t family;
    VkPhysicalDeviceMemoryProperties memory;
    VkSurfaceKHR surface;
    VkSwapchainKHR swap;
    VkImage *images;
    uint32_t image_count,width,height,bgra,glyph_used;
    VkSemaphore acquired,finished[64];
    VkCommandPool pool;
    VkCommandBuffer cmd;
    VkDescriptorSetLayout set_layout;
    VkDescriptorPool descriptors;
    VkDescriptorSet set;
    VkPipelineLayout pipeline_layout;
    VkPipeline builtin, custom[MAX_SHADERS];
    VkStorage framebuffer,backdrop,glyphs,readback,depth;
    int recording,vsync,dirty,failed;
    char renderer[VK_MAX_PHYSICAL_DEVICE_NAME_SIZE+16];
};
typedef struct {
    float rect[4],color[4],color2[4],frame[4],misc[4],p0[4],p1[4];
    int32_t region[4];
} VkPush;
_Static_assert(sizeof(VkPush)==128,"Vulkan push constant ABI");

static int vk_error(Window*w,const char*name,VkResult result){
    snprintf(w->log,sizeof(w->log),"%s failed (VkResult %d)",name,(int)result);
    return 0;
}
#define VK_CHECK(w,call) do{VkResult result=(call);if(result!=VK_SUCCESS)return vk_error(w,#call,result);}while(0)
static int vk_has_extension(VkPhysicalDevice p,const char*name){
    uint32_t count=0;if(vkEnumerateDeviceExtensionProperties(p,NULL,&count,NULL)!=VK_SUCCESS||count>4096)return 0;
    VkExtensionProperties *extensions=calloc(count,sizeof(*extensions));if(!extensions)return 0;
    int found=0;if(vkEnumerateDeviceExtensionProperties(p,NULL,&count,extensions)==VK_SUCCESS)
        for(uint32_t i=0;i<count;i++)if(!strcmp(extensions[i].extensionName,name))found=1;
    free(extensions);return found;
}
static int vk_queue_family(VkPhysicalDevice physical,VkSurfaceKHR surface,uint32_t*family){
    uint32_t count=0;vkGetPhysicalDeviceQueueFamilyProperties(physical,&count,NULL);
    if(!count||count>256)return 0;
    VkQueueFamilyProperties families[256];vkGetPhysicalDeviceQueueFamilyProperties(physical,&count,families);
    for(uint32_t i=0;i<count;i++){
        if(!(families[i].queueFlags&VK_QUEUE_COMPUTE_BIT)||!families[i].queueCount)continue;
        VkBool32 supported=VK_TRUE;
        if(surface&&vkGetPhysicalDeviceSurfaceSupportKHR(physical,i,surface,&supported)!=VK_SUCCESS)continue;
        if(supported){*family=i;return 1;}
    }
    return 0;
}
static int vk_physical(Window*w){
    VkState*v=w->vk;uint32_t count=0;
    VK_CHECK(w,vkEnumeratePhysicalDevices(v->instance,&count,NULL));
    if(!count||count>128){fail(w,"No Vulkan physical device available");return 0;}
    VkPhysicalDevice devices[128];VK_CHECK(w,vkEnumeratePhysicalDevices(v->instance,&count,devices));
    int best=-10000;
    for(uint32_t i=0;i<count;i++){
        VkPhysicalDevice p=devices[i];VkPhysicalDeviceProperties props;vkGetPhysicalDeviceProperties(p,&props);
        if(props.apiVersion<VK_API_VERSION_1_1||props.limits.maxPushConstantsSize<128||props.limits.maxStorageBufferRange<4096u*4096u*4u)continue;
        if(v->surface&&!vk_has_extension(p,VK_KHR_SWAPCHAIN_EXTENSION_NAME))continue;
        uint32_t family;if(!vk_queue_family(p,v->surface,&family))continue;
        if(strict_adapter){
            if(!vk_has_extension(p,VK_EXT_PCI_BUS_INFO_EXTENSION_NAME))continue;
            VkPhysicalDevicePCIBusInfoPropertiesEXT pci={.sType=VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PCI_BUS_INFO_PROPERTIES_EXT};
            VkPhysicalDeviceProperties2 extended={.sType=VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PROPERTIES_2,.pNext=&pci};
            vkGetPhysicalDeviceProperties2(p,&extended);
            char id[32];snprintf(id,sizeof(id),"%04x:%02x:%02x.%x",pci.pciDomain,pci.pciBus,pci.pciDevice,pci.pciFunction);
            if(strcmp(id,requested_pci))continue;
        }
        int score=10;
        switch(props.deviceType){
            case VK_PHYSICAL_DEVICE_TYPE_DISCRETE_GPU: score=gpu_preference==1?250:400;break;
            case VK_PHYSICAL_DEVICE_TYPE_INTEGRATED_GPU: score=gpu_preference==1?400:250;break;
            case VK_PHYSICAL_DEVICE_TYPE_VIRTUAL_GPU: score=100;break;
            case VK_PHYSICAL_DEVICE_TYPE_CPU: score=0;break;
            default: score=150;
        }
        if(score>best){best=score;v->physical=p;v->family=family;w->accelerated=props.deviceType!=VK_PHYSICAL_DEVICE_TYPE_CPU;
            snprintf(v->renderer,sizeof(v->renderer),"Vulkan: %.255s",props.deviceName);}
    }
    if(!v->physical){fail(w,strict_adapter?"Requested PCI adapter unavailable for Vulkan":"No compatible Vulkan compute/present device");return 0;}
    vkGetPhysicalDeviceMemoryProperties(v->physical,&v->memory);return 1;
}
static void vk_storage_free(VkState*v,VkStorage*s){
    if(s->mapped)vkUnmapMemory(v->device,s->memory);
    if(s->buffer)vkDestroyBuffer(v->device,s->buffer,NULL);
    if(s->memory)vkFreeMemory(v->device,s->memory,NULL);
    memset(s,0,sizeof(*s));
}
static int vk_storage(Window*w,VkStorage*s,VkDeviceSize size,VkBufferUsageFlags usage,VkMemoryPropertyFlags flags){
    VkState*v=w->vk;s->size=size;
    VkBufferCreateInfo info={.sType=VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO,.size=size,.usage=usage,.sharingMode=VK_SHARING_MODE_EXCLUSIVE};
    VK_CHECK(w,vkCreateBuffer(v->device,&info,NULL,&s->buffer));
    VkMemoryRequirements req;vkGetBufferMemoryRequirements(v->device,s->buffer,&req);
    uint32_t type=UINT32_MAX;
    for(uint32_t i=0;i<v->memory.memoryTypeCount;i++)if((req.memoryTypeBits&(1u<<i))&&(v->memory.memoryTypes[i].propertyFlags&flags)==flags){type=i;break;}
    if(type==UINT32_MAX){fail(w,"Required Vulkan memory type not available");return 0;}
    VkMemoryAllocateInfo allocation={.sType=VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO,.allocationSize=req.size,.memoryTypeIndex=type};
    VK_CHECK(w,vkAllocateMemory(v->device,&allocation,NULL,&s->memory));
    VK_CHECK(w,vkBindBufferMemory(v->device,s->buffer,s->memory,0));
    if(flags&VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT)VK_CHECK(w,vkMapMemory(v->device,s->memory,0,size,0,&s->mapped));
    return 1;
}
static VkPipeline vk_pipeline(Window*w,const char*source){
    VkState*v=w->vk;size_t length=sizeof(tlgp_builtin_spv);
    uint32_t*custom=source?vk_compile_words(source,&length,w->log,sizeof(w->log)):NULL;
    const uint32_t*words=source?custom:tlgp_builtin_spv;if(!words)return VK_NULL_HANDLE;
    VkShaderModule module=VK_NULL_HANDLE;
    VkShaderModuleCreateInfo sm={.sType=VK_STRUCTURE_TYPE_SHADER_MODULE_CREATE_INFO,.codeSize=length,.pCode=words};
    VkResult result=vkCreateShaderModule(v->device,&sm,NULL,&module);free(custom);
    if(result!=VK_SUCCESS){vk_error(w,"vkCreateShaderModule",result);return VK_NULL_HANDLE;}
    VkComputePipelineCreateInfo cp={.sType=VK_STRUCTURE_TYPE_COMPUTE_PIPELINE_CREATE_INFO,.layout=v->pipeline_layout,
        .stage={.sType=VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO,.stage=VK_SHADER_STAGE_COMPUTE_BIT,.module=module,.pName="main"}};
    VkPipeline pipeline=VK_NULL_HANDLE;result=vkCreateComputePipelines(v->device,VK_NULL_HANDLE,1,&cp,NULL,&pipeline);
    vkDestroyShaderModule(v->device,module,NULL);if(result!=VK_SUCCESS){vk_error(w,"vkCreateComputePipelines",result);return VK_NULL_HANDLE;}
    return pipeline;
}
static int vk_begin(Window*w){
    VkState*v=w->vk;if(!v||v->failed)return 0;if(v->recording)return 1;
    VK_CHECK(w,vkResetCommandBuffer(v->cmd,0));
    VkCommandBufferBeginInfo info={.sType=VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO,.flags=VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT};
    VK_CHECK(w,vkBeginCommandBuffer(v->cmd,&info));v->recording=1;return 1;
}
static void vk_barrier(VkState*v){
    VkMemoryBarrier b={.sType=VK_STRUCTURE_TYPE_MEMORY_BARRIER,
      .srcAccessMask=VK_ACCESS_SHADER_READ_BIT|VK_ACCESS_SHADER_WRITE_BIT|VK_ACCESS_TRANSFER_WRITE_BIT|VK_ACCESS_TRANSFER_READ_BIT,
      .dstAccessMask=VK_ACCESS_SHADER_READ_BIT|VK_ACCESS_SHADER_WRITE_BIT|VK_ACCESS_TRANSFER_READ_BIT|VK_ACCESS_TRANSFER_WRITE_BIT};
    vkCmdPipelineBarrier(v->cmd,VK_PIPELINE_STAGE_COMPUTE_SHADER_BIT|VK_PIPELINE_STAGE_TRANSFER_BIT,
     VK_PIPELINE_STAGE_COMPUTE_SHADER_BIT|VK_PIPELINE_STAGE_TRANSFER_BIT,0,1,&b,0,NULL,0,NULL);
}
static int vk_submit(Window*w,uint32_t present){
    VkState*v=w->vk;if(!v->recording)return 1;
    v->recording=0;VkResult result=vkEndCommandBuffer(v->cmd);
    if(result!=VK_SUCCESS){v->failed=1;return vk_error(w,"vkEndCommandBuffer",result);}
    VkPipelineStageFlags wait=VK_PIPELINE_STAGE_TRANSFER_BIT;
    VkSubmitInfo info={.sType=VK_STRUCTURE_TYPE_SUBMIT_INFO,.commandBufferCount=1,.pCommandBuffers=&v->cmd,
       .waitSemaphoreCount=present?1:0,.pWaitSemaphores=present?&v->acquired:NULL,.pWaitDstStageMask=present?&wait:NULL,
       .signalSemaphoreCount=present?1:0,.pSignalSemaphores=present?&v->finished[present-1]:NULL};
    result=vkQueueSubmit(v->queue,1,&info,VK_NULL_HANDLE);
    if(result!=VK_SUCCESS){v->failed=1;return vk_error(w,"vkQueueSubmit",result);}
    if(!present){result=vkQueueWaitIdle(v->queue);if(result!=VK_SUCCESS){v->failed=1;return vk_error(w,"vkQueueWaitIdle",result);}v->glyph_used=0;}
    return 1;
}
static void vk_drop_extent(VkState*v){
    vk_storage_free(v,&v->framebuffer);vk_storage_free(v,&v->backdrop);vk_storage_free(v,&v->depth);
    for(uint32_t i=0;i<64;i++)if(v->finished[i]){vkDestroySemaphore(v->device,v->finished[i],NULL);v->finished[i]=VK_NULL_HANDLE;}
    free(v->images);v->images=NULL;v->image_count=0;
    if(v->swap)vkDestroySwapchainKHR(v->device,v->swap,NULL);
    v->swap=VK_NULL_HANDLE;v->width=v->height=0;
}
static int vk_make_swap(Window*w){
    VkState*v=w->vk;v->bgra=0;
    if(!v->surface)return 1;
    VkSurfaceCapabilitiesKHR caps;VK_CHECK(w,vkGetPhysicalDeviceSurfaceCapabilitiesKHR(v->physical,v->surface,&caps));
    if(!(caps.supportedUsageFlags&VK_IMAGE_USAGE_TRANSFER_DST_BIT)){fail(w,"Vulkan surface does not support transfer-destination images");return 0;}
    uint32_t n=0;VK_CHECK(w,vkGetPhysicalDeviceSurfaceFormatsKHR(v->physical,v->surface,&n,NULL));
    if(!n||n>256){fail(w,"Invalid Vulkan surface format count");return 0;}
    VkSurfaceFormatKHR formats[256];VK_CHECK(w,vkGetPhysicalDeviceSurfaceFormatsKHR(v->physical,v->surface,&n,formats));
    VkSurfaceFormatKHR chosen={.format=VK_FORMAT_UNDEFINED};
    for(uint32_t i=0;i<n;i++){
        VkFormat f=formats[i].format;
        if(f==VK_FORMAT_UNDEFINED){chosen=formats[i];chosen.format=VK_FORMAT_R8G8B8A8_UNORM;break;}
        if(f==VK_FORMAT_R8G8B8A8_UNORM||f==VK_FORMAT_B8G8R8A8_UNORM||f==VK_FORMAT_R8G8B8A8_SRGB||f==VK_FORMAT_B8G8R8A8_SRGB){
            if(chosen.format==VK_FORMAT_UNDEFINED||f==VK_FORMAT_R8G8B8A8_UNORM)chosen=formats[i];
        }
    }
    if(chosen.format==VK_FORMAT_UNDEFINED){fail(w,"Vulkan surface has no supported RGBA/BGRA format");return 0;}
    v->bgra=chosen.format==VK_FORMAT_B8G8R8A8_UNORM||chosen.format==VK_FORMAT_B8G8R8A8_SRGB;
    VkExtent2D extent={(uint32_t)w->width,(uint32_t)w->height};
    if(caps.currentExtent.width!=UINT32_MAX)extent=caps.currentExtent;
    if(extent.width!=(uint32_t)w->width||extent.height!=(uint32_t)w->height||
        extent.width<caps.minImageExtent.width||extent.height<caps.minImageExtent.height||
        extent.width>caps.maxImageExtent.width||extent.height>caps.maxImageExtent.height){fail(w,"Vulkan surface extent differs from Wayland window");return 0;}
    VkPresentModeKHR mode=VK_PRESENT_MODE_FIFO_KHR;
    if(!v->vsync){
        n=0;VK_CHECK(w,vkGetPhysicalDeviceSurfacePresentModesKHR(v->physical,v->surface,&n,NULL));
        if(n&&n<=256){VkPresentModeKHR modes[256];VK_CHECK(w,vkGetPhysicalDeviceSurfacePresentModesKHR(v->physical,v->surface,&n,modes));
            for(uint32_t i=0;i<n;i++)if(modes[i]==VK_PRESENT_MODE_MAILBOX_KHR||modes[i]==VK_PRESENT_MODE_IMMEDIATE_KHR)mode=modes[i];}
    }
    VkCompositeAlphaFlagBitsKHR alpha=VK_COMPOSITE_ALPHA_OPAQUE_BIT_KHR;
    if(!(caps.supportedCompositeAlpha&alpha)){
        if(caps.supportedCompositeAlpha&VK_COMPOSITE_ALPHA_PRE_MULTIPLIED_BIT_KHR)alpha=VK_COMPOSITE_ALPHA_PRE_MULTIPLIED_BIT_KHR;
        else if(caps.supportedCompositeAlpha&VK_COMPOSITE_ALPHA_POST_MULTIPLIED_BIT_KHR)alpha=VK_COMPOSITE_ALPHA_POST_MULTIPLIED_BIT_KHR;
        else alpha=VK_COMPOSITE_ALPHA_INHERIT_BIT_KHR;
    }
    uint32_t images=caps.minImageCount+1;if(caps.maxImageCount&&images>caps.maxImageCount)images=caps.maxImageCount;
    VkSwapchainCreateInfoKHR info={.sType=VK_STRUCTURE_TYPE_SWAPCHAIN_CREATE_INFO_KHR,.surface=v->surface,
       .minImageCount=images,.imageFormat=chosen.format,.imageColorSpace=chosen.colorSpace,.imageExtent=extent,.imageArrayLayers=1,
       .imageUsage=VK_IMAGE_USAGE_TRANSFER_DST_BIT,.imageSharingMode=VK_SHARING_MODE_EXCLUSIVE,.preTransform=caps.currentTransform,
       .compositeAlpha=alpha,.presentMode=mode,.clipped=VK_TRUE};
    VK_CHECK(w,vkCreateSwapchainKHR(v->device,&info,NULL,&v->swap));
    VK_CHECK(w,vkGetSwapchainImagesKHR(v->device,v->swap,&v->image_count,NULL));
    if(!v->image_count||v->image_count>64){fail(w,"Invalid Vulkan swapchain image count");return 0;}
    v->images=calloc(v->image_count,sizeof(*v->images));if(!v->images)return 0;
    VK_CHECK(w,vkGetSwapchainImagesKHR(v->device,v->swap,&v->image_count,v->images));
    VkSemaphoreCreateInfo sem={.sType=VK_STRUCTURE_TYPE_SEMAPHORE_CREATE_INFO};
    for(uint32_t i=0;i<v->image_count;i++)VK_CHECK(w,vkCreateSemaphore(v->device,&sem,NULL,&v->finished[i]));
    return 1;
}
static int vk_extent(Window*w){
    VkState*v=w->vk;if(v->failed)return 0;
    if(!v->dirty&&v->width==(uint32_t)w->width&&v->height==(uint32_t)w->height)return 1;
    if(!vk_submit(w,0))return 0;
    VK_CHECK(w,vkDeviceWaitIdle(v->device));vk_drop_extent(v);
    if(!vk_make_swap(w))goto bad;
    VkDeviceSize size=(VkDeviceSize)w->width*w->height*4;
    VkBufferUsageFlags usage=VK_BUFFER_USAGE_STORAGE_BUFFER_BIT|VK_BUFFER_USAGE_TRANSFER_SRC_BIT|VK_BUFFER_USAGE_TRANSFER_DST_BIT;
    if(!vk_storage(w,&v->framebuffer,size,usage,VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT)||
       !vk_storage(w,&v->backdrop,size,usage,VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT)||!vk_storage(w,&v->depth,size,usage,VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT))goto bad;
    VkDescriptorBufferInfo buffers[4]={{v->framebuffer.buffer,0,size},{v->backdrop.buffer,0,size},{v->glyphs.buffer,0,v->glyphs.size},{v->depth.buffer,0,size}};
    VkWriteDescriptorSet writes[4];memset(writes,0,sizeof(writes));
    for(uint32_t i=0;i<4;i++)writes[i]=(VkWriteDescriptorSet){.sType=VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET,.dstSet=v->set,.dstBinding=i,
        .descriptorCount=1,.descriptorType=VK_DESCRIPTOR_TYPE_STORAGE_BUFFER,.pBufferInfo=&buffers[i]};
    vkUpdateDescriptorSets(v->device,4,writes,0,NULL);
    v->width=w->width;v->height=w->height;v->dirty=0;
    if(!vk_begin(w))goto bad;
    vkCmdFillBuffer(v->cmd,v->framebuffer.buffer,0,VK_WHOLE_SIZE,0);vkCmdFillBuffer(v->cmd,v->depth.buffer,0,VK_WHOLE_SIZE,0x3f800000u);vk_barrier(v);return 1;
bad:v->failed=1;return 0;
}
static int vk_init(Window*w){
    VkState*v=calloc(1,sizeof(*v));if(!v)return 0;w->vk=v;v->vsync=1;
    VkApplicationInfo app={.sType=VK_STRUCTURE_TYPE_APPLICATION_INFO,.pApplicationName="Tick TLGP",.apiVersion=VK_API_VERSION_1_1};
    const char *extensions[]={VK_KHR_SURFACE_EXTENSION_NAME,VK_KHR_WAYLAND_SURFACE_EXTENSION_NAME};
    VkInstanceCreateInfo instance={.sType=VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO,.pApplicationInfo=&app,
       .enabledExtensionCount=w->headless?0:2,.ppEnabledExtensionNames=w->headless?NULL:extensions};
    VK_CHECK(w,vkCreateInstance(&instance,NULL,&v->instance));
    if(!w->headless){
        VkWaylandSurfaceCreateInfoKHR si={.sType=VK_STRUCTURE_TYPE_WAYLAND_SURFACE_CREATE_INFO_KHR,.display=w->display,.surface=w->surface};
        VK_CHECK(w,vkCreateWaylandSurfaceKHR(v->instance,&si,NULL,&v->surface));
    }
    if(!vk_physical(w))return 0;
    float priority=1.f;VkDeviceQueueCreateInfo qi={.sType=VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO,.queueFamilyIndex=v->family,.queueCount=1,.pQueuePriorities=&priority};
    const char*swap[]={VK_KHR_SWAPCHAIN_EXTENSION_NAME};
    VkDeviceCreateInfo di={.sType=VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO,.queueCreateInfoCount=1,.pQueueCreateInfos=&qi,
      .enabledExtensionCount=v->surface?1:0,.ppEnabledExtensionNames=v->surface?swap:NULL};
    VK_CHECK(w,vkCreateDevice(v->physical,&di,NULL,&v->device));vkGetDeviceQueue(v->device,v->family,0,&v->queue);
    VkCommandPoolCreateInfo pi={.sType=VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO,.queueFamilyIndex=v->family,.flags=VK_COMMAND_POOL_CREATE_RESET_COMMAND_BUFFER_BIT};
    VK_CHECK(w,vkCreateCommandPool(v->device,&pi,NULL,&v->pool));
    VkCommandBufferAllocateInfo ai={.sType=VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO,.commandPool=v->pool,.level=VK_COMMAND_BUFFER_LEVEL_PRIMARY,.commandBufferCount=1};
    VK_CHECK(w,vkAllocateCommandBuffers(v->device,&ai,&v->cmd));
    VkDescriptorSetLayoutBinding bindings[4];for(uint32_t i=0;i<4;i++)bindings[i]=(VkDescriptorSetLayoutBinding){.binding=i,.descriptorType=VK_DESCRIPTOR_TYPE_STORAGE_BUFFER,.descriptorCount=1,.stageFlags=VK_SHADER_STAGE_COMPUTE_BIT};
    VkDescriptorSetLayoutCreateInfo li={.sType=VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO,.bindingCount=4,.pBindings=bindings};
    VK_CHECK(w,vkCreateDescriptorSetLayout(v->device,&li,NULL,&v->set_layout));
    VkDescriptorPoolSize size={VK_DESCRIPTOR_TYPE_STORAGE_BUFFER,4};
    VkDescriptorPoolCreateInfo dp={.sType=VK_STRUCTURE_TYPE_DESCRIPTOR_POOL_CREATE_INFO,.maxSets=1,.poolSizeCount=1,.pPoolSizes=&size};
    VK_CHECK(w,vkCreateDescriptorPool(v->device,&dp,NULL,&v->descriptors));
    VkDescriptorSetAllocateInfo da={.sType=VK_STRUCTURE_TYPE_DESCRIPTOR_SET_ALLOCATE_INFO,.descriptorPool=v->descriptors,.descriptorSetCount=1,.pSetLayouts=&v->set_layout};
    VK_CHECK(w,vkAllocateDescriptorSets(v->device,&da,&v->set));
    VkPushConstantRange range={.stageFlags=VK_SHADER_STAGE_COMPUTE_BIT,.offset=0,.size=sizeof(VkPush)};
    VkPipelineLayoutCreateInfo pl={.sType=VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO,.setLayoutCount=1,.pSetLayouts=&v->set_layout,.pushConstantRangeCount=1,.pPushConstantRanges=&range};
    VK_CHECK(w,vkCreatePipelineLayout(v->device,&pl,NULL,&v->pipeline_layout));
    if(!(v->builtin=vk_pipeline(w,NULL)))return 0;
    VkMemoryPropertyFlags host=VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT|VK_MEMORY_PROPERTY_HOST_COHERENT_BIT;
    if(!vk_storage(w,&v->glyphs,16ull*1024*1024,VK_BUFFER_USAGE_STORAGE_BUFFER_BIT,host)||
       !vk_storage(w,&v->readback,4,VK_BUFFER_USAGE_TRANSFER_DST_BIT,host))return 0;
    if(v->surface){VkSemaphoreCreateInfo s={.sType=VK_STRUCTURE_TYPE_SEMAPHORE_CREATE_INFO};
       VK_CHECK(w,vkCreateSemaphore(v->device,&s,NULL,&v->acquired));}
    strcpy(w->family,"sans-serif");return vk_extent(w);
}
static void vk_cleanup(Window*w){
    VkState*v=w->vk;if(!v)return;
    if(v->device){
        vkDeviceWaitIdle(v->device);
        if(v->pool)vkDestroyCommandPool(v->device,v->pool,NULL);
        for(int i=0;i<MAX_SHADERS;i++)if(v->custom[i])vkDestroyPipeline(v->device,v->custom[i],NULL);
        if(v->builtin)vkDestroyPipeline(v->device,v->builtin,NULL);
        if(v->pipeline_layout)vkDestroyPipelineLayout(v->device,v->pipeline_layout,NULL);
        if(v->descriptors)vkDestroyDescriptorPool(v->device,v->descriptors,NULL);
        if(v->set_layout)vkDestroyDescriptorSetLayout(v->device,v->set_layout,NULL);
        if(v->acquired)vkDestroySemaphore(v->device,v->acquired,NULL);
        vk_drop_extent(v);vk_storage_free(v,&v->glyphs);vk_storage_free(v,&v->readback);vkDestroyDevice(v->device,NULL);
    }
    if(v->surface)vkDestroySurfaceKHR(v->instance,v->surface,NULL);
    if(v->instance)vkDestroyInstance(v->instance,NULL);
    free(v);w->vk=NULL;
}
static void vk_color(float*out,uint32_t rgba){
    for(unsigned i=0;i<4;i++)out[i]=((rgba>>(24-i*8))&255)/255.f;
}
static uint32_t vk_packed(VkState*v,uint32_t c){
    uint32_t r=c>>24,g=(c>>16)&255,b=(c>>8)&255,a=c&255;
    return (a<<24)|(v->bgra?r:b)<<16|(g<<8)|(v->bgra?b:r);
}
static int vk_clear(Window*w,uint32_t c){
    if(!vk_extent(w)||!vk_begin(w))return 0;
    VkState*v=w->vk;vkCmdFillBuffer(v->cmd,v->framebuffer.buffer,0,VK_WHOLE_SIZE,vk_packed(v,c));vkCmdFillBuffer(v->cmd,v->depth.buffer,0,VK_WHOLE_SIZE,0x3f800000u);vk_barrier(v);return 1;
}
static int vk_draw(Window*w,VkPipeline pipeline,float x,float y,float width,float height,uint32_t c,uint32_t c2,float radius,float param,int mode,float seconds,int backdrop){
    if(!pipeline||w->closed||!isfinite(x)||!isfinite(y)||!isfinite(width)||!isfinite(height)||!isfinite(radius)||!isfinite(param)||!isfinite(seconds)||width<=0||height<=0||radius<0||param<0)return 0;
    if(!vk_extent(w)||!vk_begin(w))return 0;
    VkState*v=w->vk;int left=(int)fminf(fmaxf(floorf(x),0),w->width),top=(int)fminf(fmaxf(floorf(y),0),w->height);
    int right=(int)fminf(fmaxf(ceilf(x+width),0),w->width),bottom=(int)fminf(fmaxf(ceilf(y+height),0),w->height);
    if(right<=left||bottom<=top)return 1;
    if(backdrop){VkBufferCopy copy={.size=v->framebuffer.size};vkCmdCopyBuffer(v->cmd,v->framebuffer.buffer,v->backdrop.buffer,1,&copy);vk_barrier(v);}
    VkPush p={.rect={x,y,width,height},.frame={w->width,w->height,w->px,w->py},
      .misc={fminf(radius,fminf(width,height)*.5f),param,mode+(v->bgra?256:0),seconds},.region={left,top,right-left,bottom-top}};
    vk_color(p.color,c);vk_color(p.color2,c2);memcpy(p.p0,w->parameters,16);memcpy(p.p1,w->parameters+4,16);
    vkCmdBindPipeline(v->cmd,VK_PIPELINE_BIND_POINT_COMPUTE,pipeline);
    vkCmdBindDescriptorSets(v->cmd,VK_PIPELINE_BIND_POINT_COMPUTE,v->pipeline_layout,0,1,&v->set,0,NULL);
    vkCmdPushConstants(v->cmd,v->pipeline_layout,VK_SHADER_STAGE_COMPUTE_BIT,0,sizeof(p),&p);
    vkCmdDispatch(v->cmd,(right-left+7)/8,(bottom-top+7)/8,1);vk_barrier(v);return 1;
}
static int vk_mesh(Window*w,const float*vertices,uint32_t color){
    if(w->closed||!vk_extent(w)||!vk_begin(w))return 0;
    VkState*v=w->vk;MeshTriangle triangles[14];int count=mesh_clip(vertices,w->width,w->height,triangles);
    if(count<0)return 0;
    for(int i=0;i<count;i++){
        MeshTriangle*t=&triangles[i];int r[4];if(!mesh_region(t,w->width,w->height,r))continue;
        VkPush p={.frame={w->width,w->height,0,0},.misc={0,0,7+(v->bgra?256:0),0},.region={r[0],r[1],r[2],r[3]}};
        vk_color(p.color,color);memcpy(p.p0,t->a,16);memcpy(p.p1,t->b,16);memcpy(p.color2,t->c,16);
        vkCmdBindPipeline(v->cmd,VK_PIPELINE_BIND_POINT_COMPUTE,v->builtin);
        vkCmdBindDescriptorSets(v->cmd,VK_PIPELINE_BIND_POINT_COMPUTE,v->pipeline_layout,0,1,&v->set,0,NULL);
        vkCmdPushConstants(v->cmd,v->pipeline_layout,VK_SHADER_STAGE_COMPUTE_BIT,0,sizeof(p),&p);
        vkCmdDispatch(v->cmd,(r[2]+7)/8,(r[3]+7)/8,1);vk_barrier(v);
    }
    return 1;
}
static int vk_present_frame(Window*w){
    VkState*v=w->vk;if(w->closed||v->failed)return 0;
    if(!vk_extent(w))return 0;
    if(!v->surface)return vk_submit(w,0);
    if(!vk_begin(w))return 0;
    /* Some surfaces do not guarantee forward progress. Never block forever
       waiting for a compositor to release an image. */
    uint32_t index=0;VkResult acquired=vkAcquireNextImageKHR(v->device,v->swap,1000000000ull,v->acquired,VK_NULL_HANDLE,&index);
    if(acquired==VK_TIMEOUT||acquired==VK_NOT_READY)return vk_submit(w,0);
    if(acquired==VK_ERROR_OUT_OF_DATE_KHR){v->dirty=1;return vk_submit(w,0);}
    if(acquired!=VK_SUCCESS&&acquired!=VK_SUBOPTIMAL_KHR){v->failed=1;return vk_error(w,"vkAcquireNextImageKHR",acquired);}
    if(index>=v->image_count){v->failed=1;fail(w,"Vulkan acquired image index out of range");return 0;}
    VkImageMemoryBarrier barrier={.sType=VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER,.oldLayout=VK_IMAGE_LAYOUT_UNDEFINED,
      .newLayout=VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,.srcQueueFamilyIndex=VK_QUEUE_FAMILY_IGNORED,.dstQueueFamilyIndex=VK_QUEUE_FAMILY_IGNORED,
      .image=v->images[index],.subresourceRange={VK_IMAGE_ASPECT_COLOR_BIT,0,1,0,1},.dstAccessMask=VK_ACCESS_TRANSFER_WRITE_BIT};
    vkCmdPipelineBarrier(v->cmd,VK_PIPELINE_STAGE_TOP_OF_PIPE_BIT,VK_PIPELINE_STAGE_TRANSFER_BIT,0,0,NULL,0,NULL,1,&barrier);
    VkBufferImageCopy copy={.imageSubresource={VK_IMAGE_ASPECT_COLOR_BIT,0,0,1},.imageExtent={v->width,v->height,1}};
    vkCmdCopyBufferToImage(v->cmd,v->framebuffer.buffer,v->images[index],VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,1,&copy);
    barrier.oldLayout=VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL;barrier.newLayout=VK_IMAGE_LAYOUT_PRESENT_SRC_KHR;
    barrier.srcAccessMask=VK_ACCESS_TRANSFER_WRITE_BIT;barrier.dstAccessMask=0;
    vkCmdPipelineBarrier(v->cmd,VK_PIPELINE_STAGE_TRANSFER_BIT,VK_PIPELINE_STAGE_BOTTOM_OF_PIPE_BIT,0,0,NULL,0,NULL,1,&barrier);
    if(!vk_submit(w,index+1))return 0;
    VkPresentInfoKHR info={.sType=VK_STRUCTURE_TYPE_PRESENT_INFO_KHR,.waitSemaphoreCount=1,.pWaitSemaphores=&v->finished[index],
        .swapchainCount=1,.pSwapchains=&v->swap,.pImageIndices=&index};
    VkResult result=vkQueuePresentKHR(v->queue,&info);
    VkResult idle=vkQueueWaitIdle(v->queue);
    if(idle!=VK_SUCCESS){v->failed=1;return vk_error(w,"vkQueueWaitIdle",idle);}
    v->glyph_used=0;
    if(result==VK_SUBOPTIMAL_KHR||result==VK_ERROR_OUT_OF_DATE_KHR||acquired==VK_SUBOPTIMAL_KHR){v->dirty=1;return 1;}
    if(result!=VK_SUCCESS){v->failed=1;return vk_error(w,"vkQueuePresentKHR",result);}
    return 1;
}
static uint32_t vk_pixel(Window*w,uint32_t x,uint32_t y){
    VkState*v=w->vk;if(!vk_extent(w)||!vk_begin(w))return 0;
    VkBufferCopy copy={.srcOffset=((VkDeviceSize)y*v->width+x)*4,.size=4};
    vkCmdCopyBuffer(v->cmd,v->framebuffer.buffer,v->readback.buffer,1,&copy);
    VkMemoryBarrier barrier={.sType=VK_STRUCTURE_TYPE_MEMORY_BARRIER,.srcAccessMask=VK_ACCESS_TRANSFER_WRITE_BIT,.dstAccessMask=VK_ACCESS_HOST_READ_BIT};
    vkCmdPipelineBarrier(v->cmd,VK_PIPELINE_STAGE_TRANSFER_BIT,VK_PIPELINE_STAGE_HOST_BIT,0,1,&barrier,0,NULL,0,NULL);
    if(!vk_submit(w,0))return 0;
    uint32_t c;memcpy(&c,v->readback.mapped,4);
    uint32_t r=c&255,g=(c>>8)&255,b=(c>>16)&255,a=c>>24;
    return ((v->bgra?b:r)<<24)|(g<<16)|((v->bgra?r:b)<<8)|a;
}
static int vk_text(Window*w,uint32_t x,uint32_t y,uint32_t width,uint32_t height,uint32_t size,uint32_t rgba){
    VkState*v=w->vk;if(!vk_extent(w))return 0;
    uint32_t units=width*height;if((VkDeviceSize)(v->glyph_used+units)*4>v->glyphs.size&&!vk_submit(w,0))return 0;
    uint32_t offset=v->glyph_used;v->glyph_used+=units;
    cairo_surface_t *surface=cairo_image_surface_create(2,width,height);
    if(!surface||cairo_surface_status(surface)){if(surface)cairo_surface_destroy(surface);return 0;}
    cairo_t *cr=cairo_create(surface);if(!cr||cairo_status(cr)){if(cr)cairo_destroy(cr);cairo_surface_destroy(surface);return 0;}
    PangoLayout *layout=pango_cairo_create_layout(cr);PangoFontDescription *font=pango_font_description_from_string(w->family);
    if(!layout||!font){if(layout)g_object_unref(layout);if(font)pango_font_description_free(font);cairo_destroy(cr);cairo_surface_destroy(surface);return 0;}
    pango_font_description_set_absolute_size(font,size*1024.0);
    pango_layout_set_font_description(layout,font);pango_layout_set_text(layout,w->source,(int)w->used);pango_layout_set_width(layout,width*1024);pango_layout_set_alignment(layout,w->text_align);
    pango_layout_set_single_paragraph_mode(layout,1);pango_layout_set_ellipsize(layout,3);
    if(w->text_valign){int line=0;pango_layout_get_pixel_size(layout,NULL,&line);cairo_move_to(cr,0,((int)height-line)/2.0);}
    cairo_set_source_rgba(cr,1,1,1,1);pango_cairo_show_layout(cr,layout);cairo_surface_flush(surface);
    uint32_t*out=(uint32_t*)v->glyphs.mapped+offset;const unsigned char*data=cairo_image_surface_get_data(surface);uint32_t stride=(width+3)&~3u;
    for(uint32_t j=0;j<height;j++)for(uint32_t i=0;i<width;i++)out[j*width+i]=data[j*stride+i];
    g_object_unref(layout);pango_font_description_free(font);cairo_destroy(cr);cairo_surface_destroy(surface);
    return vk_draw(w,v->builtin,x,y,width,height,rgba,0,0,(float)offset,5,0,0);
}
#undef VK_CHECK
#endif
