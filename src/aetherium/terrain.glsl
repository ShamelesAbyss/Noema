#ifdef GL_ES
precision highp float;
#endif
varying vec2 world;
uniform vec4 Geography;
uniform vec4 Lighting;

float hash(vec2 p) {
    p = fract(p * vec2(123.34, 419.87));
    p += dot(p, p + 37.13);
    return fract(p.x * p.y);
}
float grain(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f*f*(3.0-2.0*f);
    return mix(mix(hash(i),hash(i+vec2(1.,0.)),f.x),
               mix(hash(i+vec2(0.,1.)), hash(i+vec2(1.)),f.x),f.y);
}
float veins(vec2 p) {
    vec2 i=floor(p), f=fract(p);
    float a=1e2, b=1e2;
    for (int y=-1;y<=1;y++) {
        for (int x=-1;x<=1;x++) {
            vec2 o=vec2(float(x),float(y));
            vec2 cell=i+o;
            vec2 q=o+vec2(hash(cell),hash(cell+7.7))-f;
            float d=dot(q,q);
            b=min(max(a,d),b); a=min(a,d);
        }
    }
    return exp(-32.0*(b-a));
}
// The two paths represent the same powers over their nonnegative domain.
#ifdef NOEMA_TERRAIN_CHAINS
float power6(float a) { float b=a*a, c=b*a; return c*c; }
float power7(float a) { return power6(a)*a; }
float power11(float a) { float b=a*a, c=b*b; return c*c*b*a; }
float power12(float a) { float b=a*a, c=b*a, d=c*c; return d*d; }
#else
float power6(float a) { return pow(a,6.); }
float power7(float a) { return pow(a,7.); }
float power11(float a) { return pow(a,11.); }
float power12(float a) { return pow(a,12.); }
#endif
void main() {
    vec2 p=world-Geography.xy;
    float z=Lighting.x;
    float day=Lighting.y;
    float tc=Geography.z;
    float r=420.0*sin(p.x*.00115+tc)+135.0*sin(p.x*.0031);
    // GLSL pow is undefined for negative inputs, even with a square exponent.
    float breadth=cos(world.x*.0021+tc);
    float rw=138.0+58.0*(breadth*breadth);
    float d=abs(p.y-r)/rw;
    float n=grain(p*.0032), n2=grain(p*.012);
    vec2 bent=p+180.0*vec2(n-.5,grain(p*.002+78.)-.5);
    vec4 ds=vec4(length(bent-vec2(-1410.,-1140.)),length(bent-vec2(-1060.,1130.)),
                length(bent-vec2(1320.,1240.)),length(bent-vec2(1450.,-1100.)));
    vec4 w=exp(-.0024*ds);
    w/=dot(w,vec4(1.));
    vec3 amber=vec3(.49,.27,.14), jade=vec3(.04,.29,.25);
    vec3 violet=vec3(.26,.14,.34), ruby=vec3(.31,.075,.12);
    vec3 dye=w.x*jade+w.y*violet+w.z*ruby+w.w*amber;
    float ridge=1.0-abs(2.0*fract(n*5.0+n2*.62)-1.0);
    float relief=.05+.16*n*n+.10*power12(ridge);
    vec3 color=vec3(.013,.017,.035)+dye*(relief*(.62+day*.42));
    float detail=Geography.w > 0.0 ? veins(bent*.021) : 0.0;
    color+=dye*detail*(.033+.16*w.z)*n2*Geography.w;
    float mist=smoothstep(.40,.91,grain(bent*.002+vec2(z*.012,-z*.009)));
    color+=mist*dye*(.065+.046*day);
    float water=1.0-smoothstep(.82,1.07,d+(n2-.5)*.24);
    float ripple=power7(.5+.5*sin(p.x*.037+(p.y-r)*.046-2.4*z+11.0*n));
    float fine=power6(.5+.5*sin((p.y-r)*.13+7.0*n2-p.x*.024+z*2.3));
    float streak=power11(grain(vec2(p.x*.03-z*.56,(p.y-r)*.094)));
    vec3 deep=mix(vec3(.027,.036,.12),vec3(.066,.25,.36),.36+.54*n);
    vec3 water_color=deep+ripple*vec3(.06,.13,.18)+fine*vec3(.015,.07,.14)
                     +streak*vec3(.43,.75,.8);
    color=mix(color,water_color,water*.91);
    float shore=exp(-24.0*abs(d-.99+(n2-.5)*.18));
    color+=shore*vec3(.035,.16,.19)*(.3+.7*n2);
    float fan=exp(-ds.w*.0015);
    color+=fan*fan*vec3(.12,.067,.145)*(0.37+.39*n);
    color+=hash(floor(p*1.1))*.013;
    gl_FragColor=vec4(color,1.);
}
