#ifndef TLGP_MESH_CLIP_H
#define TLGP_MESH_CLIP_H
#include <math.h>
/* Shared homogeneous frustum clipping for compute-only backends. */
typedef struct { double x,y,z,w; } MeshVertex;
typedef struct { float a[4],b[4],c[4]; } MeshTriangle;
static inline double mesh_distance(MeshVertex v,int plane){
    switch(plane){
    case 0:return v.w+v.x;case 1:return v.w-v.x;
    case 2:return v.w+v.y;case 3:return v.w-v.y;
    case 4:return v.w+v.z;case 5:return v.w-v.z;
    default:return v.w-1e-10;
    }
}
static inline MeshVertex mesh_mix(MeshVertex a,MeshVertex b,double t){
    MeshVertex p={a.x+(b.x-a.x)*t,a.y+(b.y-a.y)*t,a.z+(b.z-a.z)*t,a.w+(b.w-a.w)*t};return p;
}
static inline void mesh_screen(MeshVertex v,int width,int height,float*o){
    double x=v.x/v.w,y=v.y/v.w,z=v.z/v.w;
    o[0]=(float)((x*.5+.5)*width);o[1]=(float)((.5-y*.5)*height);
    o[2]=(float)fmin(1.,fmax(0.,z*.5+.5));o[3]=0;
}
static inline int mesh_clip(const float*vertices,int width,int height,MeshTriangle*out){
    MeshVertex a[16],b[16];int count=3;
    for(int i=0;i<3;i++){for(int j=0;j<4;j++)if(!isfinite(vertices[i*4+j]))return -1;
        MeshVertex v={vertices[i*4],vertices[i*4+1],vertices[i*4+2],vertices[i*4+3]};a[i]=v;}
    for(int plane=0;plane<7;plane++){
        if(!count)return 0;
        int used=0;MeshVertex prev=a[count-1];double pd=mesh_distance(prev,plane);
        for(int i=0;i<count;i++){
            MeshVertex next=a[i];double nd=mesh_distance(next,plane);
            if((pd>=0)!=(nd>=0)){if(used>=16)return -1;b[used++]=mesh_mix(prev,next,pd/(pd-nd));}
            if(nd>=0){if(used>=16)return -1;b[used++]=next;}
            prev=next;pd=nd;
        }
        count=used;for(int i=0;i<count;i++)a[i]=b[i];
    }
    if(count<3)return 0;
    for(int i=1;i<count-1;i++){
        mesh_screen(a[0],width,height,out[i-1].a);mesh_screen(a[i],width,height,out[i-1].b);mesh_screen(a[i+1],width,height,out[i-1].c);
    }
    return count-2;
}
static inline int mesh_region(const MeshTriangle*t,int width,int height,int*r){
    double left=fmin(t->a[0],fmin(t->b[0],t->c[0])),right=fmax(t->a[0],fmax(t->b[0],t->c[0]));
    double top=fmin(t->a[1],fmin(t->b[1],t->c[1])),bottom=fmax(t->a[1],fmax(t->b[1],t->c[1]));
    r[0]=(int)fmin(width,fmax(0.,floor(left)));r[1]=(int)fmin(height,fmax(0.,floor(top)));
    r[2]=(int)fmin(width,fmax(0.,ceil(right)))-r[0];r[3]=(int)fmin(height,fmax(0.,ceil(bottom)))-r[1];
    return r[2]>0&&r[3]>0;
}
#endif
