// Experimental native Win64 TLGP adapter: Direct3D11 and Direct3D11On12.
// Build with a modern MinGW-w64 or Windows SDK. No OpenGL/Vulkan translation.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <d3d11.h>
#include <d3d12.h>
#include <d3d11on12.h>
#include <dxgi1_4.h>
#include <d3dcompiler.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>
#include <math.h>

template<class T> static void drop(T*&p){if(p){p->Release();p=nullptr;}}
enum {MAX_WINDOWS=8,MAX_SHADERS=16,MAX_SIZE=4096};
struct Event{int32_t kind,a,b,x,y;};
#include "mesh_clip.h"
struct Push{float rect[4],color[4],color2[4],frame[4],misc[4],p0[4],p1[4];int32_t region[4];};
static_assert(sizeof(Push)==128,"constant buffer ABI");
struct Buffer{ID3D11Buffer*buf;ID3D11ShaderResourceView*srv;ID3D11UnorderedAccessView*uav;};
struct Window {
    uint32_t id,backend,shader_id[MAX_SHADERS],next_shader;
    HWND hwnd; uint32_t surrogate; int min_width,min_height; int width,height,render_w,render_h,headless,closed,failed,px,py,vsync,accelerated;
    IDXGIFactory4*factory;IDXGIAdapter1*adapter;IDXGISwapChain3*swap;
    ID3D11Device*device;ID3D11DeviceContext*context;
    ID3D12Device*d12;ID3D12CommandQueue*queue;ID3D11On12Device*on12;
    ID3D12Fence*fence;HANDLE fence_event;uint64_t fence_value;
    ID3D12Resource*back12[2];ID3D11Resource*wrapped[2];ID3D11RenderTargetView*rtv[2];
    ID3D11Buffer*constants,*readback;Buffer frame,previous,glyphs,depth;
    float mesh_vertices[12];unsigned mesh_mask;
    ID3D11ComputeShader*builtin,*custom[MAX_SHADERS];
    ID3D11VertexShader*blit_vs;ID3D11PixelShader*blit_ps;
    Event events[256],last;unsigned first,count;
    char *source;size_t used;char family[256],log[4096],renderer[256];
    float params[8];
};
static Window windows[MAX_WINDOWS];static uint32_t next_id=1,preference,explicit_index;
static DWORD owner;static int locked;static char global_error[4096];
static IDXGIAdapter1*adapters[64];static DXGI_ADAPTER_DESC1 descriptions[64];static unsigned adapter_count;static int enumerated;
static int thread_ok(){if(!owner)owner=GetCurrentThreadId();return owner==GetCurrentThreadId();}
static Window*get(uint32_t id){if(!thread_ok())return nullptr;for(auto &w:windows)if(id&&w.id==id)return &w;return nullptr;}
static int failure(Window*w,const char*name,HRESULT result){snprintf(w?w->log:global_error,4096,"%s failed (HRESULT 0x%08lx)",name,(unsigned long)result);return 0;}
#define DX(w,call) do{HRESULT hr=(call);if(FAILED(hr))return failure(w,#call,hr);}while(0)
static void wide_utf8(const wchar_t*src,char*dst,int size){if(!WideCharToMultiByte(CP_UTF8,0,src,-1,dst,size,nullptr,nullptr))dst[0]=0;}
static wchar_t*utf8_wide(const char*src){int n=MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,src,-1,nullptr,0);if(n<=0)return nullptr;wchar_t*p=(wchar_t*)malloc((size_t)n*sizeof(*p));if(p&&!MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,src,-1,p,n)){free(p);return nullptr;}return p;}
static void enumerate(){
    if(enumerated)return;
    enumerated=1;IDXGIFactory1*factory=nullptr;if(FAILED(CreateDXGIFactory1(IID_PPV_ARGS(&factory))))return;
    for(unsigned i=0;i<64;i++){
        IDXGIAdapter1*a=nullptr;if(factory->EnumAdapters1(i,&a)==DXGI_ERROR_NOT_FOUND)break;
        if(!a)break;DXGI_ADAPTER_DESC1 desc={};if(SUCCEEDED(a->GetDesc1(&desc))){adapters[adapter_count]=a;descriptions[adapter_count++]=desc;}else drop(a);
    }
    drop(factory);
}
extern "C" uint32_t tlgp_native_adapter_count(){if(!thread_ok())return 0;enumerate();return adapter_count;}
extern "C" uint32_t tlgp_native_adapter_byte(uint32_t id,uint32_t offset){
    if(!thread_ok()||id>=tlgp_native_adapter_count())return 0;
    char name[256];wide_utf8(descriptions[id].Description,name,sizeof(name));
    return offset<strlen(name)?(unsigned char)name[offset]:0;
}
extern "C" uint32_t tlgp_native_gpu_select(uint32_t mode,uint32_t index){
    if(!thread_ok()||mode>3)return 0;
    if(locked)return preference==mode&&(mode!=3||explicit_index==index);
    enumerate();if(mode==3&&index>=adapter_count)return 0;
    preference=mode;explicit_index=index;return 1;
}
extern "C" uint32_t tlgp_native_gpu_select_backend(uint32_t mode,uint32_t index,uint32_t backend){(void)backend;return tlgp_native_gpu_select(mode,index);}

