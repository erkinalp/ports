//! Oracle from node with app/shading/texset.js at modelcraft-v0.14.0: ROLES, roleOf on 53 file names, pickMaps on 5 sets
//! and textureSetGraph on 5 map sets (all roles, gloss only, roughness+gloss, custom key, emission/ao/height).
use cc_m3d::shading_texset as T;
use serde_json::{Value, json};

const ORACLE: &str = r#"{pick=[{convention=s:opengl,maps={color=s:a_albedo.png,normal=s:a_normal.png,roughness=s:a_rough.jpg},skipped=[s:a_normal_dx.png,s:a_albedo.jpg,s:a_rough.webp,s:a_arm.png,s:readme.txt]},{convention=s:opengl,maps={roughness=s:x_roughness.png},skipped=[s:x_gloss.jpg,s:x_gloss.png]},{convention=s:opengl,maps={ao=s:x_ao.png,emission=s:x_emission.png,gloss=s:x_gloss.png,height=s:x_height.png,metalness=s:x_metal.png,normal=s:x_normal.png,opacity=s:x_alpha.png},skipped=[s:x_normal_dx.png]},{convention=s:opengl,maps={},skipped=[]},{convention=s:opengl,maps={normal=s:only_normal.jpg},skipped=[s:only_normal_directx.jpg]}],roleOf=[{n=s:brick_albedo.png,r={role=s:color}},{n=s:brick_BaseColor.JPG,r={role=s:color}},{n=s:brick_diffuse.webp,r={role=s:color}},{n=s:wall_color.png,r={role=s:color}},{n=s:wall_col.jpg,r={role=s:color}},{n=s:brick_colour.png,r={role=s:color}},{n=s:brick_roughness.png,r={role=s:roughness}},{n=s:brick_rough.png,r={role=s:roughness}},{n=s:brick_gloss.png,r={role=s:gloss}},{n=s:brick_smooth.jpg,r={role=s:gloss}},{n=s:brick_metalness.png,r={role=s:metalness}},{n=s:brick_metal.png,r={role=s:metalness}},{n=s:brick_normal.png,r={convention=s:opengl,role=s:normal}},{n=s:brick_normal_dx.png,r={convention=s:directx,role=s:normal}},{n=s:brick_nor_gl.jpg,r={convention=s:opengl,role=s:normal}},{n=s:brick_norm.png,r={convention=s:opengl,role=s:normal}},{n=s:brick_nrm.webp,r={convention=s:opengl,role=s:normal}},{n=s:brick_normal_directx.png,r={convention=s:directx,role=s:normal}},{n=s:wall_dx_normal.png,r={convention=s:directx,role=s:normal}},{n=s:tile_normal gl.png,r={convention=s:opengl,role=s:normal}},{n=s:brick_height.png,r={role=s:height}},{n=s:brick_displacement.png,r={role=s:height}},{n=s:brick_disp.jpg,r={role=s:height}},{n=s:brick_bump.png,r={role=s:height}},{n=s:brick_ao.png,r={role=s:ao}},{n=s:brick_occlusion.jpg,r={role=s:ao}},{n=s:ambient occlusion.png,r={role=s:ao}},{n=s:brick_ambientocclusion.png,r={role=s:ao}},{n=s:brick_opacity.png,r={role=s:opacity}},{n=s:brick_alpha.png,r={role=s:opacity}},{n=s:brick_mask.png,r={role=s:opacity}},{n=s:brick_cutout.png,r={role=s:opacity}},{n=s:brick_emissive.png,r={role=s:emission}},{n=s:brick_emission.jpg,r={role=s:emission}},{n=s:brick_emit.png,r={role=s:emission}},{n=s:brick_arm.png,r=null},{n=s:brick_orm.png,r=null},{n=s:brick_rma.png,r=null},{n=s:brick_mra.png,r=null},{n=s:brick_packed.png,r=null},{n=s:brick_preview.png,r=null},{n=s:brick_thumbnail.jpg,r=null},{n=s:brick_thumb.png,r=null},{n=s:brick_render.png,r=null},{n=s:brick_sphere.png,r=null},{n=s:brick.png,r=null},{n=s:readme.txt,r=null},{n=s:C:\maps\brick_albedo.png,r={role=s:color}},{n=s:maps/sub/brick_rough.png,r={role=s:roughness}},{n=s:noext,r=null},{n=s:.png,r=null},{n=s:,r=null},{n=s:brick_base colour.png,r={role=s:color}},{n=s:brick_rough-2-1.png,r={role=s:roughness}}],roles=[s:color,s:roughness,s:gloss,s:metalness,s:normal,s:height,s:ao,s:opacity,s:emission],sets=[{format=s:cc-material,links=[{from=[n:2.00000000000000000e0,s:color],to=[n:1.00000000000000000e0,s:base_color]},{from=[n:3.00000000000000000e0,s:color],to=[n:1.00000000000000000e0,s:specular_roughness]},{from=[n:4.00000000000000000e0,s:color],to=[n:1.00000000000000000e0,s:base_metalness]},{from=[n:5.00000000000000000e0,s:color],to=[n:6.00000000000000000e0,s:color]},{from=[n:6.00000000000000000e0,s:normal],to=[n:1.00000000000000000e0,s:normal]},{from=[n:7.00000000000000000e0,s:color],to=[n:1.00000000000000000e0,s:geometry_opacity]},{from=[n:8.00000000000000000e0,s:color],to=[n:1.00000000000000000e0,s:emission_color]},{from=[n:9.00000000000000000e0,s:color],to=[n:1.00000000000000000e0,s:displacement]}],name=s:brick,nodes=[{id=n:1.00000000000000000e0,params={displacement_scale=n:0.00000000000000000e0,height=n:3.00000000000000000e0,mapping=s:uv,normal_strength=n:1.00000000000000000e0,sharpness=n:4.00000000000000000e0,thin_walled=false,width=n:2.00000000000000000e0},type=s:output,values={base_color=s:#cccccc,base_diffuse_roughness=n:0.00000000000000000e0,base_metalness=n:0.00000000000000000e0,base_weight=n:1.00000000000000000e0,coat_color=s:#ffffff,coat_ior=n:1.60000000000000009e0,coat_roughness=n:0.00000000000000000e0,coat_weight=n:0.00000000000000000e0,displacement=n:0.00000000000000000e0,emission_color=s:#ffffff,emission_luminance=n:1.00000000000000000e2,fuzz_color=s:#ffffff,fuzz_roughness=n:5.00000000000000000e-1,fuzz_weight=n:0.00000000000000000e0,geometry_opacity=n:1.00000000000000000e0,normal=[n:0.00000000000000000e0,n:0.00000000000000000e0,n:1.00000000000000000e0],specular_color=s:#ffffff,specular_ior=n:1.50000000000000000e0,specular_roughness=n:5.00000000000000000e-1,specular_roughness_anisotropy=n:0.00000000000000000e0,specular_weight=n:1.00000000000000000e0,subsurface_color=s:#cccccc,subsurface_radius=n:1.00000000000000000e0,subsurface_weight=n:0.00000000000000000e0,thin_film_ior=n:1.39999999999999991e0,thin_film_thickness=n:5.00000000000000000e-1,thin_film_weight=n:0.00000000000000000e0,transmission_color=s:#ffffff,transmission_depth=n:0.00000000000000000e0,transmission_weight=n:0.00000000000000000e0},x=n:6.20000000000000000e2,y=n:2.00000000000000000e1},{id=n:2.00000000000000000e0,params={image=s:map:color,space=s:color},type=s:image,values={},x=n:4.00000000000000000e1,y=n:2.00000000000000000e1},{id=n:3.00000000000000000e0,params={image=s:map:roughness,space=s:data},type=s:image,values={},x=n:4.00000000000000000e1,y=n:2.30000000000000000e2},{id=n:4.00000000000000000e0,params={image=s:map:metalness,space=s:data},type=s:image,values={},x=n:4.00000000000000000e1,y=n:4.40000000000000000e2},{id=n:5.00000000000000000e0,params={image=s:map:normal,space=s:data},type=s:image,values={},x=n:4.00000000000000000e1,y=n:6.50000000000000000e2},{id=n:6.00000000000000000e0,params={convention=s:opengl},type=s:normalmap,values={color=[n:5.00000000000000000e-1,n:5.00000000000000000e-1,n:1.00000000000000000e0],strength=n:1.00000000000000000e0},x=n:3.30000000000000000e2,y=n:6.50000000000000000e2},{id=n:7.00000000000000000e0,params={image=s:map:opacity,space=s:data},type=s:image,values={},x=n:4.00000000000000000e1,y=n:8.60000000000000000e2},{id=n:8.00000000000000000e0,params={image=s:map:emission,space=s:color},type=s:image,values={},x=n:4.00000000000000000e1,y=n:1.07000000000000000e3},{id=n:9.00000000000000000e0,params={image=s:map:height,space=s:data},type=s:image,values={},x=n:4.00000000000000000e1,y=n:1.28000000000000000e3},{id=n:1.00000000000000000e1,params={image=s:map:ao,space=s:data},type=s:image,values={},x=n:4.00000000000000000e1,y=n:1.49000000000000000e3}],version=n:1.00000000000000000e0},{format=s:cc-material,links=[{from=[n:2.00000000000000000e0,s:color],to=[n:3.00000000000000000e0,s:a]},{from=[n:3.00000000000000000e0,s:value],to=[n:1.00000000000000000e0,s:specular_roughness]},{from=[n:4.00000000000000000e0,s:color],to=[n:5.00000000000000000e0,s:color]},{from=[n:5.00000000000000000e0,s:normal],to=[n:1.00000000000000000e0,s:normal]}],name=s:,nodes=[{id=n:1.00000000000000000e0,params={displacement_scale=n:0.00000000000000000e0,height=n:1.00000000000000000e0,mapping=s:uv,normal_strength=n:1.00000000000000000e0,sharpness=n:4.00000000000000000e0,thin_walled=false,width=n:1.00000000000000000e0},type=s:output,values={base_color=s:#cccccc,base_diffuse_roughness=n:0.00000000000000000e0,base_metalness=n:0.00000000000000000e0,base_weight=n:1.00000000000000000e0,coat_color=s:#ffffff,coat_ior=n:1.60000000000000009e0,coat_roughness=n:0.00000000000000000e0,coat_weight=n:0.00000000000000000e0,displacement=n:0.00000000000000000e0,emission_color=s:#ffffff,emission_luminance=n:0.00000000000000000e0,fuzz_color=s:#ffffff,fuzz_roughness=n:5.00000000000000000e-1,fuzz_weight=n:0.00000000000000000e0,geometry_opacity=n:1.00000000000000000e0,normal=[n:0.00000000000000000e0,n:0.00000000000000000e0,n:1.00000000000000000e0],specular_color=s:#ffffff,specular_ior=n:1.50000000000000000e0,specular_roughness=n:5.00000000000000000e-1,specular_roughness_anisotropy=n:0.00000000000000000e0,specular_weight=n:1.00000000000000000e0,subsurface_color=s:#cccccc,subsurface_radius=n:1.00000000000000000e0,subsurface_weight=n:0.00000000000000000e0,thin_film_ior=n:1.39999999999999991e0,thin_film_thickness=n:5.00000000000000000e-1,thin_film_weight=n:0.00000000000000000e0,transmission_color=s:#ffffff,transmission_depth=n:0.00000000000000000e0,transmission_weight=n:0.00000000000000000e0},x=n:6.20000000000000000e2,y=n:2.00000000000000000e1},{id=n:2.00000000000000000e0,params={image=s:map:gloss,space=s:data},type=s:image,values={},x=n:4.00000000000000000e1,y=n:2.00000000000000000e1},{id=n:3.00000000000000000e0,params={clamp=false,op=s:oneminus},type=s:math,values={a=n:5.00000000000000000e-1,b=n:5.00000000000000000e-1,c=n:0.00000000000000000e0},x=n:3.30000000000000000e2,y=n:2.00000000000000000e1},{id=n:4.00000000000000000e0,params={image=s:map:normal,space=s:data},type=s:image,values={},x=n:4.00000000000000000e1,y=n:2.30000000000000000e2},{id=n:5.00000000000000000e0,params={convention=s:directx},type=s:normalmap,values={color=[n:5.00000000000000000e-1,n:5.00000000000000000e-1,n:1.00000000000000000e0],strength=n:1.00000000000000000e0},x=n:3.30000000000000000e2,y=n:2.30000000000000000e2}],version=n:1.00000000000000000e0},{format=s:cc-material,links=[{from=[n:2.00000000000000000e0,s:color],to=[n:1.00000000000000000e0,s:specular_roughness]}],name=s:,nodes=[{id=n:1.00000000000000000e0,params={displacement_scale=n:0.00000000000000000e0,height=n:1.00000000000000000e0,mapping=s:uv,normal_strength=n:1.00000000000000000e0,sharpness=n:4.00000000000000000e0,thin_walled=false,width=n:1.00000000000000000e0},type=s:output,values={base_color=s:#cccccc,base_diffuse_roughness=n:0.00000000000000000e0,base_metalness=n:0.00000000000000000e0,base_weight=n:1.00000000000000000e0,coat_color=s:#ffffff,coat_ior=n:1.60000000000000009e0,coat_roughness=n:0.00000000000000000e0,coat_weight=n:0.00000000000000000e0,displacement=n:0.00000000000000000e0,emission_color=s:#ffffff,emission_luminance=n:0.00000000000000000e0,fuzz_color=s:#ffffff,fuzz_roughness=n:5.00000000000000000e-1,fuzz_weight=n:0.00000000000000000e0,geometry_opacity=n:1.00000000000000000e0,normal=[n:0.00000000000000000e0,n:0.00000000000000000e0,n:1.00000000000000000e0],specular_color=s:#ffffff,specular_ior=n:1.50000000000000000e0,specular_roughness=n:5.00000000000000000e-1,specular_roughness_anisotropy=n:0.00000000000000000e0,specular_weight=n:1.00000000000000000e0,subsurface_color=s:#cccccc,subsurface_radius=n:1.00000000000000000e0,subsurface_weight=n:0.00000000000000000e0,thin_film_ior=n:1.39999999999999991e0,thin_film_thickness=n:5.00000000000000000e-1,thin_film_weight=n:0.00000000000000000e0,transmission_color=s:#ffffff,transmission_depth=n:0.00000000000000000e0,transmission_weight=n:0.00000000000000000e0},x=n:6.20000000000000000e2,y=n:2.00000000000000000e1},{id=n:2.00000000000000000e0,params={image=s:map:roughness,space=s:data},type=s:image,values={},x=n:4.00000000000000000e1,y=n:2.00000000000000000e1}],version=n:1.00000000000000000e0},{format=s:cc-material,links=[],name=s:empty,nodes=[{id=n:1.00000000000000000e0,params={displacement_scale=n:0.00000000000000000e0,height=n:2.50000000000000000e-1,mapping=s:uv,normal_strength=n:1.00000000000000000e0,sharpness=n:4.00000000000000000e0,thin_walled=false,width=n:5.00000000000000000e-1},type=s:output,values={base_color=s:#cccccc,base_diffuse_roughness=n:0.00000000000000000e0,base_metalness=n:0.00000000000000000e0,base_weight=n:1.00000000000000000e0,coat_color=s:#ffffff,coat_ior=n:1.60000000000000009e0,coat_roughness=n:0.00000000000000000e0,coat_weight=n:0.00000000000000000e0,displacement=n:0.00000000000000000e0,emission_color=s:#ffffff,emission_luminance=n:0.00000000000000000e0,fuzz_color=s:#ffffff,fuzz_roughness=n:5.00000000000000000e-1,fuzz_weight=n:0.00000000000000000e0,geometry_opacity=n:1.00000000000000000e0,normal=[n:0.00000000000000000e0,n:0.00000000000000000e0,n:1.00000000000000000e0],specular_color=s:#ffffff,specular_ior=n:1.50000000000000000e0,specular_roughness=n:5.00000000000000000e-1,specular_roughness_anisotropy=n:0.00000000000000000e0,specular_weight=n:1.00000000000000000e0,subsurface_color=s:#cccccc,subsurface_radius=n:1.00000000000000000e0,subsurface_weight=n:0.00000000000000000e0,thin_film_ior=n:1.39999999999999991e0,thin_film_thickness=n:5.00000000000000000e-1,thin_film_weight=n:0.00000000000000000e0,transmission_color=s:#ffffff,transmission_depth=n:0.00000000000000000e0,transmission_weight=n:0.00000000000000000e0},x=n:6.20000000000000000e2,y=n:2.00000000000000000e1}],version=n:1.00000000000000000e0},{format=s:cc-material,links=[{from=[n:2.00000000000000000e0,s:color],to=[n:1.00000000000000000e0,s:base_color]},{from=[n:3.00000000000000000e0,s:color],to=[n:1.00000000000000000e0,s:emission_color]},{from=[n:4.00000000000000000e0,s:color],to=[n:1.00000000000000000e0,s:displacement]}],name=s:x,nodes=[{id=n:1.00000000000000000e0,params={displacement_scale=n:0.00000000000000000e0,height=n:1.00000000000000000e0,mapping=s:uv,normal_strength=n:1.00000000000000000e0,sharpness=n:4.00000000000000000e0,thin_walled=false,width=n:1.00000000000000000e0},type=s:output,values={base_color=s:#cccccc,base_diffuse_roughness=n:0.00000000000000000e0,base_metalness=n:0.00000000000000000e0,base_weight=n:1.00000000000000000e0,coat_color=s:#ffffff,coat_ior=n:1.60000000000000009e0,coat_roughness=n:0.00000000000000000e0,coat_weight=n:0.00000000000000000e0,displacement=n:0.00000000000000000e0,emission_color=s:#ffffff,emission_luminance=n:1.00000000000000000e2,fuzz_color=s:#ffffff,fuzz_roughness=n:5.00000000000000000e-1,fuzz_weight=n:0.00000000000000000e0,geometry_opacity=n:1.00000000000000000e0,normal=[n:0.00000000000000000e0,n:0.00000000000000000e0,n:1.00000000000000000e0],specular_color=s:#ffffff,specular_ior=n:1.50000000000000000e0,specular_roughness=n:5.00000000000000000e-1,specular_roughness_anisotropy=n:0.00000000000000000e0,specular_weight=n:1.00000000000000000e0,subsurface_color=s:#cccccc,subsurface_radius=n:1.00000000000000000e0,subsurface_weight=n:0.00000000000000000e0,thin_film_ior=n:1.39999999999999991e0,thin_film_thickness=n:5.00000000000000000e-1,thin_film_weight=n:0.00000000000000000e0,transmission_color=s:#ffffff,transmission_depth=n:0.00000000000000000e0,transmission_weight=n:0.00000000000000000e0},x=n:6.20000000000000000e2,y=n:2.00000000000000000e1},{id=n:2.00000000000000000e0,params={image=s:map:color,space=s:color},type=s:image,values={},x=n:4.00000000000000000e1,y=n:2.00000000000000000e1},{id=n:3.00000000000000000e0,params={image=s:map:emission,space=s:color},type=s:image,values={},x=n:4.00000000000000000e1,y=n:2.30000000000000000e2},{id=n:4.00000000000000000e0,params={image=s:map:height,space=s:data},type=s:image,values={},x=n:4.00000000000000000e1,y=n:4.40000000000000000e2},{id=n:5.00000000000000000e0,params={image=s:map:ao,space=s:data},type=s:image,values={},x=n:4.00000000000000000e1,y=n:6.50000000000000000e2}],version=n:1.00000000000000000e0}]}"#;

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
fn names() -> Vec<String> {
    vec![
        "brick_albedo.png",
        "brick_BaseColor.JPG",
        "brick_diffuse.webp",
        "wall_color.png",
        "wall_col.jpg",
        "brick_colour.png",
        "brick_roughness.png",
        "brick_rough.png",
        "brick_gloss.png",
        "brick_smooth.jpg",
        "brick_metalness.png",
        "brick_metal.png",
        "brick_normal.png",
        "brick_normal_dx.png",
        "brick_nor_gl.jpg",
        "brick_norm.png",
        "brick_nrm.webp",
        "brick_normal_directx.png",
        "wall_dx_normal.png",
        "tile_normal gl.png",
        "brick_height.png",
        "brick_displacement.png",
        "brick_disp.jpg",
        "brick_bump.png",
        "brick_ao.png",
        "brick_occlusion.jpg",
        "ambient occlusion.png",
        "brick_ambientocclusion.png",
        "brick_opacity.png",
        "brick_alpha.png",
        "brick_mask.png",
        "brick_cutout.png",
        "brick_emissive.png",
        "brick_emission.jpg",
        "brick_emit.png",
        "brick_arm.png",
        "brick_orm.png",
        "brick_rma.png",
        "brick_mra.png",
        "brick_packed.png",
        "brick_preview.png",
        "brick_thumbnail.jpg",
        "brick_thumb.png",
        "brick_render.png",
        "brick_sphere.png",
        "brick.png",
        "readme.txt",
        "C:\\maps\\brick_albedo.png",
        "maps/sub/brick_rough.png",
        "noext",
        ".png",
        "",
        "brick_base colour.png",
        "brick_rough-2-1.png",
    ]
    .into_iter()
    .map(|s| s.to_string())
    .collect()
}
fn sv(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}
fn summary() -> Value {
    let ns = names();
    let role_of: Vec<Value> = ns.iter().map(|n| json!({"n": n, "r": T::role_of(n)})).collect();
    let pick = vec![
        T::pick_maps(&sv(&[
            "a_normal_dx.png",
            "a_normal.png",
            "a_albedo.jpg",
            "a_albedo.png",
            "a_rough.jpg",
            "a_rough.webp",
            "a_arm.png",
            "readme.txt",
        ])),
        T::pick_maps(&sv(&["x_gloss.png", "x_roughness.png", "x_gloss.jpg"])),
        T::pick_maps(&sv(&[
            "x_gloss.png",
            "x_normal_dx.png",
            "x_normal.png",
            "x_height.png",
            "x_ao.png",
            "x_metal.png",
            "x_emission.png",
            "x_alpha.png",
        ])),
        T::pick_maps(&[]),
        T::pick_maps(&sv(&["only_normal_directx.jpg", "only_normal.jpg"])),
    ];
    let defkey = |r: &str| format!("map:{r}");
    let all = json!({"color": "c.png", "roughness": "r.png", "metalness": "m.png", "normal": "n.png", "opacity": "o.png", "emission": "e.png", "height": "h.png", "ao": "a.png"});
    let sets = vec![
        T::texture_set_graph(&all, "brick", [2.0, 3.0], "opengl", &defkey),
        T::texture_set_graph(&json!({"gloss": "g.png", "normal": "n_dx.png"}), "", [1.0, 1.0], "directx", &defkey),
        T::texture_set_graph(&json!({"roughness": "r.png", "gloss": "g.png"}), "", [1.0, 1.0], "opengl", &defkey),
        T::texture_set_graph(&json!({}), "empty", [0.5, 0.25], "opengl", &|role| format!("tex/{role}")),
        T::texture_set_graph(
            &json!({"color": "c.png", "emission": "e.png", "ao": "a.png", "height": "h.png"}),
            "x",
            [1.0, 1.0],
            "opengl",
            &defkey,
        ),
    ];
    json!({"roles": T::ROLES, "roleOf": role_of, "pick": pick, "sets": sets})
}

#[test]
fn shading_texset_oracle() {
    let got = canon(&summary());
    if got != ORACLE {
        let i = got.bytes().zip(ORACLE.bytes()).position(|(a, b)| a != b).unwrap_or(got.len().min(ORACLE.len()));
        let lo = i.saturating_sub(160);
        panic!(
            "texset oracle mismatch at byte {i}:\n got: {}\nwant: {}",
            &got[lo..(i + 240).min(got.len())],
            &ORACLE[lo..(i + 240).min(ORACLE.len())]
        );
    }
}
