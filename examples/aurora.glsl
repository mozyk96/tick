precision mediump float;
varying vec2 uv;
uniform float time;
uniform float param;
uniform vec4 color;
void main() {
    vec2 p = uv - vec2(.5);
    float a = sin(p.x * 7.0 + time * .65) * .5 + .5;
    float b = sin(p.y * 9.0 - time * .4 + a * 2.0) * .5 + .5;
    vec3 base = mix(vec3(.08,.13,.29), vec3(.21,.36,.59), a);
    vec3 glow = mix(vec3(.09,.42,.47), vec3(.36,.18,.59), b);
    float mask = 1.0 - smoothstep(.13,.8,length(p + vec2(.15,-.1)));
    gl_FragColor = vec4(mix(base,glow,mask*.65),1.0);
}
