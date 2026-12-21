//! Oracle from node with app/shading/bake.js, images.js, graph.js at modelcraft-v0.14.0: IMG_SIZE, LAYER_INPUTS,
//! planBake, bakeMaterial (size 8, 2 × 2 test image) and finishBake (synthetic pixels size 4) with every layer checksum
//! and record field, plan on an empty-links graph, imageKeys and resample (up, down, flip). Canonical JSON dump.
use std::collections::HashMap;

use cc_m3d::shading_bake as B;
use cc_m3d::shading_graph as G;
use cc_m3d::shading_images as I;
use cc_m3d::shading_nodes::Img;
use serde_json::{Value, json};

const ORACLE: &str = r#"{IMG_SIZE=n:5.12000000000000000e2,bake8={color=s:#cc6633,displacementScale=n:2.99999999999999989e-2,flags={metal=true,normal=true,opacity=true,rough=true},glass=n:3.08197859001595742e-1,height={len=n:6.40000000000000000e1,vals=[n:6.25000000000000000e-2,n:1.87500000000000000e-1,n:3.12500000000000000e-1,n:4.37500000000000000e-1,n:5.62500000000000000e-1,n:6.87500000000000000e-1,n:8.12500000000000000e-1,n:9.37500000000000000e-1,n:6.25000000000000000e-2,n:1.87500000000000000e-1,n:3.12500000000000000e-1,n:4.37500000000000000e-1,n:5.62500000000000000e-1,n:6.87500000000000000e-1,n:8.12500000000000000e-1,n:9.37500000000000000e-1,n:6.25000000000000000e-2,n:1.87500000000000000e-1,n:3.12500000000000000e-1,n:4.37500000000000000e-1,n:5.62500000000000000e-1,n:6.87500000000000000e-1,n:8.12500000000000000e-1,n:9.37500000000000000e-1,n:6.25000000000000000e-2,n:1.87500000000000000e-1,n:3.12500000000000000e-1,n:4.37500000000000000e-1,n:5.62500000000000000e-1,n:6.87500000000000000e-1,n:8.12500000000000000e-1,n:9.37500000000000000e-1,n:6.25000000000000000e-2,n:1.87500000000000000e-1,n:3.12500000000000000e-1,n:4.37500000000000000e-1,n:5.62500000000000000e-1,n:6.87500000000000000e-1,n:8.12500000000000000e-1,n:9.37500000000000000e-1,n:6.25000000000000000e-2,n:1.87500000000000000e-1,n:3.12500000000000000e-1,n:4.37500000000000000e-1,n:5.62500000000000000e-1,n:6.87500000000000000e-1,n:8.12500000000000000e-1,n:9.37500000000000000e-1,n:6.25000000000000000e-2,n:1.87500000000000000e-1,n:3.12500000000000000e-1,n:4.37500000000000000e-1,n:5.62500000000000000e-1,n:6.87500000000000000e-1,n:8.12500000000000000e-1,n:9.37500000000000000e-1,n:6.25000000000000000e-2,n:1.87500000000000000e-1,n:3.12500000000000000e-1,n:4.37500000000000000e-1,n:5.62500000000000000e-1,n:6.87500000000000000e-1,n:8.12500000000000000e-1,n:9.37500000000000000e-1]},layers={base={at=[n:2.04000000000000000e2,n:2.04000000000000000e2],first=[n:2.04000000000000000e2,n:1.02000000000000000e2,n:5.10000000000000000e1,n:8.90000000000000000e1,n:2.04000000000000000e2,n:1.02000000000000000e2,n:5.10000000000000000e1,n:8.90000000000000000e1,n:2.04000000000000000e2,n:1.02000000000000000e2,n:5.10000000000000000e1,n:8.90000000000000000e1,n:2.04000000000000000e2,n:1.02000000000000000e2,n:5.10000000000000000e1,n:8.90000000000000000e1],len=n:2.56000000000000000e2,sum=n:3.65523200000000000e6},data={at=[n:1.29000000000000000e2,n:1.26000000000000000e2],first=[n:1.26000000000000000e2,n:1.19000000000000000e2,n:0.00000000000000000e0,n:1.14000000000000000e2,n:1.30000000000000000e2,n:1.20000000000000000e2,n:0.00000000000000000e0,n:1.42000000000000000e2,n:1.33000000000000000e2,n:1.23000000000000000e2,n:2.55000000000000000e2,n:7.40000000000000000e1,n:1.29000000000000000e2,n:1.22000000000000000e2,n:2.55000000000000000e2,n:6.70000000000000000e1],len=n:2.56000000000000000e2,sum=n:4.28875800000000000e6},emit={at=[n:2.55000000000000000e2,n:1.70000000000000000e1],first=[n:1.70000000000000000e1,n:3.40000000000000000e1,n:5.10000000000000000e1,n:2.55000000000000000e2,n:1.70000000000000000e1,n:3.40000000000000000e1,n:5.10000000000000000e1,n:2.55000000000000000e2,n:2.55000000000000000e2,n:2.55000000000000000e2,n:2.55000000000000000e2,n:2.55000000000000000e2,n:2.55000000000000000e2,n:2.55000000000000000e2,n:2.55000000000000000e2,n:2.55000000000000000e2],len=n:2.56000000000000000e2,sum=n:5.67392000000000000e6}},linked=[s:base_color,s:specular_roughness,s:base_metalness,s:geometry_opacity,s:emission_color,s:displacement,s:normal,s:coat_weight,s:specular_color,s:transmission_weight,s:fuzz_weight,s:specular_weight,s:subsurface_color],mapping=n:1.00000000000000000e0,metal=n:5.00000000000000000e-1,normalStrength=n:1.50000000000000000e0,notes=[s:specular_weight,s:specular_color,s:transmission_weight,s:subsurface_color,s:coat_weight,s:fuzz_weight],opacity=n:5.27328431372549145e-1,pbr={base_color=[n:6.03827036941668283e-1,n:6.03828788040951081e-1,n:6.03827640769007190e-1],base_diffuse_roughness=n:0.00000000000000000e0,base_metalness=n:5.00000000000000000e-1,base_weight=n:1.00000000000000000e0,coat_color=[n:9.99999499999999930e-1,n:1.00000240000000007e0,n:1.00000050000000007e0],coat_ior=n:1.60000000000000009e0,coat_roughness=n:0.00000000000000000e0,coat_weight=n:4.07867591108553418e-1,emission_color=[n:5.05217869524871244e-1,n:5.07749752084123651e-1,n:5.15331897510849957e-1],emission_luminance=n:0.00000000000000000e0,fuzz_color=[n:9.99999499999999930e-1,n:1.00000240000000007e0,n:1.00000050000000007e0],fuzz_roughness=n:5.00000000000000000e-1,fuzz_weight=n:2.57106891874960053e-1,geometry_opacity=n:5.27328431372549145e-1,geometry_thin_walled=true,specular_color=[n:4.71981116789206234e-1,n:4.90495043000054531e-1,n:5.28046227959357739e-1],specular_ior=n:1.50000000000000000e0,specular_roughness=n:5.00000000000000000e-1,specular_roughness_anisotropy=n:0.00000000000000000e0,specular_weight=n:2.25791279962346436e-1,subsurface_color=[n:5.96133230834296146e-1,n:5.90435340987150004e-1,n:5.59730427849912671e-1],subsurface_radius=n:1.00000000000000000e0,subsurface_weight=n:0.00000000000000000e0,thin_film_ior=n:1.39999999999999991e0,thin_film_thickness=n:5.00000000000000000e-1,thin_film_weight=n:0.00000000000000000e0,transmission_color=[n:9.99999499999999930e-1,n:1.00000240000000007e0,n:1.00000050000000007e0],transmission_depth=n:0.00000000000000000e0,transmission_weight=n:3.08197859001595742e-1},rough=n:3.49019607843137014e-1,sharpness=n:6.00000000000000000e0,size=[n:4.00000000000000022e-1,n:2.00000000000000011e-1]},dropped=n:1.00000000000000000e0,finish={color=s:#3e7a89,displacementScale=n:2.99999999999999989e-2,flags={metal=true,normal=true,opacity=true,rough=true},glass=n:3.08197859001595742e-1,height={len=n:1.60000000000000000e1,vals=[n:0.00000000000000000e0,n:6.25000000000000000e-2,n:1.25000000000000000e-1,n:1.87500000000000000e-1,n:2.50000000000000000e-1,n:3.12500000000000000e-1,n:3.75000000000000000e-1,n:4.37500000000000000e-1,n:5.00000000000000000e-1,n:5.62500000000000000e-1,n:6.25000000000000000e-1,n:6.87500000000000000e-1,n:7.50000000000000000e-1,n:8.12500000000000000e-1,n:8.75000000000000000e-1,n:9.37500000000000000e-1]},layers={base={at=[],first=[n:0.00000000000000000e0,n:5.00000000000000000e0,n:9.00000000000000000e0,n:1.00000000000000000e0,n:7.00000000000000000e0,n:1.80000000000000000e1,n:3.80000000000000000e1,n:4.00000000000000000e0,n:1.40000000000000000e1,n:3.10000000000000000e1,n:6.70000000000000000e1,n:7.00000000000000000e0,n:2.10000000000000000e1,n:4.40000000000000000e1,n:9.60000000000000000e1,n:1.00000000000000000e1],len=n:6.40000000000000000e1,sum=n:1.90224000000000000e5},data={at=[],first=[n:0.00000000000000000e0,n:0.00000000000000000e0,n:3.00000000000000000e0,n:7.00000000000000000e0,n:5.00000000000000000e0,n:1.10000000000000000e1,n:2.00000000000000000e1,n:3.00000000000000000e1,n:1.00000000000000000e1,n:2.20000000000000000e1,n:3.70000000000000000e1,n:5.30000000000000000e1,n:1.50000000000000000e1,n:3.30000000000000000e1,n:5.40000000000000000e1,n:7.60000000000000000e1],len=n:6.40000000000000000e1,sum=n:2.15744000000000000e5},emit={at=[],first=[n:0.00000000000000000e0,n:2.00000000000000000e0,n:4.00000000000000000e0,n:2.55000000000000000e2,n:3.10000000000000000e1,n:3.90000000000000000e1,n:4.50000000000000000e1,n:2.55000000000000000e2,n:6.20000000000000000e1,n:7.60000000000000000e1,n:8.60000000000000000e1,n:2.55000000000000000e2,n:9.30000000000000000e1,n:1.13000000000000000e2,n:1.27000000000000000e2,n:2.55000000000000000e2],len=n:6.40000000000000000e1,sum=n:3.31744000000000000e5}},linked=[s:base_color,s:specular_roughness,s:base_metalness,s:geometry_opacity,s:emission_color,s:displacement,s:normal,s:coat_weight,s:specular_color,s:transmission_weight,s:fuzz_weight,s:specular_weight,s:subsurface_color],mapping=n:1.00000000000000000e0,metal=n:4.49019607843137214e-1,normalStrength=n:1.50000000000000000e0,notes=[s:specular_weight,s:specular_color,s:transmission_weight,s:subsurface_color,s:coat_weight,s:fuzz_weight],opacity=n:3.90196078431372495e-1,pbr={base_color=[n:6.03827036941668283e-1,n:6.03828788040951081e-1,n:6.03827640769007190e-1],base_diffuse_roughness=n:0.00000000000000000e0,base_metalness=n:4.49019607843137214e-1,base_weight=n:1.00000000000000000e0,coat_color=[n:9.99999499999999930e-1,n:1.00000240000000007e0,n:1.00000050000000007e0],coat_ior=n:1.60000000000000009e0,coat_roughness=n:0.00000000000000000e0,coat_weight=n:4.07867591108553418e-1,emission_color=[n:2.65170864781555216e-1,n:2.36311714166195119e-1,n:2.80251841080396080e-1],emission_luminance=n:0.00000000000000000e0,fuzz_color=[n:9.99999499999999930e-1,n:1.00000240000000007e0,n:1.00000050000000007e0],fuzz_roughness=n:5.00000000000000000e-1,fuzz_weight=n:2.57106891874960053e-1,geometry_opacity=n:3.90196078431372495e-1,geometry_thin_walled=true,specular_color=[n:4.71981116789206234e-1,n:4.90495043000054531e-1,n:5.28046227959357739e-1],specular_ior=n:1.50000000000000000e0,specular_roughness=n:5.00000000000000000e-1,specular_roughness_anisotropy=n:0.00000000000000000e0,specular_weight=n:2.25791279962346436e-1,subsurface_color=[n:5.96133230834296146e-1,n:5.90435340987150004e-1,n:5.59730427849912671e-1],subsurface_radius=n:1.00000000000000000e0,subsurface_weight=n:0.00000000000000000e0,thin_film_ior=n:1.39999999999999991e0,thin_film_thickness=n:5.00000000000000000e-1,thin_film_weight=n:0.00000000000000000e0,transmission_color=[n:9.99999499999999930e-1,n:1.00000240000000007e0,n:1.00000050000000007e0],transmission_depth=n:0.00000000000000000e0,transmission_weight=n:3.08197859001595742e-1},rough=n:9.21568627450980449e-2,sharpness=n:6.00000000000000000e0,size=[n:4.00000000000000022e-1,n:2.00000000000000011e-1]},imageKeys=[s:img1,s:imgc,s:imgo,s:lib:brick-red:albedo,s:lib:brick-red:data],layerInputs={base=[s:base_color,s:specular_roughness],data=[s:normal,s:base_metalness,s:geometry_opacity],emit=[s:emission_color],height=[s:displacement]},plan={averaged=[s:specular_weight,s:specular_color,s:transmission_weight,s:subsurface_color,s:coat_weight,s:fuzz_weight],linked=[s:base_color,s:specular_roughness,s:base_metalness,s:geometry_opacity,s:emission_color,s:displacement,s:normal,s:coat_weight,s:specular_color,s:transmission_weight,s:fuzz_weight,s:specular_weight,s:subsurface_color],need={base=true,data=true,emit=true,height=true}},planEmpty={averaged=[],linked=[],need={base=false,data=false,emit=false,height=false}},raw={format=s:cc-material,links=[{from=[n:2.00000000000000000e0,s:color],to=[n:1.00000000000000000e0,s:base_color]},{from=[n:3.00000000000000000e0,s:value],to=[n:1.00000000000000000e0,s:specular_roughness]},{from=[n:4.00000000000000000e0,s:fac],to=[n:1.00000000000000000e0,s:base_metalness]},{from=[n:5.00000000000000000e0,s:fac],to=[n:1.00000000000000000e0,s:geometry_opacity]},{from=[n:6.00000000000000000e0,s:color],to=[n:1.00000000000000000e0,s:emission_color]},{from=[n:7.00000000000000000e0,s:fac],to=[n:1.00000000000000000e0,s:displacement]},{from=[n:1.10000000000000000e1,s:normal],to=[n:1.00000000000000000e0,s:normal]},{from=[n:8.00000000000000000e0,s:distance],to=[n:1.00000000000000000e0,s:coat_weight]},{from=[n:8.00000000000000000e0,s:color],to=[n:1.00000000000000000e0,s:specular_color]},{from=[n:9.00000000000000000e0,s:fac],to=[n:1.00000000000000000e0,s:transmission_weight]},{from=[n:1.00000000000000000e1,s:value],to=[n:1.00000000000000000e0,s:fuzz_weight]},{from=[n:2.00000000000000000e0,s:color],to=[n:1.00000000000000000e0,s:specular_weight]},{from=[n:1.30000000000000000e1,s:color],to=[n:1.00000000000000000e0,s:subsurface_color]},{from=[n:5.00000000000000000e0,s:fac],to=[n:1.10000000000000000e1,s:height]},{from=[n:4.00000000000000000e0,s:fac],to=[n:6.00000000000000000e0,s:fac]},{from=[n:9.00000000000000000e0,s:color],to=[n:1.20000000000000000e1,s:color]},{from=[n:1.20000000000000000e1,s:normal],to=[n:3.00000000000000000e0,s:value]},{from=[n:4.00000000000000000e0,s:fac],to=[n:1.00000000000000000e1,s:a]},{from=[n:5.00000000000000000e0,s:fac],to=[n:1.00000000000000000e1,s:b]}],name=s:bake,nodes=[{id=n:1.00000000000000000e0,params={displacement_scale=n:2.99999999999999989e-2,height=n:2.00000000000000011e-1,mapping=s:box,normal_strength=n:1.50000000000000000e0,sharpness=n:6.00000000000000000e0,thin_walled=true,width=n:4.00000000000000022e-1},type=s:output},{id=n:2.00000000000000000e0,params={color=s:#cc6633},type=s:rgb},{id=n:3.00000000000000000e0,params={value=n:3.49999999999999978e-1},type=s:value},{id=n:4.00000000000000000e0,params={scale=n:4.00000000000000000e0},type=s:checker},{id=n:5.00000000000000000e0,params={detail=n:2.00000000000000000e0,roughness=n:5.99999999999999978e-1,scale=n:5.00000000000000000e0,seed=n:4.00000000000000000e0},type=s:noise},{id=n:6.00000000000000000e0,params={interpolation=s:smooth,stops=[{color=s:#112233,p=n:0.00000000000000000e0},{color=s:#ff8800,p=n:5.00000000000000000e-1},{color=s:#ffffff,p=n:1.00000000000000000e0}]},type=s:ramp},{id=n:7.00000000000000000e0,params={kind=s:linear},type=s:gradient},{id=n:8.00000000000000000e0,params={metric=s:euclidean,randomness=n:6.99999999999999956e-1,scale=n:4.00000000000000000e0,seed=n:2.00000000000000000e0},type=s:voronoi},{id=n:9.00000000000000000e0,params={distortion=n:5.00000000000000000e-1,grain=n:2.00000000000000011e-1,rings=n:8.00000000000000000e0,seed=n:3.00000000000000000e0,sharpness=n:2.00000000000000000e0},type=s:wood},{id=n:1.00000000000000000e1,params={clamp=false,op=s:multiply},type=s:math,values={a=n:5.00000000000000000e-1,b=n:5.00000000000000000e-1}},{id=n:1.10000000000000000e1,params={distance=n:1.00000000000000002e-2,invert=false,strength=n:1.19999999999999996e0},type=s:bump},{id=n:1.20000000000000000e1,params={convention=s:opengl},type=s:normalmap},{id=n:1.30000000000000000e1,params={across=n:3.00000000000000000e0,bevel=n:1.00000000000000002e-2,gap=n:2.00000000000000004e-2,seed=n:5.00000000000000000e0,up=n:3.00000000000000000e0,variation=n:2.00000000000000011e-1},type=s:tiles}],version=n:1.00000000000000000e0},resample=[{first=[n:8.80000000000000000e1,n:1.01000000000000000e2,n:1.14000000000000000e2,n:1.27000000000000000e2,n:8.70000000000000000e1,n:1.00000000000000000e2,n:1.13000000000000000e2,n:1.26000000000000000e2,n:8.70000000000000000e1,n:1.00000000000000000e2,n:1.13000000000000000e2,n:1.26000000000000000e2,n:8.70000000000000000e1,n:1.00000000000000000e2,n:1.13000000000000000e2,n:1.26000000000000000e2],h=n:5.12000000000000000e2,len=n:1.04857600000000000e6,picks=[n:8.80000000000000000e1,n:1.01000000000000000e2,n:1.14000000000000000e2,n:1.27000000000000000e2,n:3.60000000000000000e1,n:1.27000000000000000e2,n:1.16000000000000000e2],sum=n:6.62526282956800000e13,w=n:5.12000000000000000e2},{first=[n:1.25000000000000000e2,n:1.38000000000000000e2,n:8.70000000000000000e1,n:1.00000000000000000e2,n:1.25000000000000000e2,n:1.38000000000000000e2,n:8.70000000000000000e1,n:1.00000000000000000e2,n:1.24000000000000000e2,n:1.37000000000000000e2,n:8.70000000000000000e1,n:1.00000000000000000e2,n:1.23000000000000000e2,n:1.36000000000000000e2,n:8.70000000000000000e1,n:1.00000000000000000e2],h=n:5.12000000000000000e2,len=n:1.04857600000000000e6,picks=[n:1.25000000000000000e2,n:1.38000000000000000e2,n:8.70000000000000000e1,n:1.00000000000000000e2,n:1.29000000000000000e2,n:1.00000000000000000e2,n:1.27000000000000000e2],sum=n:6.71534930149240000e13,w=n:5.12000000000000000e2},{first=[n:2.40000000000000000e1,n:3.70000000000000000e1,n:5.00000000000000000e1,n:6.30000000000000000e1,n:7.60000000000000000e1,n:8.90000000000000000e1,n:1.02000000000000000e2,n:1.15000000000000000e2,n:1.28000000000000000e2,n:1.41000000000000000e2,n:1.54000000000000000e2,n:1.67000000000000000e2,n:1.80000000000000000e2,n:1.93000000000000000e2,n:2.06000000000000000e2,n:2.19000000000000000e2],h=n:5.12000000000000000e2,len=n:1.04857600000000000e6,picks=[n:2.40000000000000000e1,n:3.70000000000000000e1,n:5.00000000000000000e1,n:6.30000000000000000e1,n:3.20000000000000000e1,n:1.13000000000000000e2,n:1.55000000000000000e2],sum=n:7.00937582673920000e13,w=n:5.12000000000000000e2},{first=[n:3.10000000000000000e1,n:4.40000000000000000e1,n:5.70000000000000000e1,n:7.00000000000000000e1,n:8.30000000000000000e1,n:9.60000000000000000e1,n:1.09000000000000000e2,n:1.22000000000000000e2,n:1.35000000000000000e2,n:1.48000000000000000e2,n:1.61000000000000000e2,n:1.74000000000000000e2,n:1.87000000000000000e2,n:2.00000000000000000e2,n:2.13000000000000000e2,n:2.26000000000000000e2],h=n:5.12000000000000000e2,len=n:1.04857600000000000e6,picks=[n:3.10000000000000000e1,n:4.40000000000000000e1,n:5.70000000000000000e1,n:7.00000000000000000e1,n:1.91000000000000000e2,n:1.80000000000000000e1,n:1.60000000000000000e2],sum=n:7.00941195018240000e13,w=n:5.12000000000000000e2},{first=[n:3.80000000000000000e1,n:5.10000000000000000e1,n:6.40000000000000000e1,n:7.70000000000000000e1,n:9.00000000000000000e1,n:1.03000000000000000e2,n:1.16000000000000000e2,n:1.29000000000000000e2,n:1.42000000000000000e2,n:1.55000000000000000e2,n:1.68000000000000000e2,n:1.81000000000000000e2,n:1.94000000000000000e2,n:2.07000000000000000e2,n:2.20000000000000000e2,n:2.33000000000000000e2],h=n:5.12000000000000000e2,len=n:1.04857600000000000e6,picks=[n:3.80000000000000000e1,n:5.10000000000000000e1,n:6.40000000000000000e1,n:7.70000000000000000e1,n:1.38000000000000000e2,n:1.97000000000000000e2,n:2.43000000000000000e2],sum=n:7.00939862014720000e13,w=n:5.12000000000000000e2}]}"#;
const RAW: &str = r##"{"format":"cc-material","version":1,"name":"bake","nodes":[{"id":1,"type":"output","params":{"width":0.4,"height":0.2,"sharpness":6,"normal_strength":1.5,"displacement_scale":0.03,"thin_walled":true,"mapping":"box"}},{"id":2,"type":"rgb","params":{"color":"#cc6633"}},{"id":3,"type":"value","params":{"value":0.35}},{"id":4,"type":"checker","params":{"scale":4}},{"id":5,"type":"noise","params":{"scale":5,"detail":2,"roughness":0.6,"seed":4}},{"id":6,"type":"ramp","params":{"stops":[{"p":0,"color":"#112233"},{"p":0.5,"color":"#ff8800"},{"p":1,"color":"#ffffff"}],"interpolation":"smooth"}},{"id":7,"type":"gradient","params":{"kind":"linear"}},{"id":8,"type":"voronoi","params":{"scale":4,"randomness":0.7,"metric":"euclidean","seed":2}},{"id":9,"type":"wood","params":{"rings":8,"distortion":0.5,"sharpness":2,"grain":0.2,"seed":3}},{"id":10,"type":"math","params":{"op":"multiply","clamp":false},"values":{"a":0.5,"b":0.5}},{"id":11,"type":"bump","params":{"strength":1.2,"distance":0.01,"invert":false}},{"id":12,"type":"normalmap","params":{"convention":"opengl"}},{"id":13,"type":"tiles","params":{"across":3,"up":3,"variation":0.2,"gap":0.02,"bevel":0.01,"seed":5}}],"links":[{"from":[2,"color"],"to":[1,"base_color"]},{"from":[3,"value"],"to":[1,"specular_roughness"]},{"from":[4,"fac"],"to":[1,"base_metalness"]},{"from":[5,"fac"],"to":[1,"geometry_opacity"]},{"from":[6,"color"],"to":[1,"emission_color"]},{"from":[7,"fac"],"to":[1,"displacement"]},{"from":[11,"normal"],"to":[1,"normal"]},{"from":[8,"distance"],"to":[1,"coat_weight"]},{"from":[8,"color"],"to":[1,"specular_color"]},{"from":[9,"fac"],"to":[1,"transmission_weight"]},{"from":[10,"value"],"to":[1,"fuzz_weight"]},{"from":[2,"color"],"to":[1,"specular_weight"]},{"from":[13,"color"],"to":[1,"subsurface_color"]},{"from":[5,"fac"],"to":[11,"height"]},{"from":[4,"fac"],"to":[6,"fac"]},{"from":[9,"color"],"to":[12,"color"]},{"from":[12,"normal"],"to":[3,"value"]},{"from":[4,"fac"],"to":[10,"a"]},{"from":[5,"fac"],"to":[10,"b"]}]}"##;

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
fn r6(x: f64) -> f64 {
    cc_m3d::js::round(x * 1e6) / 1e6
}
fn cks_b(a: &Option<Vec<u8>>) -> Value {
    match a {
        None => Value::Null,
        Some(a) => {
            let sum: f64 = a.iter().enumerate().map(|(i, b)| (i as f64 + 1.0) * *b as f64).sum();
            let first: Vec<Value> = a.iter().take(16).map(|b| json!(*b)).collect();
            let at: Vec<Value> = if a.len() > 200 { vec![json!(a[100]), json!(a[200])] } else { vec![] };
            json!({"len": a.len(), "sum": sum, "first": first, "at": at})
        }
    }
}
fn cks_f(a: &Option<Vec<f32>>) -> Value {
    match a {
        None => Value::Null,
        Some(a) => json!({"len": a.len(), "vals": a.iter().map(|x| json!(r6(*x as f64))).collect::<Vec<_>>()}),
    }
}
fn sum_bake(b: &B::Bake) -> Value {
    json!({
        "pbr": Value::Object(b.pbr.clone()),
        "layers": {"base": cks_b(&b.base), "data": cks_b(&b.data), "emit": cks_b(&b.emit)},
        "height": cks_f(&b.height),
        "flags": {"rough": b.flags_rough, "normal": b.flags_normal, "metal": b.flags_metal, "opacity": b.flags_opacity},
        "size": [b.size[0], b.size[1]],
        "mapping": b.mapping,
        "sharpness": b.sharpness,
        "normalStrength": b.normal_strength,
        "displacementScale": b.displacement_scale,
        "color": b.color,
        "rough": b.rough,
        "metal": b.metal,
        "opacity": b.opacity,
        "glass": b.glass,
        "notes": b.notes,
        "linked": b.linked,
    })
}
fn images() -> HashMap<String, Img> {
    let data: Vec<u8> = vec![200, 100, 50, 255, 40, 80, 120, 200, 10, 20, 30, 128, 250, 240, 230, 255];
    let mut m = HashMap::new();
    for k in ["img1", "lib:brick-red:albedo", "lib:brick-red:data", "imgc", "imgo"] {
        m.insert(k.to_string(), Img { w: 2, h: 2, data: data.clone() });
    }
    m
}

