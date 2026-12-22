//! Oracle from node with app/shading/lib.js and app/shading/nodes.js at modelcraft-v0.14.0: the maths functions, WGSL_LIB,
//! KINDS/CATEGORIES/PBR_INPUTS/MIX_MODES/MATH_OPS/MATH_ARITY, the whole node table (inputs, outputs, params, defaults),
//! default_values/default_params, clean_stops and image_at. Compared as a canonical JSON dump (numbers as f64), so the
//! types, socket kinds, defaults and limits all match the JS tables.
use cc_m3d::shading_lib as L;
use cc_m3d::shading_nodes as N;
use serde_json::{Value, json};

const ORACLE: &str = r#"{categories=[s:input,s:texture,s:color,s:math,s:vector,s:output],cleanStops=[[{color=s:#000000,p=n:0.00000000000000000e0},{color=s:#ffffff,p=n:1.00000000000000000e0}],[{color=s:#000000,p=n:0.00000000000000000e0},{color=s:#ffffff,p=n:1.00000000000000000e0}],[{color=s:#ffffff,p=n:0.00000000000000000e0},{color=s:#00ff00,p=n:2.00000000000000011e-1},{color=s:#ff0000,p=n:5.00000000000000000e-1},{color=s:#0000ff,p=n:1.00000000000000000e0}],n:1.60000000000000000e1],defMissing=[{},{}],defaultParams={brick={bevel=n:4.00000000000000008e-3,columns=n:4.00000000000000000e0,gap=n:1.00000000000000002e-2,offset=n:5.00000000000000000e-1,rows=n:8.00000000000000000e0,seed=n:0.00000000000000000e0},brightcontrast={},bump={distance=n:5.00000000000000010e-3,invert=false,strength=n:1.00000000000000000e0},checker={scale=n:8.00000000000000000e0},combine={},gamma={},gradient={kind=s:linear},hsv={},image={image=s:,space=s:color},invert={},library={material=s:brick-red},maprange={clamp=true,from_max=n:1.00000000000000000e0,from_min=n:0.00000000000000000e0,to_max=n:1.00000000000000000e0,to_min=n:0.00000000000000000e0},marble={bands=n:3.00000000000000000e0,detail=n:5.00000000000000000e0,seed=n:0.00000000000000000e0,sharpness=n:8.00000000000000000e0,turbulence=n:3.00000000000000000e0},math={clamp=false,op=s:add},mix={clamp=false,mode=s:mix},noise={detail=n:4.00000000000000000e0,roughness=n:5.00000000000000000e-1,scale=n:4.00000000000000000e0,seed=n:0.00000000000000000e0},normalmap={convention=s:opengl},output={displacement_scale=n:2.00000000000000004e-2,height=n:1.00000000000000000e0,mapping=s:uv,normal_strength=n:1.00000000000000000e0,sharpness=n:4.00000000000000000e0,thin_walled=false,width=n:1.00000000000000000e0},ramp={interpolation=s:linear,stops=[{color=s:#000000,p=n:0.00000000000000000e0},{color=s:#ffffff,p=n:1.00000000000000000e0}]},rgb={color=s:#808080},separate={},texcoord={offset_u=n:0.00000000000000000e0,offset_v=n:0.00000000000000000e0,repeat_u=n:1.00000000000000000e0,repeat_v=n:1.00000000000000000e0,rotate=s:0},tiles={across=n:4.00000000000000000e0,bevel=n:4.00000000000000008e-3,gap=n:1.00000000000000002e-2,seed=n:0.00000000000000000e0,up=n:4.00000000000000000e0,variation=n:1.49999999999999994e-1},value={value=n:5.00000000000000000e-1},voronoi={metric=s:euclidean,randomness=n:1.00000000000000000e0,scale=n:6.00000000000000000e0,seed=n:0.00000000000000000e0},wave={bands=n:6.00000000000000000e0,detail=n:2.00000000000000000e0,direction=s:across,distortion=n:0.00000000000000000e0,profile=s:sine,seed=n:0.00000000000000000e0},wear={breakup=n:8.00000000000000000e0,curvature=s:,edges=n:5.00000000000000000e-1,grime=n:5.00000000000000000e-1,occlusion=s:,seed=n:0.00000000000000000e0},wood={distortion=n:5.99999999999999978e-1,grain=n:2.00000000000000011e-1,rings=n:1.20000000000000000e1,seed=n:0.00000000000000000e0,sharpness=n:2.00000000000000000e0}},defaultValues={brick={color1=s:#9c4a35,color2=s:#7a3626,mortar=s:#bdb5a8},brightcontrast={bright=n:0.00000000000000000e0,color=s:#808080,contrast=n:0.00000000000000000e0},bump={height=n:0.00000000000000000e0,normal=[n:0.00000000000000000e0,n:0.00000000000000000e0,n:1.00000000000000000e0]},checker={color1=s:#e8e8e8,color2=s:#303030},combine={b=n:0.00000000000000000e0,g=n:0.00000000000000000e0,r=n:0.00000000000000000e0},gamma={color=s:#808080,gamma=n:1.00000000000000000e0},gradient={},hsv={color=s:#808080,fac=n:1.00000000000000000e0,hue=n:5.00000000000000000e-1,saturation=n:1.00000000000000000e0,value=n:1.00000000000000000e0},image={},invert={color=s:#000000,fac=n:1.00000000000000000e0},library={},maprange={value=n:5.00000000000000000e-1},marble={color=s:#e8e4dc,vein=s:#5a5c60},math={a=n:5.00000000000000000e-1,b=n:5.00000000000000000e-1,c=n:0.00000000000000000e0},mix={a=s:#808080,b=s:#ffffff,fac=n:5.00000000000000000e-1},noise={},normalmap={color=[n:5.00000000000000000e-1,n:5.00000000000000000e-1,n:1.00000000000000000e0],strength=n:1.00000000000000000e0},output={base_color=s:#cccccc,base_diffuse_roughness=n:0.00000000000000000e0,base_metalness=n:0.00000000000000000e0,base_weight=n:1.00000000000000000e0,coat_color=s:#ffffff,coat_ior=n:1.60000000000000009e0,coat_roughness=n:0.00000000000000000e0,coat_weight=n:0.00000000000000000e0,displacement=n:0.00000000000000000e0,emission_color=s:#ffffff,emission_luminance=n:0.00000000000000000e0,fuzz_color=s:#ffffff,fuzz_roughness=n:5.00000000000000000e-1,fuzz_weight=n:0.00000000000000000e0,geometry_opacity=n:1.00000000000000000e0,normal=[n:0.00000000000000000e0,n:0.00000000000000000e0,n:1.00000000000000000e0],specular_color=s:#ffffff,specular_ior=n:1.50000000000000000e0,specular_roughness=n:5.00000000000000000e-1,specular_roughness_anisotropy=n:0.00000000000000000e0,specular_weight=n:1.00000000000000000e0,subsurface_color=s:#cccccc,subsurface_radius=n:1.00000000000000000e0,subsurface_weight=n:0.00000000000000000e0,thin_film_ior=n:1.39999999999999991e0,thin_film_thickness=n:5.00000000000000000e-1,thin_film_weight=n:0.00000000000000000e0,transmission_color=s:#ffffff,transmission_depth=n:0.00000000000000000e0,transmission_weight=n:0.00000000000000000e0},ramp={fac=n:5.00000000000000000e-1},rgb={},separate={color=s:#808080},texcoord={},tiles={color=s:#eceae4,grout=s:#a5a39e},value={},voronoi={},wave={},wear={color=s:#808080,dirt=s:#3a3228,worn=s:#c8c4bc},wood={dark=s:#7a4e2a,light=s:#c99a63}},imageAt=[[n:2.15685999999999989e-1,n:2.54902000000000017e-1,n:2.94117999999999991e-1,n:6.25489999999999990e-1],[n:3.92160000000000009e-2,n:7.84310000000000007e-2,n:1.17647000000000002e-1,n:1.00000000000000000e0],[n:2.15685999999999989e-1,n:2.54902000000000017e-1,n:2.94117999999999991e-1,n:6.25489999999999990e-1],[n:2.27450999999999987e-1,n:2.66666999999999987e-1,n:3.05881999999999987e-1,n:3.51372999999999991e-1],[n:1.68626999999999999e-1,n:2.07843000000000000e-1,n:2.47059000000000001e-1,n:5.06588000000000038e-1],[n:2.74509999999999976e-1,n:3.13724999999999976e-1,n:3.52941000000000005e-1,n:1.00000000000000000e0]],kinds={c=s:vec3f,f=s:f32,v2=s:vec2f,v3=s:vec3f},lib={fbm=[n:4.89752130951181919e-1,n:5.00769099366096371e-1,n:0.00000000000000000e0],hash=[n:4.99476671218872070e-1,n:3.47667276859283447e-1,n:4.19554114341735840e-1,n:4.75615859031677246e-1],hex=[[n:1.00000000000000000e0,n:2.15860500113899262e-1,n:0.00000000000000000e0],[n:0.00000000000000000e0,n:0.00000000000000000e0,n:0.00000000000000000e0],[n:6.03827338855337792e-1,n:6.03827338855337792e-1,n:6.03827338855337792e-1],s:#bc7cf3,s:#00ffbc],hsv={hsv=[n:5.83333333333333370e-1,n:6.66666666666666630e-1,n:5.99999999999999978e-1],rgb=[n:2.00000000000000011e-1,n:4.00000000000000022e-1,n:5.99999999999999978e-1]},hsv2={hsv=[n:9.58333333333333370e-1,n:8.88888888888888951e-1,n:9.00000000000000022e-1],rgb=[n:9.00000000000000022e-1,n:9.99999999999999500e-2,n:2.99999999999999933e-1]},lum=n:3.71920000000000028e-1,smooth=[n:0.00000000000000000e0,n:1.56250000000000000e-1,n:5.00000000000000000e-1,n:9.71999999999999975e-1],srgb=[n:2.14041140482232550e-1,n:7.73993808049535650e-4,n:7.35356983052449453e-1,n:1.29200000000000009e-2],vnoise=[n:5.38351820438384920e-1,n:3.19287046790122986e-1,n:7.05777005494147569e-1],voronoi=[[n:2.09558021962882007e-1,n:7.47070579930800394e-1,n:0.00000000000000000e0,n:0.00000000000000000e0],[n:7.60095304250716808e-1,n:9.78217810392379761e-1,n:2.00000000000000000e0,n:5.00000000000000000e0]],wave=[n:7.93892626146236569e-1,n:1.00000000000000006e-1,n:1.99999999999999956e-1,n:2.06107373853763265e-1,n:6.00000000000000089e-1],wgslHead=s:
fn pcg(v: u32) -> u32 {
  let state = v * 747796405u + 2891,wgslLen=n:3.50500000000000000e3},mathArity={absolute=n:1.00000000000000000e0,clamp=n:3.00000000000000000e0,cosine=n:1.00000000000000000e0,floor=n:1.00000000000000000e0,fract=n:1.00000000000000000e0,mix=n:3.00000000000000000e0,oneminus=n:1.00000000000000000e0,round=n:1.00000000000000000e0,sine=n:1.00000000000000000e0,smoothstep=n:3.00000000000000000e0,sqrt=n:1.00000000000000000e0},mathOps=[s:add,s:subtract,s:multiply,s:divide,s:power,s:minimum,s:maximum,s:absolute,s:sqrt,s:sine,s:cosine,s:floor,s:fract,s:modulo,s:round,s:oneminus,s:greater,s:less,s:clamp,s:mix,s:smoothstep],mix=[s:mix,s:multiply,s:add,s:subtract,s:screen,s:overlay,s:darken,s:lighten,s:difference],pbr=[{def=s:#cccccc,id=s:base_color,kind=s:c},{def=n:0.00000000000000000e0,id=s:base_metalness,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0},{def=n:5.00000000000000000e-1,id=s:specular_roughness,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0},{def=[n:0.00000000000000000e0,n:0.00000000000000000e0,n:1.00000000000000000e0],id=s:normal,kind=s:v3},{def=n:1.00000000000000000e0,id=s:geometry_opacity,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0},{def=s:#ffffff,id=s:emission_color,kind=s:c},{def=n:0.00000000000000000e0,id=s:emission_luminance,kind=s:f,max=n:1.00000000000000000e5,min=n:0.00000000000000000e0},{def=n:0.00000000000000000e0,id=s:displacement,kind=s:f,more=true},{def=n:1.00000000000000000e0,id=s:base_weight,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=n:0.00000000000000000e0,id=s:base_diffuse_roughness,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=n:1.00000000000000000e0,id=s:specular_weight,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=s:#ffffff,id=s:specular_color,kind=s:c,more=true},{def=n:1.50000000000000000e0,id=s:specular_ior,kind=s:f,max=n:3.00000000000000000e0,min=n:1.00000000000000000e0,more=true},{def=n:0.00000000000000000e0,id=s:specular_roughness_anisotropy,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=n:0.00000000000000000e0,id=s:transmission_weight,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=s:#ffffff,id=s:transmission_color,kind=s:c,more=true},{def=n:0.00000000000000000e0,id=s:transmission_depth,kind=s:f,max=n:1.00000000000000000e2,min=n:0.00000000000000000e0,more=true},{def=n:0.00000000000000000e0,id=s:subsurface_weight,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=s:#cccccc,id=s:subsurface_color,kind=s:c,more=true},{def=n:1.00000000000000000e0,id=s:subsurface_radius,kind=s:f,max=n:1.00000000000000000e2,min=n:0.00000000000000000e0,more=true},{def=n:0.00000000000000000e0,id=s:coat_weight,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=s:#ffffff,id=s:coat_color,kind=s:c,more=true},{def=n:0.00000000000000000e0,id=s:coat_roughness,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=n:1.60000000000000009e0,id=s:coat_ior,kind=s:f,max=n:3.00000000000000000e0,min=n:1.00000000000000000e0,more=true},{def=n:0.00000000000000000e0,id=s:fuzz_weight,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=s:#ffffff,id=s:fuzz_color,kind=s:c,more=true},{def=n:5.00000000000000000e-1,id=s:fuzz_roughness,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=n:0.00000000000000000e0,id=s:thin_film_weight,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=n:5.00000000000000000e-1,id=s:thin_film_thickness,kind=s:f,max=n:2.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=n:1.39999999999999991e0,id=s:thin_film_ior,kind=s:f,max=n:3.00000000000000000e0,min=n:1.00000000000000000e0,more=true}],types=[{cat=s:output,inputs=[{def=s:#cccccc,id=s:base_color,kind=s:c,more=false},{def=n:0.00000000000000000e0,id=s:base_metalness,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=false},{def=n:5.00000000000000000e-1,id=s:specular_roughness,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=false},{def=[n:0.00000000000000000e0,n:0.00000000000000000e0,n:1.00000000000000000e0],id=s:normal,kind=s:v3,more=false},{def=n:1.00000000000000000e0,id=s:geometry_opacity,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=false},{def=s:#ffffff,id=s:emission_color,kind=s:c,more=false},{def=n:0.00000000000000000e0,id=s:emission_luminance,kind=s:f,max=n:1.00000000000000000e5,min=n:0.00000000000000000e0,more=false},{def=n:0.00000000000000000e0,id=s:displacement,kind=s:f,more=true},{def=n:1.00000000000000000e0,id=s:base_weight,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=n:0.00000000000000000e0,id=s:base_diffuse_roughness,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=n:1.00000000000000000e0,id=s:specular_weight,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=s:#ffffff,id=s:specular_color,kind=s:c,more=true},{def=n:1.50000000000000000e0,id=s:specular_ior,kind=s:f,max=n:3.00000000000000000e0,min=n:1.00000000000000000e0,more=true},{def=n:0.00000000000000000e0,id=s:specular_roughness_anisotropy,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=n:0.00000000000000000e0,id=s:transmission_weight,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=s:#ffffff,id=s:transmission_color,kind=s:c,more=true},{def=n:0.00000000000000000e0,id=s:transmission_depth,kind=s:f,max=n:1.00000000000000000e2,min=n:0.00000000000000000e0,more=true},{def=n:0.00000000000000000e0,id=s:subsurface_weight,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=s:#cccccc,id=s:subsurface_color,kind=s:c,more=true},{def=n:1.00000000000000000e0,id=s:subsurface_radius,kind=s:f,max=n:1.00000000000000000e2,min=n:0.00000000000000000e0,more=true},{def=n:0.00000000000000000e0,id=s:coat_weight,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=s:#ffffff,id=s:coat_color,kind=s:c,more=true},{def=n:0.00000000000000000e0,id=s:coat_roughness,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=n:1.60000000000000009e0,id=s:coat_ior,kind=s:f,max=n:3.00000000000000000e0,min=n:1.00000000000000000e0,more=true},{def=n:0.00000000000000000e0,id=s:fuzz_weight,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=s:#ffffff,id=s:fuzz_color,kind=s:c,more=true},{def=n:5.00000000000000000e-1,id=s:fuzz_roughness,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=n:0.00000000000000000e0,id=s:thin_film_weight,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=n:5.00000000000000000e-1,id=s:thin_film_thickness,kind=s:f,max=n:2.00000000000000000e0,min=n:0.00000000000000000e0,more=true},{def=n:1.39999999999999991e0,id=s:thin_film_ior,kind=s:f,max=n:3.00000000000000000e0,min=n:1.00000000000000000e0,more=true}],outputs=[],params=[{def=s:uv,id=s:mapping,kind=s:enum,options=[s:uv,s:box,s:triplanar]},{def=n:1.00000000000000000e0,id=s:width,kind=s:float,max=n:1.00000000000000000e3,min=n:1.00000000000000002e-3},{def=n:1.00000000000000000e0,id=s:height,kind=s:float,max=n:1.00000000000000000e3,min=n:1.00000000000000002e-3},{def=n:4.00000000000000000e0,id=s:sharpness,kind=s:float,max=n:6.40000000000000000e1,min=n:1.00000000000000000e0},{def=n:1.00000000000000000e0,id=s:normal_strength,kind=s:float,max=n:8.00000000000000000e0,min=n:0.00000000000000000e0},{def=n:2.00000000000000004e-2,id=s:displacement_scale,kind=s:float,max=n:1.00000000000000000e1,min=n:0.00000000000000000e0},{def=false,id=s:thin_walled,kind=s:bool}],single=true,type=s:output},{cat=s:input,inputs=[],outputs=[{id=s:uv,kind=s:v2}],params=[{def=n:1.00000000000000000e0,id=s:repeat_u,kind=s:int,max=n:2.56000000000000000e2,min=n:1.00000000000000000e0},{def=n:1.00000000000000000e0,id=s:repeat_v,kind=s:int,max=n:2.56000000000000000e2,min=n:1.00000000000000000e0},{def=n:0.00000000000000000e0,id=s:offset_u,kind=s:float,max=n:1.00000000000000000e3,min=n:-1.00000000000000000e3},{def=n:0.00000000000000000e0,id=s:offset_v,kind=s:float,max=n:1.00000000000000000e3,min=n:-1.00000000000000000e3},{def=s:0,id=s:rotate,kind=s:enum,options=[s:0,s:90,s:180,s:270]}],single=false,type=s:texcoord},{cat=s:input,inputs=[],outputs=[{id=s:value,kind=s:f}],params=[{def=n:5.00000000000000000e-1,id=s:value,kind=s:float,max=n:1.00000000000000000e5,min=n:-1.00000000000000000e5}],single=false,type=s:value},{cat=s:input,inputs=[],outputs=[{id=s:color,kind=s:c}],params=[{def=s:#808080,id=s:color,kind=s:color}],single=false,type=s:rgb},{cat=s:texture,inputs=[{def=s:uv,id=s:uv,kind=s:v2,more=false}],outputs=[{id=s:color,kind=s:c},{id=s:alpha,kind=s:f}],params=[{def=s:,id=s:image,kind=s:image},{def=s:color,id=s:space,kind=s:enum,options=[s:color,s:data]}],single=false,type=s:image},{cat=s:texture,inputs=[{def=s:uv,id=s:uv,kind=s:v2,more=false}],outputs=[{id=s:color,kind=s:c},{id=s:roughness,kind=s:f},{id=s:height,kind=s:f}],params=[{def=s:brick-red,id=s:material,kind=s:library}],single=false,type=s:library},{cat=s:texture,inputs=[{def=s:uv,id=s:uv,kind=s:v2,more=false},{def=s:#e8e8e8,id=s:color1,kind=s:c,more=false},{def=s:#303030,id=s:color2,kind=s:c,more=false}],outputs=[{id=s:color,kind=s:c},{id=s:fac,kind=s:f}],params=[{def=n:8.00000000000000000e0,id=s:scale,kind=s:int,max=n:1.02400000000000000e3,min=n:1.00000000000000000e0}],single=false,type=s:checker},{cat=s:texture,inputs=[{def=s:uv,id=s:uv,kind=s:v2,more=false}],outputs=[{id=s:fac,kind=s:f},{id=s:color,kind=s:c}],params=[{def=n:4.00000000000000000e0,id=s:scale,kind=s:int,max=n:1.02400000000000000e3,min=n:1.00000000000000000e0},{def=n:4.00000000000000000e0,id=s:detail,kind=s:int,max=n:1.00000000000000000e1,min=n:1.00000000000000000e0},{def=n:5.00000000000000000e-1,id=s:roughness,kind=s:float,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0},{def=n:0.00000000000000000e0,id=s:seed,kind=s:int,max=n:9.99990000000000000e4,min=n:0.00000000000000000e0}],single=false,type=s:noise},{cat=s:texture,inputs=[{def=s:uv,id=s:uv,kind=s:v2,more=false}],outputs=[{id=s:distance,kind=s:f},{id=s:edge,kind=s:f},{id=s:color,kind=s:c}],params=[{def=n:6.00000000000000000e0,id=s:scale,kind=s:int,max=n:1.02400000000000000e3,min=n:1.00000000000000000e0},{def=n:1.00000000000000000e0,id=s:randomness,kind=s:float,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0},{def=s:euclidean,id=s:metric,kind=s:enum,options=[s:euclidean,s:manhattan]},{def=n:0.00000000000000000e0,id=s:seed,kind=s:int,max=n:9.99990000000000000e4,min=n:0.00000000000000000e0}],single=false,type=s:voronoi},{cat=s:texture,inputs=[{def=s:uv,id=s:uv,kind=s:v2,more=false}],outputs=[{id=s:fac,kind=s:f},{id=s:color,kind=s:c}],params=[{def=n:6.00000000000000000e0,id=s:bands,kind=s:int,max=n:1.02400000000000000e3,min=n:1.00000000000000000e0},{def=s:across,id=s:direction,kind=s:enum,options=[s:across,s:up,s:diagonal]},{def=s:sine,id=s:profile,kind=s:enum,options=[s:sine,s:saw,s:triangle]},{def=n:0.00000000000000000e0,id=s:distortion,kind=s:float,max=n:2.00000000000000000e1,min=n:0.00000000000000000e0},{def=n:2.00000000000000000e0,id=s:detail,kind=s:int,max=n:1.00000000000000000e1,min=n:1.00000000000000000e0},{def=n:0.00000000000000000e0,id=s:seed,kind=s:int,max=n:9.99990000000000000e4,min=n:0.00000000000000000e0}],single=false,type=s:wave},{cat=s:texture,inputs=[{def=s:uv,id=s:uv,kind=s:v2,more=false},{def=s:#9c4a35,id=s:color1,kind=s:c,more=false},{def=s:#7a3626,id=s:color2,kind=s:c,more=false},{def=s:#bdb5a8,id=s:mortar,kind=s:c,more=false}],outputs=[{id=s:color,kind=s:c},{id=s:fac,kind=s:f},{id=s:height,kind=s:f},{id=s:id,kind=s:f}],params=[{def=n:8.00000000000000000e0,id=s:rows,kind=s:int,max=n:2.56000000000000000e2,min=n:1.00000000000000000e0},{def=n:4.00000000000000000e0,id=s:columns,kind=s:int,max=n:2.56000000000000000e2,min=n:1.00000000000000000e0},{def=n:5.00000000000000000e-1,id=s:offset,kind=s:float,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0},{def=n:1.00000000000000002e-2,id=s:gap,kind=s:float,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0},{def=n:4.00000000000000008e-3,id=s:bevel,kind=s:float,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0},{def=n:0.00000000000000000e0,id=s:seed,kind=s:int,max=n:9.99990000000000000e4,min=n:0.00000000000000000e0}],single=false,type=s:brick},{cat=s:texture,inputs=[{def=s:uv,id=s:uv,kind=s:v2,more=false},{def=s:#eceae4,id=s:color,kind=s:c,more=false},{def=s:#a5a39e,id=s:grout,kind=s:c,more=false}],outputs=[{id=s:color,kind=s:c},{id=s:fac,kind=s:f},{id=s:height,kind=s:f},{id=s:id,kind=s:f}],params=[{def=n:4.00000000000000000e0,id=s:across,kind=s:int,max=n:2.56000000000000000e2,min=n:1.00000000000000000e0},{def=n:4.00000000000000000e0,id=s:up,kind=s:int,max=n:2.56000000000000000e2,min=n:1.00000000000000000e0},{def=n:1.49999999999999994e-1,id=s:variation,kind=s:float,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0},{def=n:1.00000000000000002e-2,id=s:gap,kind=s:float,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0},{def=n:4.00000000000000008e-3,id=s:bevel,kind=s:float,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0},{def=n:0.00000000000000000e0,id=s:seed,kind=s:int,max=n:9.99990000000000000e4,min=n:0.00000000000000000e0}],single=false,type=s:tiles},{cat=s:texture,inputs=[{def=s:uv,id=s:uv,kind=s:v2,more=false},{def=s:#c99a63,id=s:light,kind=s:c,more=false},{def=s:#7a4e2a,id=s:dark,kind=s:c,more=false}],outputs=[{id=s:color,kind=s:c},{id=s:fac,kind=s:f}],params=[{def=n:1.20000000000000000e1,id=s:rings,kind=s:int,max=n:2.56000000000000000e2,min=n:1.00000000000000000e0},{def=n:5.99999999999999978e-1,id=s:distortion,kind=s:float,max=n:1.00000000000000000e1,min=n:0.00000000000000000e0},{def=n:2.00000000000000000e0,id=s:sharpness,kind=s:float,max=n:1.60000000000000000e1,min=n:1.00000000000000006e-1},{def=n:2.00000000000000011e-1,id=s:grain,kind=s:float,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0},{def=n:0.00000000000000000e0,id=s:seed,kind=s:int,max=n:9.99990000000000000e4,min=n:0.00000000000000000e0}],single=false,type=s:wood},{cat=s:texture,inputs=[{def=s:uv,id=s:uv,kind=s:v2,more=false},{def=s:#e8e4dc,id=s:color,kind=s:c,more=false},{def=s:#5a5c60,id=s:vein,kind=s:c,more=false}],outputs=[{id=s:color,kind=s:c},{id=s:fac,kind=s:f}],params=[{def=n:3.00000000000000000e0,id=s:bands,kind=s:int,max=n:2.56000000000000000e2,min=n:1.00000000000000000e0},{def=n:3.00000000000000000e0,id=s:turbulence,kind=s:float,max=n:2.00000000000000000e1,min=n:0.00000000000000000e0},{def=n:5.00000000000000000e0,id=s:detail,kind=s:int,max=n:1.00000000000000000e1,min=n:1.00000000000000000e0},{def=n:8.00000000000000000e0,id=s:sharpness,kind=s:float,max=n:6.40000000000000000e1,min=n:1.00000000000000006e-1},{def=n:0.00000000000000000e0,id=s:seed,kind=s:int,max=n:9.99990000000000000e4,min=n:0.00000000000000000e0}],single=false,type=s:marble},{cat=s:texture,inputs=[{def=s:uv,id=s:uv,kind=s:v2,more=false}],outputs=[{id=s:fac,kind=s:f},{id=s:color,kind=s:c}],params=[{def=s:linear,id=s:kind,kind=s:enum,options=[s:linear,s:vertical,s:diagonal,s:quadratic,s:radial,s:spherical]}],single=false,type=s:gradient},{cat=s:texture,inputs=[{def=s:uv,id=s:uv,kind=s:v2,more=false},{def=s:#808080,id=s:color,kind=s:c,more=false},{def=s:#c8c4bc,id=s:worn,kind=s:c,more=false},{def=s:#3a3228,id=s:dirt,kind=s:c,more=false}],outputs=[{id=s:color,kind=s:c},{id=s:wear,kind=s:f},{id=s:grime,kind=s:f}],params=[{def=s:,id=s:curvature,kind=s:image},{def=s:,id=s:occlusion,kind=s:image},{def=n:5.00000000000000000e-1,id=s:edges,kind=s:float,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0},{def=n:5.00000000000000000e-1,id=s:grime,kind=s:float,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0},{def=n:8.00000000000000000e0,id=s:breakup,kind=s:int,max=n:2.56000000000000000e2,min=n:1.00000000000000000e0},{def=n:0.00000000000000000e0,id=s:seed,kind=s:int,max=n:9.99990000000000000e4,min=n:0.00000000000000000e0}],single=false,type=s:wear},{cat=s:color,inputs=[{def=n:5.00000000000000000e-1,id=s:fac,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=false},{def=s:#808080,id=s:a,kind=s:c,more=false},{def=s:#ffffff,id=s:b,kind=s:c,more=false}],outputs=[{id=s:color,kind=s:c}],params=[{def=s:mix,id=s:mode,kind=s:enum,options=[s:mix,s:multiply,s:add,s:subtract,s:screen,s:overlay,s:darken,s:lighten,s:difference]},{def=false,id=s:clamp,kind=s:bool}],single=false,type=s:mix},{cat=s:color,inputs=[{def=n:5.00000000000000000e-1,id=s:fac,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=false}],outputs=[{id=s:color,kind=s:c}],params=[{def=[{color=s:#000000,p=n:0.00000000000000000e0},{color=s:#ffffff,p=n:1.00000000000000000e0}],id=s:stops,kind=s:stops},{def=s:linear,id=s:interpolation,kind=s:enum,options=[s:linear,s:constant,s:smooth]}],single=false,type=s:ramp},{cat=s:color,inputs=[{def=s:#808080,id=s:color,kind=s:c,more=false},{def=n:5.00000000000000000e-1,id=s:hue,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=false},{def=n:1.00000000000000000e0,id=s:saturation,kind=s:f,max=n:2.00000000000000000e0,min=n:0.00000000000000000e0,more=false},{def=n:1.00000000000000000e0,id=s:value,kind=s:f,max=n:2.00000000000000000e0,min=n:0.00000000000000000e0,more=false},{def=n:1.00000000000000000e0,id=s:fac,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=false}],outputs=[{id=s:color,kind=s:c}],params=[],single=false,type=s:hsv},{cat=s:color,inputs=[{def=s:#808080,id=s:color,kind=s:c,more=false},{def=n:0.00000000000000000e0,id=s:bright,kind=s:f,max=n:1.00000000000000000e0,min=n:-1.00000000000000000e0,more=false},{def=n:0.00000000000000000e0,id=s:contrast,kind=s:f,max=n:1.00000000000000000e0,min=n:-1.00000000000000000e0,more=false}],outputs=[{id=s:color,kind=s:c}],params=[],single=false,type=s:brightcontrast},{cat=s:color,inputs=[{def=n:1.00000000000000000e0,id=s:fac,kind=s:f,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0,more=false},{def=s:#000000,id=s:color,kind=s:c,more=false}],outputs=[{id=s:color,kind=s:c}],params=[],single=false,type=s:invert},{cat=s:color,inputs=[{def=s:#808080,id=s:color,kind=s:c,more=false},{def=n:1.00000000000000000e0,id=s:gamma,kind=s:f,max=n:1.00000000000000000e1,min=n:1.00000000000000002e-2,more=false}],outputs=[{id=s:color,kind=s:c}],params=[],single=false,type=s:gamma},{cat=s:color,inputs=[{def=s:#808080,id=s:color,kind=s:c,more=false}],outputs=[{id=s:r,kind=s:f},{id=s:g,kind=s:f},{id=s:b,kind=s:f}],params=[],single=false,type=s:separate},{cat=s:color,inputs=[{def=n:0.00000000000000000e0,id=s:r,kind=s:f,more=false},{def=n:0.00000000000000000e0,id=s:g,kind=s:f,more=false},{def=n:0.00000000000000000e0,id=s:b,kind=s:f,more=false}],outputs=[{id=s:color,kind=s:c}],params=[],single=false,type=s:combine},{cat=s:math,inputs=[{def=n:5.00000000000000000e-1,id=s:a,kind=s:f,more=false},{def=n:5.00000000000000000e-1,id=s:b,kind=s:f,more=false},{def=n:0.00000000000000000e0,id=s:c,kind=s:f,more=false}],outputs=[{id=s:value,kind=s:f}],params=[{def=s:add,id=s:op,kind=s:enum,options=[s:add,s:subtract,s:multiply,s:divide,s:power,s:minimum,s:maximum,s:absolute,s:sqrt,s:sine,s:cosine,s:floor,s:fract,s:modulo,s:round,s:oneminus,s:greater,s:less,s:clamp,s:mix,s:smoothstep]},{def=false,id=s:clamp,kind=s:bool}],single=false,type=s:math},{cat=s:math,inputs=[{def=n:5.00000000000000000e-1,id=s:value,kind=s:f,more=false}],outputs=[{id=s:value,kind=s:f}],params=[{def=n:0.00000000000000000e0,id=s:from_min,kind=s:float},{def=n:1.00000000000000000e0,id=s:from_max,kind=s:float},{def=n:0.00000000000000000e0,id=s:to_min,kind=s:float},{def=n:1.00000000000000000e0,id=s:to_max,kind=s:float},{def=true,id=s:clamp,kind=s:bool}],single=false,type=s:maprange},{cat=s:vector,inputs=[{def=n:0.00000000000000000e0,id=s:height,kind=s:f,more=false},{def=[n:0.00000000000000000e0,n:0.00000000000000000e0,n:1.00000000000000000e0],id=s:normal,kind=s:v3,more=false}],outputs=[{id=s:normal,kind=s:v3}],params=[{def=n:1.00000000000000000e0,id=s:strength,kind=s:float,max=n:1.00000000000000000e1,min=n:0.00000000000000000e0},{def=n:5.00000000000000010e-3,id=s:distance,kind=s:float,max=n:1.00000000000000000e0,min=n:0.00000000000000000e0},{def=false,id=s:invert,kind=s:bool}],single=false,type=s:bump},{cat=s:vector,inputs=[{def=[n:5.00000000000000000e-1,n:5.00000000000000000e-1,n:1.00000000000000000e0],id=s:color,kind=s:c,more=false},{def=n:1.00000000000000000e0,id=s:strength,kind=s:f,max=n:1.00000000000000000e1,min=n:0.00000000000000000e0,more=false}],outputs=[{id=s:normal,kind=s:v3}],params=[{def=s:opengl,id=s:convention,kind=s:enum,options=[s:opengl,s:directx]}],single=false,type=s:normalmap}]}"#;

fn norm_num(x: f64) -> String {
    let s = format!("{x:.17e}");
    let (m, e) = s.split_once('e').unwrap();
    let n: i32 = e.parse().unwrap();
    format!("{m}e{n}")
}
fn canon(v: &Value) -> String {
    match v {
        Value::Null => "null".to_string(),
        Value::Bool(b) => {
            if *b {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        Value::Number(n) => format!("n:{}", norm_num(n.as_f64().unwrap_or(f64::NAN))),
        Value::String(s) => format!("s:{s}"),
        Value::Array(a) => format!("[{}]", a.iter().map(canon).collect::<Vec<_>>().join(",")),
        Value::Object(o) => {
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort();
            format!("{{{}}}", keys.iter().map(|k| format!("{k}={}", canon(&o[*k]))).collect::<Vec<_>>().join(","))
        }
    }
}
fn inp_json(i: &N::InputDef) -> Value {
    let mut o = json!({"id": i.id, "kind": i.kind, "def": i.def, "more": i.more});
    let m = o.as_object_mut().unwrap();
    if let Some(x) = i.min {
        m.insert("min".into(), json!(x));
    }
    if let Some(x) = i.max {
        m.insert("max".into(), json!(x));
    }
    o
}
fn pbr_json(i: &N::InputDef) -> Value {
    let mut o = json!({"id": i.id, "kind": i.kind, "def": i.def});
    let m = o.as_object_mut().unwrap();
    if let Some(x) = i.min {
        m.insert("min".into(), json!(x));
    }
    if let Some(x) = i.max {
        m.insert("max".into(), json!(x));
    }
    if i.more {
        m.insert("more".into(), json!(true));
    }
    o
}
fn param_json(p: &N::ParamDef) -> Value {
    let mut o = json!({"id": p.id, "kind": p.kind, "def": p.def});
    let m = o.as_object_mut().unwrap();
    if !p.options.is_empty() {
        m.insert("options".into(), json!(p.options));
    }
    if let Some(x) = p.min {
        m.insert("min".into(), json!(x));
    }
    if let Some(x) = p.max {
        m.insert("max".into(), json!(x));
    }
    o
}
fn round6(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}
fn f3(a: [f64; 3]) -> Value {
    json!([a[0], a[1], a[2]])
}

fn summary() -> Value {
    let mut lib = serde_json::Map::new();
    lib.insert(
        "hash".into(),
        json!([L::hash01(0.0, 0.0, 0.0), L::hash01(1.0, 2.0, 3.0), L::hash01(123456.0, 789.0, 42.0), L::hash01(-5.0, 7.0, 9.0)]),
    );
    lib.insert("smooth".into(), json!([L::smooth(0.0), L::smooth(0.25), L::smooth(0.5), L::smooth(0.9)]));
    lib.insert(
        "vnoise".into(),
        json!([L::vnoise(0.3, 0.7, 4.0, 4.0, 1.0), L::vnoise(-2.5, 3.25, 8.0, 8.0, 5.0), L::vnoise(1.999, 0.001, 4.0, 4.0, 0.0)]),
    );
    lib.insert(
        "fbm".into(),
        json!([
            L::fbm(0.3, 0.7, 4.0, 4.0, 4, 0.5, 1.0),
            L::fbm(1.5, -0.25, 2.0, 3.0, 6, 0.7, 12345.0),
            L::fbm(0.1, 0.2, 4.0, 4.0, 0, 0.5, 1.0)
        ]),
    );
    let mut v1 = [0.0; 4];
    L::voronoi(0.3, 0.7, 4.0, 4.0, 1.0, 1.0, false, &mut v1);
    let mut v2 = [0.0; 4];
    L::voronoi(2.2, 5.8, 6.0, 6.0, 0.5, 99.0, true, &mut v2);
    lib.insert("voronoi".into(), json!([v1.to_vec(), v2.to_vec()]));
    lib.insert(
        "wave".into(),
        json!([
            L::wave_profile(0.1, 0),
            L::wave_profile(0.1, 1),
            L::wave_profile(0.1, 2),
            L::wave_profile(1.9, 0),
            L::wave_profile(-0.3, 2)
        ]),
    );
    lib.insert("srgb".into(), json!([L::srgb_decode(0.5), L::srgb_decode(0.01), L::srgb_encode(0.5), L::srgb_encode(0.001)]));
    lib.insert(
        "hex".into(),
        json!([
            f3(L::hex_linear("#ff8000")),
            f3(L::hex_linear("#000000")),
            f3(L::hex_linear("bad")),
            L::linear_hex([0.5, 0.2, 0.9]),
            L::linear_hex([-1.0, 2.0, 0.5])
        ]),
    );
    lib.insert("lum".into(), json!(L::luminance([0.2, 0.4, 0.6])));
    let mut h = [0.2, 0.4, 0.6];
    L::rgb_to_hsv(&mut h);
    let hsv = h;
    L::hsv_to_rgb(&mut h);
    lib.insert("hsv".into(), json!({"hsv": hsv.to_vec(), "rgb": h.to_vec()}));
    let mut h2 = [0.9, 0.1, 0.3];
    L::rgb_to_hsv(&mut h2);
    let hsv2 = h2;
    L::hsv_to_rgb(&mut h2);
    lib.insert("hsv2".into(), json!({"hsv": hsv2.to_vec(), "rgb": h2.to_vec()}));
    lib.insert("wgslLen".into(), json!(L::WGSL_LIB.chars().count() as u64));
    lib.insert("wgslHead".into(), json!(L::WGSL_LIB.chars().take(60).collect::<String>()));

    let kinds: serde_json::Map<String, Value> = N::KINDS.iter().map(|(k, v)| (k.to_string(), json!(v))).collect();
    let pbr: Vec<Value> = N::pbr_inputs().iter().map(pbr_json).collect();
    let mut types: Vec<Value> = Vec::new();
    for t in N::node_defs() {
        types.push(json!({
            "type": t.ty, "cat": t.cat, "single": t.single,
            "inputs": t.inputs.iter().map(inp_json).collect::<Vec<_>>(),
            "outputs": t.outputs.iter().map(|o| json!({"id": o.id, "kind": o.kind})).collect::<Vec<_>>(),
            "params": t.params.iter().map(param_json).collect::<Vec<_>>(),
        }));
    }
    let mut dv = serde_json::Map::new();
    let mut dp = serde_json::Map::new();
    for t in N::node_defs() {
        dv.insert(t.ty.to_string(), N::default_values(t.ty));
        dp.insert(t.ty.to_string(), N::default_params(t.ty));
    }
    let mut arity = serde_json::Map::new();
    for op in N::MATH_OPS {
        if let Some(a) = N::math_arity(op) {
            arity.insert(op.to_string(), json!(a));
        }
    }
    let stops_cases = json!([
        {"p": 0.5, "color": "#FF0000"},
        {"p": 0.2, "color": "#00ff00"},
        {"p": 0.7, "color": "bad"},
        {"p": "x", "color": "#000000"},
        {"p": 2, "color": "#0000FF"},
        {"p": -1, "color": "#FFFFFF"}
    ]);
    let many: Vec<Value> = (0..20).map(|i| json!({"p": i as f64 / 20.0, "color": "#000000"})).collect();
    let clean_stops_cases = json!([
        N::clean_stops(None),
        N::clean_stops(Some(&json!([]))),
        N::clean_stops(Some(&stops_cases)),
        N::clean_stops(Some(&Value::Array(many))).as_array().map(|a| a.len()).unwrap_or(0)
    ]);
    let im = N::Img { w: 2, h: 2, data: vec![10, 20, 30, 255, 40, 50, 60, 128, 70, 80, 90, 255, 100, 110, 120, 0] };
    let mut img_at = Vec::new();
    for (u, v) in [(0.0, 0.0), (0.25, 0.25), (0.5, 0.5), (0.75, 0.1), (-0.2, 1.3), (1.25, -0.25)] {
        let mut t = [0.0; 4];
        N::image_at(&im, u, v, &mut t);
        img_at.push(json!([round6(t[0]), round6(t[1]), round6(t[2]), round6(t[3])]));
    }
    json!({
        "lib": Value::Object(lib),
        "kinds": Value::Object(kinds),
        "categories": N::CATEGORIES,
        "pbr": pbr,
        "mix": N::MIX_MODES,
        "mathOps": N::MATH_OPS,
        "mathArity": Value::Object(arity),
        "types": types,
        "defaultValues": Value::Object(dv),
        "defaultParams": Value::Object(dp),
        "defMissing": [N::default_values("nope"), N::default_params("nope")],
        "cleanStops": clean_stops_cases,
        "imageAt": img_at,
    })
}

#[test]
fn shading_nodes_oracle() {
    let got = canon(&summary());
    if got != ORACLE {
        let i = got.bytes().zip(ORACLE.bytes()).position(|(a, b)| a != b).unwrap_or(got.len().min(ORACLE.len()));
        let lo = i.saturating_sub(120);
        panic!(
            "shading oracle mismatch at byte {i}:\n got: {}\nwant: {}",
            &got[lo..(i + 200).min(got.len())],
            &ORACLE[lo..(i + 200).min(ORACLE.len())]
        );
    }
}