static void event(Window*w,int kind,int a,int b){
    if(w->count==256){w->closed=w->failed=1;return;}
    if(kind==3&&w->count&&w->events[(w->first+w->count-1)%256].kind==3){w->events[(w->first+w->count-1)%256]={kind,a,b,w->px,w->py};return;}
    w->events[(w->first+w->count)%256]={kind,a,b,w->px,w->py};w->count++;
}
static int sx(LPARAM lp){return (int16_t)(lp&0xffff);}
static int sy(LPARAM lp){return (int16_t)((lp>>16)&0xffff);}
static LRESULT CALLBACK wndproc(HWND hwnd,UINT msg,WPARAM wp,LPARAM lp){
    Window*w=(Window*)GetWindowLongPtrW(hwnd,GWLP_USERDATA);
    if(msg==WM_NCCREATE){w=(Window*)((CREATESTRUCTW*)lp)->lpCreateParams;SetWindowLongPtrW(hwnd,GWLP_USERDATA,(LONG_PTR)w);w->hwnd=hwnd;}
    if(!w)return DefWindowProcW(hwnd,msg,wp,lp);
    switch(msg){
        case WM_GETMINMAXINFO:{if(w->min_width||w->min_height){RECT r={0,0,w->min_width,w->min_height};AdjustWindowRect(&r,WS_OVERLAPPEDWINDOW,FALSE);MINMAXINFO*m=(MINMAXINFO*)lp;if(w->min_width)m->ptMinTrackSize.x=r.right-r.left;if(w->min_height)m->ptMinTrackSize.y=r.bottom-r.top;return 0;}break;}
        case WM_CLOSE:w->closed=1;event(w,1,0,0);return 0;
        case WM_SIZE:if(wp!=SIZE_MINIMIZED){int x=LOWORD(lp),y=HIWORD(lp);if(x>0&&y>0&&x<=MAX_SIZE&&y<=MAX_SIZE){w->width=x;w->height=y;event(w,2,x,y);}else if(x>MAX_SIZE||y>MAX_SIZE){w->failed=w->closed=1;}}return 0;
        case WM_MOUSEMOVE:{w->px=sx(lp);w->py=sy(lp);TRACKMOUSEEVENT track={sizeof(track),TME_LEAVE,hwnd,0};TrackMouseEvent(&track);event(w,3,w->px,w->py);return 0;}
        case WM_MOUSELEAVE:w->px=w->py=-1;event(w,7,0,0);return 0;
        case WM_LBUTTONDOWN:w->px=sx(lp);w->py=sy(lp);SetCapture(hwnd);event(w,4,272,0);return 0;
        case WM_LBUTTONUP:w->px=sx(lp);w->py=sy(lp);ReleaseCapture();event(w,5,272,0);return 0;
        case WM_MOUSEWHEEL:{POINT p={sx(lp),sy(lp)};if(ScreenToClient(hwnd,&p)){w->px=p.x;w->py=p.y;}event(w,8,0,-(int)(int16_t)HIWORD(wp));return 0;}
        case WM_KEYDOWN:case WM_KEYUP:{int key=(int)((lp>>16)&255);if(wp==VK_ESCAPE)key=1;else if(wp==VK_LEFT)key=105;else if(wp==VK_RIGHT)key=106;else if(wp==VK_HOME)key=102;else if(wp==VK_END)key=107;else if(wp==VK_DELETE)key=111;event(w,9,key,msg==WM_KEYDOWN);return 0;}
        case WM_CHAR:{uint32_t ch=(uint32_t)wp;if(ch>=0xd800&&ch<=0xdbff){w->surrogate=ch;return 0;}if(ch>=0xdc00&&ch<=0xdfff){if(!w->surrogate)return 0;ch=0x10000+((w->surrogate-0xd800)<<10)+(ch-0xdc00);}w->surrogate=0;if(ch>=32&&ch!=127&&ch<=0x10ffff)event(w,11,(int)ch,0);return 0;}
        case WM_KILLFOCUS:w->surrogate=0;event(w,10,0,0);return 0;
        case WM_ERASEBKGND:return 1;
    }
    return DefWindowProcW(hwnd,msg,wp,lp);
}
static int init_window(Window*w){
    static ATOM atom;if(!atom){WNDCLASSW wc={};wc.lpfnWndProc=wndproc;wc.hInstance=GetModuleHandleW(nullptr);wc.hCursor=LoadCursorW(nullptr,MAKEINTRESOURCEW(32512));wc.lpszClassName=L"TickTLGP";atom=RegisterClassW(&wc);}
    if(!atom)return 0;
    RECT bounds={0,0,w->width,w->height};AdjustWindowRect(&bounds,WS_OVERLAPPEDWINDOW,FALSE);
    w->hwnd=CreateWindowExW(0,L"TickTLGP",L"Tick",WS_OVERLAPPEDWINDOW,CW_USEDEFAULT,CW_USEDEFAULT,
        bounds.right-bounds.left,bounds.bottom-bounds.top,nullptr,nullptr,GetModuleHandleW(nullptr),w);
    return w->hwnd!=nullptr;
}
static IDXGIAdapter1*choose_adapter(){
    enumerate();if(preference==3)return explicit_index<adapter_count?adapters[explicit_index]:nullptr;
    int best=-1;
    for(unsigned i=0;i<adapter_count;i++){
        if(descriptions[i].Flags&DXGI_ADAPTER_FLAG_SOFTWARE)continue;
        if(best<0)best=i;
        else if(preference==1&&descriptions[i].DedicatedVideoMemory<descriptions[best].DedicatedVideoMemory)best=i;
        else if(preference!=1&&descriptions[i].DedicatedVideoMemory>descriptions[best].DedicatedVideoMemory)best=i;
    }
    if(best<0&&adapter_count)best=0;return best>=0?adapters[best]:nullptr;
}
static const char shader_prefix[]=
"cbuffer Push:register(b0){float4 rect;float4 color;float4 color2;float4 frame;float4 misc;float4 params0;float4 params1;int4 region;};"
"RWStructuredBuffer<uint> pixels:register(u0);RWStructuredBuffer<uint> tlgp_depth:register(u1);StructuredBuffer<uint> previous:register(t0);StructuredBuffer<uint> glyphs:register(t1);"
"float4 unpack(uint c){return float4(c&255,(c>>8)&255,(c>>16)&255,c>>24)/255.;}"
"uint pack(float4 c){uint4 v=uint4(round(saturate(c)*255.));return v.x|(v.y<<8)|(v.z<<16)|(v.w<<24);}"
"float4 at(int2 p){p=clamp(p,int2(0,0),int2(frame.xy)-1);return unpack(previous[p.y*(uint)frame.x+p.x]);}"
"float4 sample_backdrop(float2 t){float2 q=t*frame.xy-.5;int2 p=int2(floor(q));float2 f=frac(q);return lerp(lerp(at(p),at(p+int2(1,0)),f.x),lerp(at(p+int2(0,1)),at(p+int2(1,1)),f.x),f.y);}";
static const char builtin[]=
"float4 effect(float2 uv,float2 pixel){int m=(int)misc.z;float4 c=color;"
"if(m==5){int2 p=int2(floor(uv*rect.zw));c.a*=glyphs[p.y*(uint)rect.z+p.x]/255.;return c;}"
"float r=misc.x;float param=misc.y;float2 q=abs((uv-.5)*rect.zw)-rect.zw*.5+r;float d=length(max(q,0.))+min(max(q.x,q.y),0.)-r;"
"float edge=1.-smoothstep(-.5,.5,d);"
"if(m==1){float a=radians(param);float2 v=float2(cos(a),sin(a));c=lerp(color,color2,saturate(dot(uv-.5,v)/(abs(v.x)+abs(v.y))+.5));}"
"if(m==2){float s=max(param,1.);edge=(1.-smoothstep(-s,s,d))*.9;}"
"if(m==3||m==4||m==6){float2 p=pixel/frame.xy;float2 s=max(param,1.)/frame.xy;float4 b=0.;"
"for(int i=-1;i<=1;i++)for(int j=-1;j<=1;j++)b+=sample_backdrop(p+float2(i,j)*s);b/=9.;"
"if(m==4)b=lerp(b,sample_backdrop(p+(uv-.5)*s*2.),.25);if(m==6){float rim=1.-smoothstep(0.,4.,max(-d,0.));b=lerp(b,sample_backdrop(p+(uv-.5)*s*(1.+rim*4.)),.42);}c=float4(lerp(b.rgb,color.rgb,color.a),1.);if(m==6){float rim=1.-smoothstep(0.,2.,max(-d,0.));c.rgb=lerp(c.rgb,float3(1.,1.,1.),rim*(.12+.20*(1.-uv.y)));c.rgb*=.97+.03*(1.-uv.y);c.a=color2.a;}}"
"return float4(c.rgb,c.a*edge);}";
static const char shader_suffix[]=
"float mesh_edge(float2 a,float2 b,float2 q){float2 u=b-a,v=q-a;return u.x*v.y-u.y*v.x;}"
"void mesh_pixel(int2 p,float2 q){float3 a=params0.xyz,b=params1.xyz,c=color2.xyz;"
"float area=mesh_edge(a.xy,b.xy,c.xy);if(abs(area)<1e-8)return;"
"float3 weights=float3(mesh_edge(b.xy,c.xy,q),mesh_edge(c.xy,a.xy,q),mesh_edge(a.xy,b.xy,q))/area;"
"if(any(weights<0.))return;uint i=p.y*(uint)frame.x+p.x;"
"uint d=asuint(saturate(dot(weights,float3(a.z,b.z,c.z))));"
"if(d<tlgp_depth[i]){tlgp_depth[i]=d;pixels[i]=pack(color);}}"
"[numthreads(8,8,1)]void main(uint3 id:SV_DispatchThreadID){if(any(id.xy>=uint2(region.zw)))return;"
"int2 p=region.xy+int2(id.xy);float2 pixel=float2(p)+.5;if((int)misc.z==7){mesh_pixel(p,pixel);return;}float2 uv=(pixel-rect.xy)/rect.zw;"
"if(any(uv<0.)||any(uv>=1.))return;uint i=p.y*(uint)frame.x+p.x;"
"float4 c=saturate(effect(uv,pixel));pixels[i]=pack(c*c.a+unpack(pixels[i])*(1.-c.a));}";
static const char vs_source[]="float4 main(uint id:SV_VertexID):SV_Position{return float4(id==1?3.:-1.,id==2?-3.:1.,0.,1.);}";
static const char ps_source[]=
"cbuffer Push:register(b0){float4 rect;float4 color;float4 color2;float4 frame;float4 misc;float4 p0;float4 p1;int4 region;};"
"StructuredBuffer<uint> data:register(t0);float4 main(float4 p:SV_Position):SV_Target{uint c=data[(uint)p.y*(uint)frame.x+(uint)p.x];return float4(c&255,(c>>8)&255,(c>>16)&255,c>>24)/255.;}";
static ID3DBlob*compile(Window*w,const char*source,const char*profile){
    ID3DBlob*code=nullptr,*errors=nullptr;
    HRESULT hr=D3DCompile(source,strlen(source),"tlgp.hlsl",nullptr,nullptr,"main",profile,D3DCOMPILE_OPTIMIZATION_LEVEL3,0,&code,&errors);
    if(FAILED(hr)){if(errors)snprintf(w->log,sizeof(w->log),"%.*s",(int)(errors->GetBufferSize()>4095?4095:errors->GetBufferSize()),(const char*)errors->GetBufferPointer());else failure(w,"D3DCompile",hr);drop(code);}
    drop(errors);return code;
}
static ID3D11ComputeShader*compute(Window*w,const char*body){
    size_t n=strlen(shader_prefix)+strlen(body)+strlen(shader_suffix)+1;
    char*source=(char*)malloc(n);if(!source)return nullptr;
    snprintf(source,n,"%s%s%s",shader_prefix,body,shader_suffix);ID3DBlob*b=compile(w,source,"cs_5_0");free(source);if(!b)return nullptr;
    ID3D11ComputeShader*s=nullptr;HRESULT hr=w->device->CreateComputeShader(b->GetBufferPointer(),b->GetBufferSize(),nullptr,&s);drop(b);
    if(FAILED(hr)){failure(w,"CreateComputeShader",hr);return nullptr;}return s;
}
static void free_buffer(Buffer&b){drop(b.uav);drop(b.srv);drop(b.buf);}
static int make_buffer(Window*w,Buffer&b,uint32_t count,UINT bind){
    D3D11_BUFFER_DESC desc={};desc.ByteWidth=count*4;desc.Usage=D3D11_USAGE_DEFAULT;desc.BindFlags=bind;desc.MiscFlags=D3D11_RESOURCE_MISC_BUFFER_STRUCTURED;desc.StructureByteStride=4;
    DX(w,w->device->CreateBuffer(&desc,nullptr,&b.buf));
    if(bind&D3D11_BIND_SHADER_RESOURCE){D3D11_SHADER_RESOURCE_VIEW_DESC sd={};sd.Format=DXGI_FORMAT_UNKNOWN;sd.ViewDimension=D3D11_SRV_DIMENSION_BUFFER;sd.Buffer.NumElements=count;DX(w,w->device->CreateShaderResourceView(b.buf,&sd,&b.srv));}
    if(bind&D3D11_BIND_UNORDERED_ACCESS){D3D11_UNORDERED_ACCESS_VIEW_DESC ud={};ud.Format=DXGI_FORMAT_UNKNOWN;ud.ViewDimension=D3D11_UAV_DIMENSION_BUFFER;ud.Buffer.NumElements=count;DX(w,w->device->CreateUnorderedAccessView(b.buf,&ud,&b.uav));}
    return 1;
}
static void unbind(Window*w){
    ID3D11UnorderedAccessView*uavs[2]={};ID3D11ShaderResourceView*srvs[2]={};
    w->context->CSSetUnorderedAccessViews(0,2,uavs,nullptr);w->context->CSSetShaderResources(0,2,srvs);w->context->PSSetShaderResources(0,1,srvs);
    w->context->OMSetRenderTargets(0,nullptr,nullptr);
}
static int wait_queue(Window*w){
    if(!w->context)return 1;w->context->Flush();
    if(w->queue&&w->fence){
        DX(w,w->queue->Signal(w->fence,++w->fence_value));
        if(w->fence->GetCompletedValue()<w->fence_value){DX(w,w->fence->SetEventOnCompletion(w->fence_value,w->fence_event));if(WaitForSingleObject(w->fence_event,5000)!=WAIT_OBJECT_0)return 0;}
    }
    return 1;
}
static void backbuffers_free(Window*w){for(int i=0;i<2;i++){drop(w->rtv[i]);drop(w->wrapped[i]);drop(w->back12[i]);}}
static int backbuffers(Window*w){
    if(!w->swap)return 1;
    for(unsigned i=0;i<(w->on12?2u:1u);i++){
        if(w->on12){
            DX(w,w->swap->GetBuffer(i,IID_PPV_ARGS(&w->back12[i])));
            D3D11_RESOURCE_FLAGS flags={};flags.BindFlags=D3D11_BIND_RENDER_TARGET;
            DX(w,w->on12->CreateWrappedResource(w->back12[i],&flags,D3D12_RESOURCE_STATE_RENDER_TARGET,D3D12_RESOURCE_STATE_PRESENT,IID_PPV_ARGS(&w->wrapped[i])));
            DX(w,w->device->CreateRenderTargetView(w->wrapped[i],nullptr,&w->rtv[i]));
        }else{
            ID3D11Texture2D*texture=nullptr;DX(w,w->swap->GetBuffer(i,IID_PPV_ARGS(&texture)));
            HRESULT hr=w->device->CreateRenderTargetView(texture,nullptr,&w->rtv[i]);drop(texture);if(FAILED(hr))return failure(w,"CreateRenderTargetView",hr);
        }
    }
    return 1;
}
static int extent(Window*w){
    if(w->width==w->render_w&&w->height==w->render_h)return 1;
    unbind(w);if(!wait_queue(w))return 0;
    if(w->swap&&w->render_w){w->context->ClearState();w->context->Flush();backbuffers_free(w);DX(w,w->swap->ResizeBuffers(2,w->width,w->height,DXGI_FORMAT_R8G8B8A8_UNORM,0));}
    free_buffer(w->frame);free_buffer(w->previous);free_buffer(w->depth);
    uint32_t count=(uint32_t)w->width*w->height;
    if(!make_buffer(w,w->frame,count,D3D11_BIND_SHADER_RESOURCE|D3D11_BIND_UNORDERED_ACCESS)||!make_buffer(w,w->previous,count,D3D11_BIND_SHADER_RESOURCE)||!make_buffer(w,w->depth,count,D3D11_BIND_UNORDERED_ACCESS)||!backbuffers(w))return 0;
    w->render_w=w->width;w->render_h=w->height;UINT clear[4]={};w->context->ClearUnorderedAccessViewUint(w->frame.uav,clear);UINT far[4]={0x3f800000u,0x3f800000u,0x3f800000u,0x3f800000u};w->context->ClearUnorderedAccessViewUint(w->depth.uav,far);return 1;
}
static int initialize(Window*w,uint32_t backend){
    w->backend=backend;DX(w,CreateDXGIFactory1(IID_PPV_ARGS(&w->factory)));
    w->adapter=choose_adapter();if(w->adapter)w->adapter->AddRef();
    D3D_FEATURE_LEVEL levels[]={D3D_FEATURE_LEVEL_11_0};
    if(backend==4){
        DX(w,D3D12CreateDevice(w->adapter,D3D_FEATURE_LEVEL_11_0,IID_PPV_ARGS(&w->d12)));
        D3D12_COMMAND_QUEUE_DESC queue={};queue.Type=D3D12_COMMAND_LIST_TYPE_DIRECT;
        DX(w,w->d12->CreateCommandQueue(&queue,IID_PPV_ARGS(&w->queue)));
        IUnknown*queues[]={w->queue};
        typedef HRESULT (WINAPI *CreateOn12)(IUnknown*,UINT,const D3D_FEATURE_LEVEL*,UINT,IUnknown*const*,UINT,UINT,ID3D11Device**,ID3D11DeviceContext**,D3D_FEATURE_LEVEL*);
        CreateOn12 on12=(CreateOn12)GetProcAddress(GetModuleHandleW(L"d3d11.dll"),"D3D11On12CreateDevice");
        if(!on12)return failure(w,"D3D11On12CreateDevice unavailable",E_NOTIMPL);
        DX(w,on12(w->d12,D3D11_CREATE_DEVICE_BGRA_SUPPORT,levels,1,queues,1,0,&w->device,&w->context,nullptr));
        DX(w,w->device->QueryInterface(IID_PPV_ARGS(&w->on12)));
        DX(w,w->d12->CreateFence(0,D3D12_FENCE_FLAG_NONE,IID_PPV_ARGS(&w->fence)));
        w->fence_event=CreateEventW(nullptr,FALSE,FALSE,nullptr);if(!w->fence_event)return 0;
    }else{
        DX(w,D3D11CreateDevice(w->adapter,w->adapter?D3D_DRIVER_TYPE_UNKNOWN:D3D_DRIVER_TYPE_HARDWARE,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT,levels,1,D3D11_SDK_VERSION,&w->device,nullptr,&w->context));
    }
    DXGI_ADAPTER_DESC1 desc={};char name[160]="Default adapter";
    if(w->adapter&&SUCCEEDED(w->adapter->GetDesc1(&desc))){wide_utf8(desc.Description,name,sizeof(name));w->accelerated=!(desc.Flags&DXGI_ADAPTER_FLAG_SOFTWARE);}else w->accelerated=1;
    snprintf(w->renderer,sizeof(w->renderer),"%s: %s",backend==4?"DirectX 12 (11On12)":"DirectX 11",name);
    if(!w->headless){
        DXGI_SWAP_CHAIN_DESC1 sd={};sd.Width=w->width;sd.Height=w->height;sd.Format=DXGI_FORMAT_R8G8B8A8_UNORM;sd.SampleDesc.Count=1;sd.BufferUsage=DXGI_USAGE_RENDER_TARGET_OUTPUT;sd.BufferCount=2;sd.SwapEffect=DXGI_SWAP_EFFECT_FLIP_DISCARD;sd.AlphaMode=DXGI_ALPHA_MODE_IGNORE;
        IDXGISwapChain1*sc=nullptr;DX(w,w->factory->CreateSwapChainForHwnd(backend==4?(IUnknown*)w->queue:(IUnknown*)w->device,w->hwnd,&sd,nullptr,nullptr,&sc));
        HRESULT hr=sc->QueryInterface(IID_PPV_ARGS(&w->swap));drop(sc);if(FAILED(hr))return failure(w,"QueryInterface swapchain",hr);
    }
    D3D11_BUFFER_DESC bd={};bd.ByteWidth=sizeof(Push);bd.Usage=D3D11_USAGE_DEFAULT;bd.BindFlags=D3D11_BIND_CONSTANT_BUFFER;
    DX(w,w->device->CreateBuffer(&bd,nullptr,&w->constants));
    bd={};bd.ByteWidth=4;bd.Usage=D3D11_USAGE_STAGING;bd.CPUAccessFlags=D3D11_CPU_ACCESS_READ;DX(w,w->device->CreateBuffer(&bd,nullptr,&w->readback));
    if(!make_buffer(w,w->glyphs,4096*224,D3D11_BIND_SHADER_RESOURCE))return 0;
    if(!(w->builtin=compute(w,builtin)))return 0;
    ID3DBlob*vs=compile(w,vs_source,"vs_5_0");if(!vs)return 0;
    HRESULT hr=w->device->CreateVertexShader(vs->GetBufferPointer(),vs->GetBufferSize(),nullptr,&w->blit_vs);drop(vs);if(FAILED(hr))return failure(w,"CreateVertexShader",hr);
    ID3DBlob*ps=compile(w,ps_source,"ps_5_0");if(!ps)return 0;
    hr=w->device->CreatePixelShader(ps->GetBufferPointer(),ps->GetBufferSize(),nullptr,&w->blit_ps);drop(ps);if(FAILED(hr))return failure(w,"CreatePixelShader",hr);
    return extent(w);
}
static void release_device(Window*w){
    if(w->context){unbind(w);wait_queue(w);w->context->ClearState();w->context->Flush();}
    for(auto &s:w->custom)drop(s);
    drop(w->builtin);drop(w->blit_vs);drop(w->blit_ps);backbuffers_free(w);
    free_buffer(w->frame);free_buffer(w->previous);free_buffer(w->depth);free_buffer(w->glyphs);drop(w->constants);drop(w->readback);drop(w->swap);
    drop(w->on12);drop(w->context);drop(w->device);drop(w->fence);if(w->fence_event){CloseHandle(w->fence_event);w->fence_event=nullptr;}
    drop(w->queue);drop(w->d12);drop(w->adapter);drop(w->factory);w->render_w=w->render_h=0;
}
static void cleanup(Window*w){release_device(w);if(w->hwnd)DestroyWindow(w->hwnd);free(w->source);memset(w,0,sizeof(*w));}
static void rgba(float*out,uint32_t c){for(int i=0;i<4;i++)out[i]=((c>>(24-i*8))&255)/255.f;}
static int draw(Window*w,ID3D11ComputeShader*shader,float x,float y,float width,float height,uint32_t c,uint32_t c2,float radius,float param,uint32_t mode,float seconds,int backdrop){
    if(!w||!shader||w->closed||!isfinite(x)||!isfinite(y)||!isfinite(width)||!isfinite(height)||!isfinite(radius)||!isfinite(param)||!isfinite(seconds)||width<=0||height<=0||radius<0||param<0||!extent(w))return 0;
    int l=(int)fminf(fmaxf(floorf(x),0),w->width),t=(int)fminf(fmaxf(floorf(y),0),w->height),r=(int)fminf(fmaxf(ceilf(x+width),0),w->width),b=(int)fminf(fmaxf(ceilf(y+height),0),w->height);
    if(r<=l||b<=t)return 1;
    unbind(w);if(backdrop)w->context->CopyResource(w->previous.buf,w->frame.buf);
    Push p={};p.rect[0]=x;p.rect[1]=y;p.rect[2]=width;p.rect[3]=height;rgba(p.color,c);rgba(p.color2,c2);
    p.frame[0]=(float)w->width;p.frame[1]=(float)w->height;p.frame[2]=(float)w->px;p.frame[3]=(float)w->py;
    p.misc[0]=fminf(radius,.5f*fminf(width,height));p.misc[1]=param;p.misc[2]=(float)mode;p.misc[3]=seconds;
    memcpy(p.p0,w->params,16);memcpy(p.p1,w->params+4,16);p.region[0]=l;p.region[1]=t;p.region[2]=r-l;p.region[3]=b-t;
    w->context->UpdateSubresource(w->constants,0,nullptr,&p,0,0);w->context->CSSetConstantBuffers(0,1,&w->constants);
    ID3D11ShaderResourceView*views[]={w->previous.srv,w->glyphs.srv};w->context->CSSetShaderResources(0,2,views);
    ID3D11UnorderedAccessView*targets[]={w->frame.uav,w->depth.uav};w->context->CSSetUnorderedAccessViews(0,2,targets,nullptr);w->context->CSSetShader(shader,nullptr,0);w->context->Dispatch((r-l+7)/8,(b-t+7)/8,1);unbind(w);return 1;
}
extern "C" uint32_t tlgp_native_open_backend(uint32_t width,uint32_t height,uint32_t headless,uint32_t backend,uint32_t hardware){
    (void)hardware;
    if(!thread_ok()||!width||!height||width>MAX_SIZE||height>MAX_SIZE||headless>1||backend==2||backend>4)return 0;
    locked=1;Window*w=nullptr;for(auto &item:windows)if(!item.id){w=&item;break;}if(!w||!next_id)return 0;
    w->id=next_id++;w->next_shader=1;w->width=width;w->height=height;w->headless=headless;w->vsync=1;w->px=w->py=-1;strcpy(w->family,"Segoe UI");
    if(!headless&&!init_window(w)){failure(nullptr,"CreateWindowExW",HRESULT_FROM_WIN32(GetLastError()));cleanup(w);return 0;}
    int ok=0;if(backend==1||backend==4){ok=initialize(w,4);if(!ok&&backend==1)release_device(w);}
    if(!ok&&backend!=4)ok=initialize(w,3);
    if(!ok){snprintf(global_error,sizeof(global_error),"%s",w->log[0]?w->log:"DirectX initialization failed");cleanup(w);return 0;}
    if(w->hwnd)ShowWindow(w->hwnd,SW_SHOW);return w->id;
}
extern "C" uint32_t tlgp_native_open(uint32_t w,uint32_t h,uint32_t headless){return tlgp_native_open_backend(w,h,headless,1,0);}
extern "C" uint32_t tlgp_native_close(uint32_t id){Window*w=get(id);if(!w)return 0;cleanup(w);return 1;}
extern "C" uint32_t tlgp_native_width(uint32_t id){Window*w=get(id);return w?w->width:0;}
extern "C" uint32_t tlgp_native_height(uint32_t id){Window*w=get(id);return w?w->height:0;}
extern "C" uint32_t tlgp_native_accelerated(uint32_t id){Window*w=get(id);return w?w->accelerated:0;}
extern "C" uint32_t tlgp_native_alive(uint32_t id){Window*w=get(id);return w&&!w->closed&&!w->failed;}
extern "C" uint32_t tlgp_native_poll(uint32_t id,uint32_t timeout){Window*w=get(id);if(!w||timeout>1000)return 0;MSG msg;if(timeout)MsgWaitForMultipleObjectsEx(0,nullptr,timeout,QS_ALLINPUT,MWMO_INPUTAVAILABLE);while(PeekMessageW(&msg,nullptr,0,0,PM_REMOVE)){TranslateMessage(&msg);DispatchMessageW(&msg);}return !w->failed;}
extern "C" int32_t tlgp_native_next(uint32_t id){Window*w=get(id);if(!w)return -1;if(!w->count)return 0;w->last=w->events[w->first];w->first=(w->first+1)%256;w->count--;return w->last.kind;}
#define EVENT_GET(name,field) extern "C" int32_t tlgp_native_event_##name(uint32_t id){Window*w=get(id);return w?w->last.field:0;}
EVENT_GET(a,a) EVENT_GET(b,b) EVENT_GET(x,x) EVENT_GET(y,y)
#undef EVENT_GET
extern "C" int32_t tlgp_native_x(uint32_t id){Window*w=get(id);return w?w->px:-1;}
extern "C" int32_t tlgp_native_y(uint32_t id){Window*w=get(id);return w?w->py:-1;}
extern "C" uint32_t tlgp_native_move(uint32_t id){Window*w=get(id);if(!w||!w->hwnd)return 0;ReleaseCapture();PostMessageW(w->hwnd,WM_NCLBUTTONDOWN,HTCAPTION,0);return 1;}
extern "C" uint32_t tlgp_native_min_size(uint32_t id,uint32_t width,uint32_t height){Window*w=get(id);if(!w||!w->hwnd||width>MAX_SIZE||height>MAX_SIZE)return 0;w->min_width=(int)width;w->min_height=(int)height;return 1;}
extern "C" uint32_t tlgp_native_maximize(uint32_t id,uint32_t value){Window*w=get(id);if(!w||!w->hwnd)return 0;ShowWindow(w->hwnd,value?SW_MAXIMIZE:SW_RESTORE);return 1;}
// Win32 currently uses system-decorated, resizable windows.
extern "C" uint32_t tlgp_native_prefer_client_chrome(){return 0;}
extern "C" uint32_t tlgp_native_client_chrome(uint32_t id){(void)id;return 0;}
extern "C" uint32_t tlgp_native_maximized(uint32_t id){Window*w=get(id);return w&&w->hwnd&&IsZoomed(w->hwnd);}
extern "C" uint32_t tlgp_native_minimize(uint32_t id){Window*w=get(id);if(!w||!w->hwnd)return 0;ShowWindow(w->hwnd,SW_MINIMIZE);return 1;}
extern "C" uint32_t tlgp_native_log_byte(uint32_t id,uint32_t index){Window*w=get(id);const char*s=w?w->log:global_error;return index<strlen(s)?(unsigned char)s[index]:0;}
extern "C" uint32_t tlgp_native_renderer_byte(uint32_t id,uint32_t index){Window*w=get(id);return w&&index<strlen(w->renderer)?(unsigned char)w->renderer[index]:0;}
extern "C" uint32_t tlgp_native_stage_reset(uint32_t id){Window*w=get(id);if(!w)return 0;if(!w->source)w->source=(char*)malloc(65537);if(!w->source)return 0;w->used=0;w->source[0]=0;return 1;}
extern "C" uint32_t tlgp_native_stage_byte(uint32_t id,uint32_t b){Window*w=get(id);if(!w||!w->source||!b||b>255||w->used>=65536)return 0;w->source[w->used++]=(char)b;w->source[w->used]=0;return 1;}
extern "C" uint32_t tlgp_native_title(uint32_t id){Window*w=get(id);if(!w||!w->hwnd||!w->source)return 0;wchar_t*s=utf8_wide(w->source);if(!s)return 0;BOOL ok=SetWindowTextW(w->hwnd,s);free(s);return ok!=0;}
extern "C" uint32_t tlgp_native_shader(uint32_t id){Window*w=get(id);if(!w||!w->source||!w->used||!w->next_shader)return 0;for(int i=0;i<MAX_SHADERS;i++)if(!w->custom[i]){w->custom[i]=compute(w,w->source);if(!w->custom[i])return 0;return w->shader_id[i]=w->next_shader++;}return 0;}
static int slot(Window*w,uint32_t id){if(w&&id)for(int i=0;i<MAX_SHADERS;i++)if(w->shader_id[i]==id)return i;return -1;}
extern "C" uint32_t tlgp_native_shader_delete(uint32_t id,uint32_t shader){Window*w=get(id);int i=slot(w,shader);if(i<0)return 0;drop(w->custom[i]);w->shader_id[i]=0;return 1;}
extern "C" uint32_t tlgp_native_clear(uint32_t id,uint32_t c){Window*w=get(id);if(!w||w->closed||!extent(w))return 0;unbind(w);UINT v=((c&255)<<24)|((c>>8&255)<<16)|((c>>16&255)<<8)|(c>>24);UINT values[]={v,v,v,v};w->context->ClearUnorderedAccessViewUint(w->frame.uav,values);UINT far[4]={0x3f800000u,0x3f800000u,0x3f800000u,0x3f800000u};w->context->ClearUnorderedAccessViewUint(w->depth.uav,far);return 1;}
extern "C" uint32_t tlgp_native_rect(uint32_t id,float x,float y,float width,float height,uint32_t c,uint32_t c2,float radius,float param,uint32_t mode){Window*w=get(id);return w&&(mode<=4||mode==6)&&draw(w,w->builtin,x,y,width,height,c,c2,radius,param,mode,0,mode>=3);}
extern "C" uint32_t tlgp_native_effect(uint32_t id,uint32_t shader,float x,float y,float width,float height,float seconds,float param,uint32_t c){Window*w=get(id);int i=slot(w,shader);return i>=0&&draw(w,w->custom[i],x,y,width,height,c,0,0,param,0,seconds,1);}
extern "C" uint32_t tlgp_native_present(uint32_t id){
    Window*w=get(id);if(!w||w->closed||!extent(w))return 0;if(!w->swap)return wait_queue(w);
    unsigned index=w->on12?w->swap->GetCurrentBackBufferIndex():0;if(index>=2)return 0;
    if(w->on12)w->on12->AcquireWrappedResources(&w->wrapped[index],1);
    Push p={};p.frame[0]=(float)w->width;p.frame[1]=(float)w->height;w->context->UpdateSubresource(w->constants,0,nullptr,&p,0,0);
    D3D11_VIEWPORT viewport={0,0,(float)w->width,(float)w->height,0,1};w->context->RSSetViewports(1,&viewport);
    w->context->OMSetRenderTargets(1,&w->rtv[index],nullptr);w->context->IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    w->context->VSSetShader(w->blit_vs,nullptr,0);w->context->PSSetShader(w->blit_ps,nullptr,0);w->context->PSSetConstantBuffers(0,1,&w->constants);w->context->PSSetShaderResources(0,1,&w->frame.srv);w->context->Draw(3,0);unbind(w);
    if(w->on12)w->on12->ReleaseWrappedResources(&w->wrapped[index],1);
    w->context->Flush();DX(w,w->swap->Present(w->vsync?1:0,0));return 1;
}
extern "C" uint32_t tlgp_native_pixel(uint32_t id,uint32_t x,uint32_t y){
    Window*w=get(id);if(!w||x>=(uint32_t)w->width||y>=(uint32_t)w->height||!extent(w))return 0;
    UINT offset=(y*w->width+x)*4;D3D11_BOX box={offset,0,0,offset+4,1,1};
    unbind(w);w->context->CopySubresourceRegion(w->readback,0,0,0,0,w->frame.buf,0,&box);
    D3D11_MAPPED_SUBRESOURCE map={};if(FAILED(w->context->Map(w->readback,0,D3D11_MAP_READ,0,&map)))return 0;uint32_t c;memcpy(&c,map.pData,4);w->context->Unmap(w->readback,0);
    return ((c&255)<<24)|((c>>8&255)<<16)|((c>>16&255)<<8)|(c>>24);
}
extern "C" uint32_t tlgp_native_font(uint32_t id){Window*w=get(id);if(!w||!w->source||!w->used||w->used>=sizeof(w->family))return 0;memcpy(w->family,w->source,w->used+1);return 1;}
static HFONT ui_font(wchar_t *family,uint32_t size){
    if(!family)return nullptr;
    int weight=FW_NORMAL;size_t length=wcslen(family);
    if(length>5&&!wcscmp(family+length-5,L" Bold")){family[length-5]=0;weight=FW_BOLD;}
    return CreateFontW(-(int)size,0,0,0,weight,FALSE,FALSE,FALSE,DEFAULT_CHARSET,OUT_DEFAULT_PRECIS,CLIP_DEFAULT_PRECIS,ANTIALIASED_QUALITY,DEFAULT_PITCH,family);
}
extern "C" uint32_t tlgp_native_text_width(uint32_t id,uint32_t size){
    Window*w=get(id);if(!w||!w->source||size<7||size>112)return UINT32_MAX;
    wchar_t*label=utf8_wide(w->source),*family=utf8_wide(w->family);
    HDC dc=CreateCompatibleDC(nullptr);
    HFONT font=ui_font(family,size);
    uint32_t result=UINT32_MAX;
    if(dc&&font&&label){HGDIOBJ old=SelectObject(dc,font);SIZE measured={};if(GetTextExtentPoint32W(dc,label,(int)wcslen(label),&measured)&&measured.cx>=0)result=(uint32_t)measured.cx;SelectObject(dc,old);}
    if(font)DeleteObject(font);if(dc)DeleteDC(dc);free(label);free(family);return result;
}
static uint32_t native_text(uint32_t id,uint32_t x,uint32_t y,uint32_t width,uint32_t height,uint32_t size,uint32_t c,int alignment,bool vertical=false){
    Window*w=get(id);if(!w||!w->source||width>MAX_SIZE||height>MAX_SIZE||x>MAX_SIZE||y>MAX_SIZE||size<7||size>112)return 0;if(!width||!height||!w->used)return 1;if(height>size*2){if(vertical)y+=(height-size*2)/2;height=size*2;}
    wchar_t*label=utf8_wide(w->source),*family=utf8_wide(w->family);if(!label||!family){free(label);free(family);return 0;}
    HDC dc=CreateCompatibleDC(nullptr);if(!dc){free(label);free(family);return 0;}
    BITMAPINFO info={};info.bmiHeader.biSize=sizeof(BITMAPINFOHEADER);info.bmiHeader.biWidth=width;info.bmiHeader.biHeight=-(LONG)height;info.bmiHeader.biPlanes=1;info.bmiHeader.biBitCount=32;info.bmiHeader.biCompression=BI_RGB;
    void*data=nullptr;HBITMAP bitmap=CreateDIBSection(dc,&info,DIB_RGB_COLORS,&data,nullptr,0);
    HFONT font=ui_font(family,size);
    if(!bitmap||!font||!data){if(bitmap)DeleteObject(bitmap);if(font)DeleteObject(font);DeleteDC(dc);free(label);free(family);return 0;}
    HGDIOBJ old_bitmap=SelectObject(dc,bitmap),old_font=SelectObject(dc,font);memset(data,0,(size_t)width*height*4);
    SetBkMode(dc,TRANSPARENT);SetTextColor(dc,RGB(255,255,255));RECT rect={0,0,(LONG)width,(LONG)height};DrawTextW(dc,label,-1,&rect,DT_SINGLELINE|DT_END_ELLIPSIS|DT_NOPREFIX|(vertical?DT_VCENTER:0)|(alignment==1?DT_CENTER:alignment==2?DT_RIGHT:0));GdiFlush();
    uint32_t*n=(uint32_t*)data;for(uint32_t i=0;i<width*height;i++){uint32_t p=n[i];n[i]=((p&255)+((p>>8)&255)+((p>>16)&255))/3;}
    D3D11_BOX box={0,0,0,width*height*4,1,1};unbind(w);w->context->UpdateSubresource(w->glyphs.buf,0,&box,data,0,0);
    SelectObject(dc,old_font);SelectObject(dc,old_bitmap);DeleteObject(font);DeleteObject(bitmap);DeleteDC(dc);free(label);free(family);
    return draw(w,w->builtin,(float)x,(float)y,(float)width,(float)height,c,0,0,0,5,0,0);
}
extern "C" uint32_t tlgp_native_text(uint32_t id,uint32_t x,uint32_t y,uint32_t width,uint32_t height,uint32_t size,uint32_t c){return native_text(id,x,y,width,height,size,c,false);}
extern "C" uint32_t tlgp_native_text_centered(uint32_t id,uint32_t x,uint32_t y,uint32_t width,uint32_t height,uint32_t size,uint32_t c){return native_text(id,x,y,width,height,size,c,1);}
extern "C" uint32_t tlgp_native_vsync(uint32_t id,uint32_t yes){Window*w=get(id);if(!w||yes>1)return 0;w->vsync=yes;return 1;}
extern "C" uint32_t tlgp_native_parameter(uint32_t id,uint32_t i,float v){Window*w=get(id);if(!w||i>=8||!isfinite(v))return 0;w->params[i]=v;return 1;}