fn summary() -> Value {
    let raw: Value = serde_json::from_str(RAW).unwrap();
    let cleaned = G::clean_graph(Some(&raw));
    let imgs = images();
    let plan = B::plan_bake(&cleaned.graph);
    let plan_json = json!({
        "need": {"base": plan.need_base, "data": plan.need_data, "emit": plan.need_emit, "height": plan.need_height},
        "linked": plan.linked,
        "averaged": plan.averaged,
    });
    let bake = B::bake_material(&cleaned.graph, 8, Some(&imgs)).unwrap();
    // finishBake on synthetic pixels
    let size = 4usize;
    let n = size * size;
    let (mut base, mut data, mut emit, mut height) = (vec![0u8; n * 4], vec![0u8; n * 4], vec![0u8; n * 4], vec![0.0f32; n]);
    for i in 0..n {
        base[i * 4] = ((i * 7) % 256) as u8;
        base[i * 4 + 1] = ((i * 13 + 5) % 256) as u8;
        base[i * 4 + 2] = ((i * 29 + 9) % 256) as u8;
        base[i * 4 + 3] = ((i * 3 + 1) % 256) as u8;
        data[i * 4] = ((i * 5) % 256) as u8;
        data[i * 4 + 1] = ((i * 11) % 256) as u8;
        data[i * 4 + 2] = ((i * 17 + 3) % 256) as u8;
        data[i * 4 + 3] = ((i * 23 + 7) % 256) as u8;
        emit[i * 4] = ((i * 31) % 256) as u8;
        emit[i * 4 + 1] = ((i * 37 + 2) % 256) as u8;
        emit[i * 4 + 2] = ((i * 41 + 4) % 256) as u8;
        emit[i * 4 + 3] = 255;
        height[i] = (i as f64 / 16.0) as f32;
    }
    let px = B::Pixels { base: Some(base), data: Some(data), emit: Some(emit), height: Some(height) };
    let plan2 = B::plan_bake(&cleaned.graph);
    let fin = B::finish_bake(&cleaned.graph, &plan2, &px, size, Some(&imgs), None).unwrap();
    let g_empty = json!({"format": "cc-material", "nodes": [{"id": 1, "type": "output", "values": {}, "params": G::new_graph("")["nodes"][0]["params"].clone()}], "links": []});
    let pe = B::plan_bake(&g_empty);
    let keys_graph = json!({"nodes": [
        {"id": 2, "type": "image", "params": {"image": "img1", "space": "color"}},
        {"id": 3, "type": "wear", "params": {"curvature": "imgc", "occlusion": "imgo", "edges": 0.5, "grime": 0.5, "breakup": 8, "seed": 0}},
        {"id": 4, "type": "library", "params": {"material": "brick-red"}},
        {"id": 5, "type": "image", "params": {"image": "", "space": "data"}},
        {"id": 6, "type": "rgb", "params": {"color": "#000000"}},
        {"id": 7, "type": "image"}
    ]});
    let mk = |w: usize, h: usize, seed: u64| -> Img {
        let data: Vec<u8> = (0..w * h * 4).map(|i| ((i as u64 * 13 + seed * 7 + 3) % 256) as u8).collect();
        Img { w, h, data }
    };
    let sample = |im: &Img, flip: bool| -> Value {
        let s = I::resample(im, flip);
        let sum: f64 = s.data.iter().enumerate().map(|(i, b)| (i as f64 + 1.0) * *b as f64).sum();
        let picks_idx: [usize; 7] = [0, 1, 2, 3, (100 * 512 + 200) * 4, (511 * 512 + 511) * 4 + 3, (300 * 512 + 17) * 4 + 1];
        let picks: Vec<Value> = picks_idx.iter().map(|i| json!(s.data[*i])).collect();
        json!({"w": s.w, "h": s.h, "len": s.data.len(), "sum": sum, "first": s.data.iter().take(16).map(|b| json!(*b)).collect::<Vec<_>>(), "picks": picks})
    };
    let resample = vec![
        sample(&mk(2, 2, 1), false),
        sample(&mk(3, 5, 2), true),
        sample(&mk(600, 512, 3), false),
        sample(&mk(512, 600, 4), true),
        sample(&mk(513, 600, 5), false),
    ];
    json!({
        "IMG_SIZE": I::IMG_SIZE,
        "layerInputs": {
            "base": B::LAYER_INPUTS[0].1, "data": B::LAYER_INPUTS[1].1, "emit": B::LAYER_INPUTS[2].1, "height": B::LAYER_INPUTS[3].1
        },
        "dropped": cleaned.dropped,
        "raw": raw,
        "plan": plan_json,
        "bake8": sum_bake(&bake),
        "finish": sum_bake(&fin),
        "planEmpty": {"need": {"base": pe.need_base, "data": pe.need_data, "emit": pe.need_emit, "height": pe.need_height}, "linked": pe.linked, "averaged": pe.averaged},
        "imageKeys": I::image_keys(&keys_graph),
        "resample": resample,
    })
}

#[test]
fn shading_bake_oracle() {
    let got = canon(&summary());
    if got != ORACLE {
        let i = got.bytes().zip(ORACLE.bytes()).position(|(a, b)| a != b).unwrap_or(got.len().min(ORACLE.len()));
        let lo = i.saturating_sub(160);
        panic!(
            "bake oracle mismatch at byte {i}:\n got: {}\nwant: {}",
            &got[lo..(i + 240).min(got.len())],
            &ORACLE[lo..(i + 240).min(ORACLE.len())]
        );
    }
}
