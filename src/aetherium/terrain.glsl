#ifdef GL_ES
precision highp float;
#endif
varying vec2 world;
uniform vec4 Geography;
uniform vec4 Lighting;
uniform vec4 JarIdentity;
uniform vec4 Channel;
uniform vec2 Banks;
uniform vec4 LakeA;
uniform vec4 LakeB;
uniform vec4 HabitatNorth;
uniform vec4 HabitatSouth;
uniform sampler2D EngineAtlas;
#ifdef NOEMA_WILDS_TEXTURE
uniform sampler2D WildsPalette;
uniform float WildsPaletteReady;
#endif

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
float lake_ratio(vec4 lake) {
    if (lake.z <= 0.0) return 1.0e6;
    float r=length(world-lake.xy);
    return max(r/lake.z, lake.w/max(r,0.01));
}
void main() {
    vec2 p=world-Geography.xy;
    float z=Lighting.x;
    float day=Lighting.y;
    float tc=Geography.z;
    float r=Channel.x*sin(p.x*Channel.y+tc)+Channel.z*sin(p.x*Channel.w);
    // The cosine has both signs. GLSL pow is undefined for a negative base,
    // even for exponent 2. Match the signed square in World::river_width.
    float breadth=cos(world.x*.0021+tc);
    float rw=Banks.x+Banks.y*(breadth*breadth);
    float d=min(abs(p.y-r)/rw,min(lake_ratio(LakeA),lake_ratio(LakeB)));
    bool living=JarIdentity.x>0.0;
    // Warp only local pigments, not the river's real world coordinates.
    vec2 soil=p;
    if (living) {
        soil=p*JarIdentity.w+JarIdentity.yz*11.0;
    }
    float n=grain(soil*.0032), n2=grain(soil*.012);
    vec2 bent=p+180.0*vec2(n-.5,grain(p*.002+78.)-.5);
    vec4 ds=vec4(length(bent-HabitatNorth.xy),length(bent-HabitatSouth.xy),
                length(bent-HabitatSouth.zw),length(bent-HabitatNorth.zw));
    vec4 w=exp(-.0024*ds);
    w/=dot(w,vec4(1.));
    // Chromatic region weights are intentionally shared across detail tiers.
    // Material, water and atmospheric layers are read-only presentation.
    vec3 amber=vec3(.65,.34,.15), jade=vec3(.05,.45,.31);
    vec3 violet=vec3(.40,.20,.55), ruby=vec3(.47,.105,.18);
    if (living) {
        // Mineral, luminous marsh and emberstone are distinct material
        // families. The original geographical weighting still guides them.
        if (JarIdentity.x<1.5) {
            jade=vec3(.055,.52,.55); violet=vec3(.28,.24,.78);
            ruby=vec3(.53,.18,.44); amber=vec3(.84,.57,.28);
        } else if (JarIdentity.x<2.5) {
            jade=vec3(.16,.55,.26); violet=vec3(.31,.53,.43);
            ruby=vec3(.64,.25,.27); amber=vec3(.91,.68,.32);
        } else {
            jade=vec3(.19,.41,.58); violet=vec3(.59,.28,.63);
            ruby=vec3(.73,.15,.27); amber=vec3(.90,.40,.18);
        }
    }
    vec3 dye=w.x*jade+w.y*violet+w.z*ruby+w.w*amber;
    float ridge=1.0-abs(2.0*fract(n*5.0+n2*.62)-1.0);
    float strata=pow(ridge,10.0);
    float relief=.06+.20*n*n+.12*strata;
    vec3 sky=mix(vec3(.015,.023,.060),vec3(.035,.045,.073),day);
    vec3 color=sky+dye*(relief*(.64+day*.50));
    if (living) {
        // Readable at wide zoom, without introducing per-frame particles.
        float outcrop=smoothstep(.48,.78,n);
        color+=dye*(outcrop*.108+strata*.065);
    }
    if (Geography.w > 0.0) {
        float faceting=veins(bent*.021);
        float crystalline=dot(w,vec4(.044,.24,.125,.21));
        vec3 facets=mix(dye,vec3(.63,.54,.88),w.y*.42+w.w*.15);
        color+=facets*faceting*crystalline*(.29+.71*n2);
        // Bioluminescent islands favor the jade region; no hard region seams.
        float bloom=smoothstep(.63,.88,n2)*smoothstep(.38,.68,n);
        color+=vec3(.027,.20,.13)*bloom*w.x*(.70+.30*(1.0-day));
        color+=hash(floor(p*1.1))*.011;
    }
    float mist=smoothstep(.40,.91,grain(bent*.002+vec2(z*.012,-z*.009)));
    vec3 mist_tone=mix(vec3(.071,.109,.20),dye,.47);
    color+=mist*mist_tone*(.16+.16*day);

    // When a generated EIDOLITH atlas is available, couple dry-surface
    // illumination and soil moisture to the existing, top-down presentation.
    // The classic shader remains the fallback; no terrain collisions change.
    if (Lighting.w > 0.0 && Lighting.z > 0.0) {
        vec2 atlas_uv=clamp(world/(2.0*Lighting.z)+vec2(0.5),0.0,1.0);
        vec4 engine=texture2D(EngineAtlas,atlas_uv);
        float hydrated=clamp(engine.a,0.0,1.0);
        vec3 surface=engine.rgb*(.21+.15*day+.26*hydrated);
        surface+=vec3(.014,.038,.063)*mist*hydrated;
        float atlas_mix=living ? (.27+.17*hydrated) : (.18+.12*hydrated);
        color=mix(color,surface,atlas_mix);
    }

#ifdef NOEMA_WILDS_TEXTURE
    // Fuse the EIDOLITH field color with local strata, leaving hydrology
    // exactly where gameplay expects it. Linear texture sampling softens
    // biome boundaries; canopy gives sheltered ground depth at dusk.
    if (WildsPaletteReady > 0.0 && d > .90) {
        vec2 field_uv=clamp(world/(2.0*Lighting.z)+vec2(.5),0.0,1.0);
        vec4 field=texture2D(WildsPalette,field_uv);
        float density=field.a;
        // Make the local material dominant, but keep the high frequencies
        // subdued so live plants remain the brightest ground-level details.
        vec3 mineral=max(field.rgb-vec3(.11),vec3(0.));
        float grainlight=.19+.10*n+.07*strata+.08*day;
        vec3 ground=vec3(.018,.022,.037)+mineral*grainlight*(1.0-.30*density);
        ground+=mist*field.rgb*(.025+.07*density);
        float border=smoothstep(.90,1.14,d);
        color=mix(color,ground,border*(.80+strata*.13));
    }
#endif

    // Base river position and width still follow the core world model.
    float bank_distance=d+(n2-.5)*.18;
    float water=1.0-smoothstep(.82,1.07,bank_distance);
    float ripple=pow(.5+.5*sin(p.x*.037+(p.y-r)*.046-2.4*z+11.0*n),7.);
    float fine=0.0, streak=0.0;
    if (Geography.w > 0.0) {
        fine=pow(.5+.5*sin((p.y-r)*.13+7.0*n2-p.x*.024+z*2.3),6.);
        streak=pow(grain(vec2(p.x*.03-z*.56,(p.y-r)*.094)),11.);
    }
    vec3 deep=mix(vec3(.012,.029,.092),vec3(.034,.178,.25),.30+.58*n);
    if (living) {
        vec3 basin=JarIdentity.x<1.5 ? vec3(.024,.161,.247) :
                   (JarIdentity.x<2.5 ? vec3(.014,.21,.18) : vec3(.092,.103,.234));
        deep=mix(deep,basin,.47+.13*n);
    }
    vec3 water_color=deep+ripple*vec3(.029,.094,.13)+fine*vec3(.012,.079,.096)
                     +streak*vec3(.27,.58,.61);
    color=mix(color,water_color,water*.96);
    float littoral=exp(-13.0*abs(bank_distance-.95));
    float shore=exp(-29.0*abs(bank_distance-.99));
    color+=littoral*vec3(.013,.075,.073)*(.34+.66*n);
    color+=shore*vec3(.028,.105,.11)*(.34+.66*n2);
    float fan=exp(-ds.w*.0015);
    color+=fan*fan*vec3(.15,.075,.13)*(.34+.4*n);
    gl_FragColor=vec4(color,1.);
}