extern "C" uint32_t tlgp_native_text_box(uint32_t id,uint32_t x,uint32_t y,uint32_t width,uint32_t height,uint32_t size,uint32_t c,uint32_t align){if(align>2)return 0;return native_text(id,x,y,width,height,size,c,(int)align,true);}
extern "C" uint32_t tlgp_native_text_right(uint32_t id,uint32_t x,uint32_t y,uint32_t width,uint32_t height,uint32_t size,uint32_t c){return native_text(id,x,y,width,height,size,c,2);}

extern "C" uint32_t tlgp_native_mesh_supported(uint32_t id){Window*w=get(id);return w&&w->builtin&&w->depth.uav;}
extern "C" uint32_t tlgp_native_mesh_vertex(uint32_t id,uint32_t index,float x,float y,float z,float v){
    Window*w=get(id);if(!w||index>=3||!isfinite(x)||!isfinite(y)||!isfinite(z)||!isfinite(v))return 0;
    w->mesh_vertices[index*4]=x;w->mesh_vertices[index*4+1]=y;w->mesh_vertices[index*4+2]=z;w->mesh_vertices[index*4+3]=v;w->mesh_mask|=1u<<index;return 1;
}
extern "C" uint32_t tlgp_native_mesh_draw(uint32_t id,uint32_t color){
    Window*w=get(id);if(!w||w->closed||w->mesh_mask!=7||!extent(w))return 0;w->mesh_mask=0;
    MeshTriangle triangles[14];int count=mesh_clip(w->mesh_vertices,w->width,w->height,triangles);if(count<0)return 0;
    for(int i=0;i<count;i++){
        MeshTriangle*t=&triangles[i];int r[4];if(!mesh_region(t,w->width,w->height,r))continue;
        Push p={};p.frame[0]=(float)w->width;p.frame[1]=(float)w->height;p.misc[2]=7;
        rgba(p.color,color);memcpy(p.p0,t->a,16);memcpy(p.p1,t->b,16);memcpy(p.color2,t->c,16);memcpy(p.region,r,16);
        unbind(w);w->context->UpdateSubresource(w->constants,0,nullptr,&p,0,0);w->context->CSSetConstantBuffers(0,1,&w->constants);
        ID3D11ShaderResourceView*views[]={w->previous.srv,w->glyphs.srv};w->context->CSSetShaderResources(0,2,views);
        ID3D11UnorderedAccessView*targets[]={w->frame.uav,w->depth.uav};w->context->CSSetUnorderedAccessViews(0,2,targets,nullptr);
        w->context->CSSetShader(w->builtin,nullptr,0);w->context->Dispatch((r[2]+7)/8,(r[3]+7)/8,1);unbind(w);
    }
    return 1;
}

