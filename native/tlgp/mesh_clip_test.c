#include "mesh_clip.h"
#include <assert.h>
int main(void){
    MeshTriangle triangles[14];int r[4];
    float a[]={-.5f,-.5f,0,1,.5f,-.5f,0,1,0,.5f,0,1};
    assert(mesh_clip(a,100,100,triangles)==1);
    assert(mesh_region(&triangles[0],100,100,r)&&r[0]==25&&r[1]==25&&r[2]==50&&r[3]==50);
    float b[]={-2,0,0,1,.5f,-.5f,0,1,.5f,.5f,0,1};
    int n=mesh_clip(b,100,100,triangles);assert(n==2);
    for(int i=0;i<n;i++)assert(mesh_region(&triangles[i],100,100,r)&&r[0]>=0&&r[1]>=0&&r[0]+r[2]<=100&&r[1]+r[3]<=100);
    float c[]={-2,0,0,1,-3,-.5f,0,1,-4,.5f,0,1};
    assert(mesh_clip(c,100,100,triangles)==0);
    float d[]={-.5f,-.5f,-2,1,.5f,-.5f,0,1,0,.5f,0,1};
    assert(mesh_clip(d,100,100,triangles)==2);
    float e[]={NAN,0,0,1,.5f,-.5f,0,1,0,.5f,0,1};
    assert(mesh_clip(e,100,100,triangles)==-1);
    return 0;
}
