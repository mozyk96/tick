float4 effect(float2 uv,float2 pixel) {
    float2 p=uv-.5;
    float a=sin(p.x*7.+misc.w*.65)*.5+.5;
    float b=sin(p.y*9.-misc.w*.4+a*2.)*.5+.5;
    float3 base=lerp(float3(.08,.13,.29),float3(.21,.36,.59),a);
    float3 glow=lerp(float3(.09,.42,.47),float3(.36,.18,.59),b);
    float mask=1.-smoothstep(.13,.8,length(p+float2(.15,-.1)));
    return float4(lerp(base,glow,mask*.65),1.);
}