extern "C" uint32_t tlgp_native_clipboard_write(uint32_t id){
    Window*w=get(id);if(!w||!w->hwnd||!w->source||memchr(w->source,0,w->used))return 0;
    wchar_t*text=utf8_wide(w->source);if(!text)return 0;
    size_t bytes=(wcslen(text)+1)*sizeof(wchar_t);HGLOBAL memory=GlobalAlloc(GMEM_MOVEABLE,bytes);
    if(!memory){free(text);return 0;}void*dst=GlobalLock(memory);
    if(!dst){GlobalFree(memory);free(text);return 0;}
    memcpy(dst,text,bytes);GlobalUnlock(memory);free(text);
    if(!OpenClipboard(w->hwnd)){GlobalFree(memory);return 0;}
    int ok=EmptyClipboard()&&SetClipboardData(CF_UNICODETEXT,memory)!=nullptr;
    CloseClipboard();if(!ok)GlobalFree(memory);return ok;
}
extern "C" uint32_t tlgp_native_clipboard_read(uint32_t id){
    Window*w=get(id);if(!w||!w->hwnd||!OpenClipboard(w->hwnd))return UINT32_MAX;
    HANDLE h=GetClipboardData(CF_UNICODETEXT);uint32_t result=UINT32_MAX;
    if(h){
        const wchar_t*text=(const wchar_t*)GlobalLock(h);size_t capacity=GlobalSize(h)/sizeof(wchar_t);
        if(text&&capacity){
            size_t n=0;while(n<capacity&&n<=65536&&text[n])n++;
            if(n<capacity&&n<=65536){
                int needed=WideCharToMultiByte(CP_UTF8,WC_ERR_INVALID_CHARS,text,(int)n+1,nullptr,0,nullptr,nullptr);
                if(needed>0&&needed<=65537&&tlgp_native_stage_reset(id)&&WideCharToMultiByte(CP_UTF8,WC_ERR_INVALID_CHARS,text,(int)n+1,w->source,needed,nullptr,nullptr)==needed){
                    w->used=(size_t)needed-1;result=(uint32_t)w->used;
                }
            }
        }
        if(text)GlobalUnlock(h);
    }
    CloseClipboard();return result;
}
extern "C" uint32_t tlgp_native_clipboard_byte(uint32_t id,uint32_t at){Window*w=get(id);return w&&at<w->used?(unsigned char)w->source[at]:0;}
