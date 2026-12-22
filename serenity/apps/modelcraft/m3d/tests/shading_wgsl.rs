//! Oracle from node with app/shading/compile-wgsl.js (nodes.js wgsl, graph.js, images.js) at modelcraft-v0.14.0: exact
//! WGSL strings — compileWGSL of the all-28-node graph (size 64, imageKeys), graphFunctions inputs/code, a small no-image
//! graph (size 32) and an empty graph (size 16) — plus plan and binding numbers. Compared as a canonical JSON dump.
use cc_m3d::shading_bake::PlanBake;
use cc_m3d::shading_graph as G;
use cc_m3d::shading_images as I;
use cc_m3d::shading_wgsl as W;
use serde_json::{Value, json};

const ORACLE: &str = r#"{empty={bindings={},code=s:

fn pcg(v: u32) -> u32 {
  let state = v * 747796405u + 2891336453u;
  let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
  return (word >> 22u) ^ word;
}
fn hash01(x: i32, y: i32, seed: u32) -> f32 { return f32(pcg(bitcast<u32>(x) ^ pcg(bitcast<u32>(y) ^ pcg(seed))) >> 8u) * (1.0 / 16777216.0); }
fn wrapI(a: i32, n: i32) -> i32 { return ((a % n) + n) % n; }
fn smooth1(t: f32) -> f32 { return t * t * (3.0 - 2.0 * t); }
fn vnoise(x: f32, y: f32, px: i32, py: i32, seed: u32) -> f32 {
  let x0 = floor(x); let y0 = floor(y);
  let fx = smooth1(x - x0); let fy = smooth1(y - y0);
  let ix = i32(x0); let iy = i32(y0);
  let xa = wrapI(ix, px); let xb = wrapI(ix + 1, px); let ya = wrapI(iy, py); let yb = wrapI(iy + 1, py);
  let a = hash01(xa, ya, seed); let b = hash01(xb, ya, seed); let c = hash01(xa, yb, seed); let d = hash01(xb, yb, seed);
  return a + (b - a) * fx + (c - a) * fy + (a - b - c + d) * fx * fy;
}
fn fbm(x: f32, y: f32, px: i32, py: i32, octaves: i32, gain: f32, seed: u32) -> f32 {
  var s = 0.0; var amp = 1.0; var norm = 0.0; var f = 1.0; var fi = 1;
  for (var o = 0; o < octaves; o++) {
    s += amp * vnoise(x * f, y * f, px * fi, py * fi, seed + u32(o) * 101u);
    norm += amp; amp *= gain; f *= 2.0; fi *= 2;
  }
  return select(0.0, s / norm, norm > 0.0);
}
fn voronoi(x: f32, y: f32, px: i32, py: i32, rand: f32, seed: u32, manhattan: bool) -> vec4f {
  let ix = i32(floor(x)); let iy = i32(floor(y));
  var f1 = 1e9; var f2 = 1e9; var cx = 0; var cy = 0;
  for (var j = -1; j <= 1; j++) {
    for (var i = -1; i <= 1; i++) {
      let gx = ix + i; let gy = iy + j; let wx = wrapI(gx, px); let wy = wrapI(gy, py);
      let dx = f32(gx) + 0.5 + (hash01(wx, wy, seed) - 0.5) * rand - x;
      let dy = f32(gy) + 0.5 + (hash01(wx, wy, seed + 1u) - 0.5) * rand - y;
      let d = select(sqrt(dx * dx + dy * dy), abs(dx) + abs(dy), manhattan);
      if (d < f1) { f2 = f1; f1 = d; cx = wx; cy = wy; } else if (d < f2) { f2 = d; }
    }
  }
  return vec4f(f1, f2, f32(cx), f32(cy));
}
fn waveProfile(p: f32, kind: i32) -> f32 {
  let f = p - floor(p);
  if (kind == 1) { return f; }
  if (kind == 2) { return 1.0 - abs(2.0 * f - 1.0); }
  return 0.5 + 0.5 * sin(6.283185307179586 * p);
}
fn srgbDecode(c: f32) -> f32 { return select(pow((c + 0.055) / 1.055, 2.4), c / 12.92, c <= 0.04045); }
fn srgbEncode(c: f32) -> f32 { return select(1.055 * pow(c, 1.0 / 2.4) - 0.055, 12.92 * c, c <= 0.0031308); }
fn srgbDecode3(c: vec3f) -> vec3f { return vec3f(srgbDecode(c.x), srgbDecode(c.y), srgbDecode(c.z)); }
fn luminance(c: vec3f) -> f32 { return 0.2126 * c.x + 0.7152 * c.y + 0.0722 * c.z; }
fn rgbToHsv(c: vec3f) -> vec3f {
  let mx = max(c.x, max(c.y, c.z)); let mn = min(c.x, min(c.y, c.z)); let d = mx - mn;
  var h = 0.0;
  if (d > 0.0) {
    if (mx == c.x) { h = (c.y - c.z) / d + select(0.0, 6.0, c.y < c.z); }
    else if (mx == c.y) { h = (c.z - c.x) / d + 2.0; }
    else { h = (c.x - c.y) / d + 4.0; }
    h = h / 6.0;
  }
  return vec3f(h, select(0.0, d / mx, mx > 0.0), mx);
}
fn hsvToRgb(c: vec3f) -> vec3f {
  let h = (c.x - floor(c.x)) * 6.0; let s = c.y; let v = c.z;
  let fi = floor(h); let f = h - fi; let i = i32(fi) % 6;
  let p = v * (1.0 - s); let q = v * (1.0 - s * f); let t = v * (1.0 - s * (1.0 - f));
  if (i == 0) { return vec3f(v, t, p); }
  if (i == 1) { return vec3f(q, v, p); }
  if (i == 2) { return vec3f(p, v, t); }
  if (i == 3) { return vec3f(p, q, v); }
  if (i == 4) { return vec3f(t, p, v); }
  return vec3f(v, p, q);
}

fn avg3(v: vec3f) -> f32 { return (v.x + v.y + v.z) / 3.0; }
fn avg2(v: vec2f) -> f32 { return (v.x + v.y) / 2.0; }
fn q8(x: f32) -> u32 { if (!(x > 0.0)) { return 0u; } if (x >= 1.0) { return 255u; } return u32(floor(x * 255.0 + 0.5)); }
fn qn(x: f32) -> u32 { return u32(clamp(floor(127.0 * x + 128.5), 0.0, 255.0)); }
fn pack4(a: u32, b: u32, c: u32, d: u32) -> u32 { return a | (b << 8u) | (c << 16u) | (d << 24u); }


@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) g: vec3u) {
  if (g.x >= 16u || g.y >= 16u) { return; }
  let uv = (vec2f(g.xy) + vec2f(0.5)) / 16.0;
  let o = g.y * 16u + g.x;
  
},plan={averaged=[],linked=[],need={base=false,data=false,emit=false,height=false}}},full={bindings={base=n:1.00000000000000000e0,data=n:2.00000000000000000e0,emit=n:3.00000000000000000e0,height=n:4.00000000000000000e0,images=n:0.00000000000000000e0},code=s:@group(0) @binding(0) var IMGS: texture_2d_array<f32>;
@group(0) @binding(1) var<storage, read_write> OUT_BASE: array<u32>;
@group(0) @binding(2) var<storage, read_write> OUT_DATA: array<u32>;
@group(0) @binding(3) var<storage, read_write> OUT_EMIT: array<u32>;
@group(0) @binding(4) var<storage, read_write> OUT_HEIGHT: array<f32>;

fn pcg(v: u32) -> u32 {
  let state = v * 747796405u + 2891336453u;
  let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
  return (word >> 22u) ^ word;
}
fn hash01(x: i32, y: i32, seed: u32) -> f32 { return f32(pcg(bitcast<u32>(x) ^ pcg(bitcast<u32>(y) ^ pcg(seed))) >> 8u) * (1.0 / 16777216.0); }
fn wrapI(a: i32, n: i32) -> i32 { return ((a % n) + n) % n; }
fn smooth1(t: f32) -> f32 { return t * t * (3.0 - 2.0 * t); }
fn vnoise(x: f32, y: f32, px: i32, py: i32, seed: u32) -> f32 {
  let x0 = floor(x); let y0 = floor(y);
  let fx = smooth1(x - x0); let fy = smooth1(y - y0);
  let ix = i32(x0); let iy = i32(y0);
  let xa = wrapI(ix, px); let xb = wrapI(ix + 1, px); let ya = wrapI(iy, py); let yb = wrapI(iy + 1, py);
  let a = hash01(xa, ya, seed); let b = hash01(xb, ya, seed); let c = hash01(xa, yb, seed); let d = hash01(xb, yb, seed);
  return a + (b - a) * fx + (c - a) * fy + (a - b - c + d) * fx * fy;
}
fn fbm(x: f32, y: f32, px: i32, py: i32, octaves: i32, gain: f32, seed: u32) -> f32 {
  var s = 0.0; var amp = 1.0; var norm = 0.0; var f = 1.0; var fi = 1;
  for (var o = 0; o < octaves; o++) {
    s += amp * vnoise(x * f, y * f, px * fi, py * fi, seed + u32(o) * 101u);
    norm += amp; amp *= gain; f *= 2.0; fi *= 2;
  }
  return select(0.0, s / norm, norm > 0.0);
}
fn voronoi(x: f32, y: f32, px: i32, py: i32, rand: f32, seed: u32, manhattan: bool) -> vec4f {
  let ix = i32(floor(x)); let iy = i32(floor(y));
  var f1 = 1e9; var f2 = 1e9; var cx = 0; var cy = 0;
  for (var j = -1; j <= 1; j++) {
    for (var i = -1; i <= 1; i++) {
      let gx = ix + i; let gy = iy + j; let wx = wrapI(gx, px); let wy = wrapI(gy, py);
      let dx = f32(gx) + 0.5 + (hash01(wx, wy, seed) - 0.5) * rand - x;
      let dy = f32(gy) + 0.5 + (hash01(wx, wy, seed + 1u) - 0.5) * rand - y;
      let d = select(sqrt(dx * dx + dy * dy), abs(dx) + abs(dy), manhattan);
      if (d < f1) { f2 = f1; f1 = d; cx = wx; cy = wy; } else if (d < f2) { f2 = d; }
    }
  }
  return vec4f(f1, f2, f32(cx), f32(cy));
}
fn waveProfile(p: f32, kind: i32) -> f32 {
  let f = p - floor(p);
  if (kind == 1) { return f; }
  if (kind == 2) { return 1.0 - abs(2.0 * f - 1.0); }
  return 0.5 + 0.5 * sin(6.283185307179586 * p);
}
fn srgbDecode(c: f32) -> f32 { return select(pow((c + 0.055) / 1.055, 2.4), c / 12.92, c <= 0.04045); }
fn srgbEncode(c: f32) -> f32 { return select(1.055 * pow(c, 1.0 / 2.4) - 0.055, 12.92 * c, c <= 0.0031308); }
fn srgbDecode3(c: vec3f) -> vec3f { return vec3f(srgbDecode(c.x), srgbDecode(c.y), srgbDecode(c.z)); }
fn luminance(c: vec3f) -> f32 { return 0.2126 * c.x + 0.7152 * c.y + 0.0722 * c.z; }
fn rgbToHsv(c: vec3f) -> vec3f {
  let mx = max(c.x, max(c.y, c.z)); let mn = min(c.x, min(c.y, c.z)); let d = mx - mn;
  var h = 0.0;
  if (d > 0.0) {
    if (mx == c.x) { h = (c.y - c.z) / d + select(0.0, 6.0, c.y < c.z); }
    else if (mx == c.y) { h = (c.z - c.x) / d + 2.0; }
    else { h = (c.x - c.y) / d + 4.0; }
    h = h / 6.0;
  }
  return vec3f(h, select(0.0, d / mx, mx > 0.0), mx);
}
fn hsvToRgb(c: vec3f) -> vec3f {
  let h = (c.x - floor(c.x)) * 6.0; let s = c.y; let v = c.z;
  let fi = floor(h); let f = h - fi; let i = i32(fi) % 6;
  let p = v * (1.0 - s); let q = v * (1.0 - s * f); let t = v * (1.0 - s * (1.0 - f));
  if (i == 0) { return vec3f(v, t, p); }
  if (i == 1) { return vec3f(q, v, p); }
  if (i == 2) { return vec3f(p, v, t); }
  if (i == 3) { return vec3f(p, q, v); }
  if (i == 4) { return vec3f(t, p, v); }
  return vec3f(v, p, q);
}

fn avg3(v: vec3f) -> f32 { return (v.x + v.y + v.z) / 3.0; }
fn avg2(v: vec2f) -> f32 { return (v.x + v.y) / 2.0; }
fn q8(x: f32) -> u32 { if (!(x > 0.0)) { return 0u; } if (x >= 1.0) { return 255u; } return u32(floor(x * 255.0 + 0.5)); }
fn qn(x: f32) -> u32 { return u32(clamp(floor(127.0 * x + 128.5), 0.0, 255.0)); }
fn pack4(a: u32, b: u32, c: u32, d: u32) -> u32 { return a | (b << 8u) | (c << 16u) | (d << 24u); }
fn img(layer: i32, uv: vec2f) -> vec4f {
  let S = 512;
  let fx = (uv.x - floor(uv.x)) * f32(S) - 0.5; let fy = (uv.y - floor(uv.y)) * f32(S) - 0.5;
  let x0 = floor(fx); let y0 = floor(fy); let tx = fx - x0; let ty = fy - y0;
  let ix = i32(x0); let iy = i32(y0);
  let xa = wrapI(ix, S); let xb = wrapI(ix + 1, S); let ya = wrapI(iy, S); let yb = wrapI(iy + 1, S);
  let a = textureLoad(IMGS, vec2i(xa, ya), layer, 0); let bb = textureLoad(IMGS, vec2i(xb, ya), layer, 0);
  let c = textureLoad(IMGS, vec2i(xa, yb), layer, 0); let d = textureLoad(IMGS, vec2i(xb, yb), layer, 0);
  return a * ((1.0 - tx) * (1.0 - ty)) + bb * (tx * (1.0 - ty)) + c * ((1.0 - tx) * ty) + d * (tx * ty);
}
fn n14_color(uv: vec2f) -> vec3f { let q = uv; let y = q.y * 2.0; let row = floor(y); let rw = wrapI(i32(row), 2); let x = q.x * 3.0 + select(0.0, 0.0, (rw & 1) == 1); let col = floor(x); let cw = wrapI(i32(col), 3); let e = min(min(x - col, 1.0 - (x - col)) * 0.3333333333333333, min(y - row, 1.0 - (y - row)) * 0.5) - 0.01; let inside = select(0.0, 1.0, e > 0.0); let hgt = smooth1(clamp(e / 0.01, 0.0, 1.0)); let rnd = hash01(cw, rw, 2u); return select(vec3f(0.3762621229909065, 0.3662525955988395, 0.3419144249086609), vec3f(0.83879901174074, 0.8227857543962835, 0.7758222183174236) * (1.0 - 0.3 * rnd), e > 0.0); }
fn n14_fac(uv: vec2f) -> f32 { let q = uv; let y = q.y * 2.0; let row = floor(y); let rw = wrapI(i32(row), 2); let x = q.x * 3.0 + select(0.0, 0.0, (rw & 1) == 1); let col = floor(x); let cw = wrapI(i32(col), 3); let e = min(min(x - col, 1.0 - (x - col)) * 0.3333333333333333, min(y - row, 1.0 - (y - row)) * 0.5) - 0.01; let inside = select(0.0, 1.0, e > 0.0); let hgt = smooth1(clamp(e / 0.01, 0.0, 1.0)); let rnd = hash01(cw, rw, 2u); return inside; }
fn n14_height(uv: vec2f) -> f32 { let q = uv; let y = q.y * 2.0; let row = floor(y); let rw = wrapI(i32(row), 2); let x = q.x * 3.0 + select(0.0, 0.0, (rw & 1) == 1); let col = floor(x); let cw = wrapI(i32(col), 3); let e = min(min(x - col, 1.0 - (x - col)) * 0.3333333333333333, min(y - row, 1.0 - (y - row)) * 0.5) - 0.01; let inside = select(0.0, 1.0, e > 0.0); let hgt = smooth1(clamp(e / 0.01, 0.0, 1.0)); let rnd = hash01(cw, rw, 2u); return hgt; }
fn n14_id(uv: vec2f) -> f32 { let q = uv; let y = q.y * 2.0; let row = floor(y); let rw = wrapI(i32(row), 2); let x = q.x * 3.0 + select(0.0, 0.0, (rw & 1) == 1); let col = floor(x); let cw = wrapI(i32(col), 3); let e = min(min(x - col, 1.0 - (x - col)) * 0.3333333333333333, min(y - row, 1.0 - (y - row)) * 0.5) - 0.01; let inside = select(0.0, 1.0, e > 0.0); let hgt = smooth1(clamp(e / 0.01, 0.0, 1.0)); let rnd = hash01(cw, rw, 2u); return rnd; }
fn n30_normal(uv: vec2f) -> vec3f { let c = n14_color(uv); let s = 2.0; return normalize(vec3f((2.0 * c.x - 1.0) * s, (2.0 * c.y - 1.0) * s * -1.0, max(1e-6, 2.0 * c.z - 1.0))); }
fn n5_color(uv: vec2f) -> vec3f { let t = img(0, uv); return srgbDecode3(t.xyz); }
fn n5_alpha(uv: vec2f) -> f32 { let t = img(0, uv); return t.w; }
fn n8_color(uv: vec2f) -> vec3f { let q = floor(uv * 4.0); let k = f32((i32(q.x) + i32(q.y)) & 1); return select(vec3f(0.8069522576692516, 0.8069522576692516, 0.8069522576692516), vec3f(0.0295568344378088, 0.0295568344378088, 0.0295568344378088), k > 0.5); }
fn n8_fac(uv: vec2f) -> f32 { let q = floor(uv * 4.0); let k = f32((i32(q.x) + i32(q.y)) & 1); return k; }
fn n9_fac(uv: vec2f) -> f32 { let x = vec2f(n8_fac(uv)) * 6.0; return fbm(x.x, x.y, 6, 6, 3, 0.5, 7u); }
fn n9_color(uv: vec2f) -> vec3f { let x = vec2f(n8_fac(uv)) * 6.0; return vec3f(fbm(x.x, x.y, 6, 6, 3, 0.5, 7u), fbm(x.x, x.y, 6, 6, 3, 0.5, 7926u), fbm(x.x, x.y, 6, 6, 3, 0.5, 15888u)); }
fn n29_normal(uv: vec2f) -> vec3f { let dx = (n9_fac(uv + vec2f(0.015625, 0.0)) - n9_fac(uv - vec2f(0.015625, 0.0))) * -0.16; let dy = (n9_fac(uv + vec2f(0.0, 0.015625)) - n9_fac(uv - vec2f(0.0, 0.015625))) * -0.16; let n = vec3f(0.0, 0.0, 1.0); let nz = max(1e-6, n.z); return normalize(vec3f(n.x / nz - dx, n.y / nz - dy, 1.0)); }
fn n3_value(uv: vec2f) -> f32 {  return 0.7; }
fn n4_uv(uv: vec2f) -> vec2f { let q = (uv * vec2f(2.0, 3.0) + vec2f(0.1, -0.2)); return vec2f(-q.y, q.x); }
fn n2_color(uv: vec2f) -> vec3f {  return vec3f(0.033104766570885055, 0.13286832155381798, 0.6038273388553378); }
@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) g: vec3u) {
  if (g.x >= 64u || g.y >= 64u) { return; }
  let uv = (vec2f(g.xy) + vec2f(0.5)) / 64.0;
  let o = g.y * 64u + g.x;
  { let c = n30_normal(uv); OUT_BASE[o] = pack4(q8(srgbEncode(c.x)), q8(srgbEncode(c.y)), q8(srgbEncode(c.z)), q8(n5_alpha(uv))); }
  { let n = n29_normal(uv); let l = length(n); let m = select(n, n / l, l > 0.0); OUT_DATA[o] = pack4(qn(m.x), qn(m.y), q8(n3_value(uv)), q8(avg2(n4_uv(uv)))); }
  { let c = n2_color(uv); OUT_EMIT[o] = pack4(q8(srgbEncode(c.x)), q8(srgbEncode(c.y)), q8(srgbEncode(c.z)), 255u); }
  OUT_HEIGHT[o] = n9_fac(uv);
},plan={averaged=[s:emission_luminance,s:base_weight,s:base_diffuse_roughness,s:specular_weight,s:specular_color,s:specular_ior,s:specular_roughness_anisotropy,s:transmission_weight,s:transmission_color,s:transmission_depth,s:subsurface_weight,s:subsurface_color,s:subsurface_radius,s:coat_weight,s:coat_color,s:coat_roughness,s:coat_ior,s:fuzz_weight,s:fuzz_color,s:fuzz_roughness,s:thin_film_weight,s:thin_film_thickness,s:thin_film_ior],linked=[s:base_color,s:base_metalness,s:specular_roughness,s:normal,s:geometry_opacity,s:emission_color,s:emission_luminance,s:displacement,s:base_weight,s:base_diffuse_roughness,s:specular_weight,s:specular_color,s:specular_ior,s:specular_roughness_anisotropy,s:transmission_weight,s:transmission_color,s:transmission_depth,s:subsurface_weight,s:subsurface_color,s:subsurface_radius,s:coat_weight,s:coat_color,s:coat_roughness,s:coat_ior,s:fuzz_weight,s:fuzz_color,s:fuzz_roughness,s:thin_film_weight,s:thin_film_thickness,s:thin_film_ior],need={base=true,data=true,emit=true,height=true}}},gfCode=s:fn n14_color(uv: vec2f) -> vec3f { let q = uv; let y = q.y * 2.0; let row = floor(y); let rw = wrapI(i32(row), 2); let x = q.x * 3.0 + select(0.0, 0.0, (rw & 1) == 1); let col = floor(x); let cw = wrapI(i32(col), 3); let e = min(min(x - col, 1.0 - (x - col)) * 0.16666666666666666, min(y - row, 1.0 - (y - row)) * 0.125) - 0.01; let inside = select(0.0, 1.0, e > 0.0); let hgt = smooth1(clamp(e / 0.01, 0.0, 1.0)); let rnd = hash01(cw, rw, 2u); return select(vec3f(0.3762621229909065, 0.3662525955988395, 0.3419144249086609), vec3f(0.83879901174074, 0.8227857543962835, 0.7758222183174236) * (1.0 - 0.3 * rnd), e > 0.0); }
fn n14_fac(uv: vec2f) -> f32 { let q = uv; let y = q.y * 2.0; let row = floor(y); let rw = wrapI(i32(row), 2); let x = q.x * 3.0 + select(0.0, 0.0, (rw & 1) == 1); let col = floor(x); let cw = wrapI(i32(col), 3); let e = min(min(x - col, 1.0 - (x - col)) * 0.16666666666666666, min(y - row, 1.0 - (y - row)) * 0.125) - 0.01; let inside = select(0.0, 1.0, e > 0.0); let hgt = smooth1(clamp(e / 0.01, 0.0, 1.0)); let rnd = hash01(cw, rw, 2u); return inside; }
fn n14_height(uv: vec2f) -> f32 { let q = uv; let y = q.y * 2.0; let row = floor(y); let rw = wrapI(i32(row), 2); let x = q.x * 3.0 + select(0.0, 0.0, (rw & 1) == 1); let col = floor(x); let cw = wrapI(i32(col), 3); let e = min(min(x - col, 1.0 - (x - col)) * 0.16666666666666666, min(y - row, 1.0 - (y - row)) * 0.125) - 0.01; let inside = select(0.0, 1.0, e > 0.0); let hgt = smooth1(clamp(e / 0.01, 0.0, 1.0)); let rnd = hash01(cw, rw, 2u); return hgt; }
fn n14_id(uv: vec2f) -> f32 { let q = uv; let y = q.y * 2.0; let row = floor(y); let rw = wrapI(i32(row), 2); let x = q.x * 3.0 + select(0.0, 0.0, (rw & 1) == 1); let col = floor(x); let cw = wrapI(i32(col), 3); let e = min(min(x - col, 1.0 - (x - col)) * 0.16666666666666666, min(y - row, 1.0 - (y - row)) * 0.125) - 0.01; let inside = select(0.0, 1.0, e > 0.0); let hgt = smooth1(clamp(e / 0.01, 0.0, 1.0)); let rnd = hash01(cw, rw, 2u); return rnd; }
fn n30_normal(uv: vec2f) -> vec3f { let c = n14_color(uv); let s = 2.0; return normalize(vec3f((2.0 * c.x - 1.0) * s, (2.0 * c.y - 1.0) * s * -1.0, max(1e-6, 2.0 * c.z - 1.0))); }
fn n13_color(uv: vec2f) -> vec3f { let q = uv; let y = q.y * 4.0; let row = floor(y); let rw = wrapI(i32(row), 4); let x = q.x * 3.0 + select(0.0, 0.5, (rw & 1) == 1); let col = floor(x); let cw = wrapI(i32(col), 3); let e = min(min(x - col, 1.0 - (x - col)) * 0.16666666666666666, min(y - row, 1.0 - (y - row)) * 0.0625) - 0.01; let inside = select(0.0, 1.0, e > 0.0); let hgt = smooth1(clamp(e / 0.01, 0.0, 1.0)); let rnd = hash01(cw, rw, 1u); return select(vec3f(0.5088813208549338, 0.4620769996544071, 0.39157247774972326), mix(vec3f(0.33245153634617935, 0.06847816984440017, 0.03560131487502034), vec3f(0.1946178304415758, 0.03688945040110004, 0.019382360956935723), rnd), e > 0.0); }
fn n13_fac(uv: vec2f) -> f32 { let q = uv; let y = q.y * 4.0; let row = floor(y); let rw = wrapI(i32(row), 4); let x = q.x * 3.0 + select(0.0, 0.5, (rw & 1) == 1); let col = floor(x); let cw = wrapI(i32(col), 3); let e = min(min(x - col, 1.0 - (x - col)) * 0.16666666666666666, min(y - row, 1.0 - (y - row)) * 0.0625) - 0.01; let inside = select(0.0, 1.0, e > 0.0); let hgt = smooth1(clamp(e / 0.01, 0.0, 1.0)); let rnd = hash01(cw, rw, 1u); return inside; }
fn n13_height(uv: vec2f) -> f32 { let q = uv; let y = q.y * 4.0; let row = floor(y); let rw = wrapI(i32(row), 4); let x = q.x * 3.0 + select(0.0, 0.5, (rw & 1) == 1); let col = floor(x); let cw = wrapI(i32(col), 3); let e = min(min(x - col, 1.0 - (x - col)) * 0.16666666666666666, min(y - row, 1.0 - (y - row)) * 0.0625) - 0.01; let inside = select(0.0, 1.0, e > 0.0); let hgt = smooth1(clamp(e / 0.01, 0.0, 1.0)); let rnd = hash01(cw, rw, 1u); return hgt; }
fn n13_id(uv: vec2f) -> f32 { let q = uv; let y = q.y * 4.0; let row = floor(y); let rw = wrapI(i32(row), 4); let x = q.x * 3.0 + select(0.0, 0.5, (rw & 1) == 1); let col = floor(x); let cw = wrapI(i32(col), 3); let e = min(min(x - col, 1.0 - (x - col)) * 0.16666666666666666, min(y - row, 1.0 - (y - row)) * 0.0625) - 0.01; let inside = select(0.0, 1.0, e > 0.0); let hgt = smooth1(clamp(e / 0.01, 0.0, 1.0)); let rnd = hash01(cw, rw, 1u); return rnd; }
fn n8_color(uv: vec2f) -> vec3f { let q = floor(uv * 4.0); let k = f32((i32(q.x) + i32(q.y)) & 1); return select(vec3f(0.8069522576692516, 0.8069522576692516, 0.8069522576692516), vec3f(0.0295568344378088, 0.0295568344378088, 0.0295568344378088), k > 0.5); }
fn n8_fac(uv: vec2f) -> f32 { let q = floor(uv * 4.0); let k = f32((i32(q.x) + i32(q.y)) & 1); return k; }
fn n9_fac(uv: vec2f) -> f32 { let x = vec2f(n8_fac(uv)) * 6.0; return fbm(x.x, x.y, 6, 6, 3, 0.5, 7u); }
fn n9_color(uv: vec2f) -> vec3f { let x = vec2f(n8_fac(uv)) * 6.0; return vec3f(fbm(x.x, x.y, 6, 6, 3, 0.5, 7u), fbm(x.x, x.y, 6, 6, 3, 0.5, 7926u), fbm(x.x, x.y, 6, 6, 3, 0.5, 15888u)); }
fn n29_normal(uv: vec2f) -> vec3f { let dx = (n9_fac(uv + vec2f(0.015625, 0.0)) - n9_fac(uv - vec2f(0.015625, 0.0))) * -0.32; let dy = (n9_fac(uv + vec2f(0.0, 0.015625)) - n9_fac(uv - vec2f(0.0, 0.015625))) * -0.64; let n = vec3f(0.0, 0.0, 1.0); let nz = max(1e-6, n.z); return normalize(vec3f(n.x / nz - dx, n.y / nz - dy, 1.0)); },gfInputs=[s:n30_normal(uv),s:n13_color(uv),s:n29_normal(uv),s:n29_normal(uv + vec2f(0.1, 0.2)),s:n9_fac(uv)],imageKeys=[s:img1,s:lib:brick-red:albedo,s:lib:brick-red:data,s:imgc,s:imgo],raw={format=s:cc-material,links=[{from=[n:3.00000000000000000e1,s:normal],to=[n:1.00000000000000000e0,s:base_color]},{from=[n:3.00000000000000000e0,s:value],to=[n:1.00000000000000000e0,s:base_metalness]},{from=[n:5.00000000000000000e0,s:alpha],to=[n:1.00000000000000000e0,s:specular_roughness]},{from=[n:2.90000000000000000e1,s:normal],to=[n:1.00000000000000000e0,s:normal]},{from=[n:4.00000000000000000e0,s:uv],to=[n:1.00000000000000000e0,s:geometry_opacity]},{from=[n:2.00000000000000000e0,s:color],to=[n:1.00000000000000000e0,s:emission_color]},{from=[n:7.00000000000000000e0,s:color],to=[n:1.00000000000000000e0,s:emission_luminance]},{from=[n:9.00000000000000000e0,s:fac],to=[n:1.00000000000000000e0,s:displacement]},{from=[n:8.00000000000000000e0,s:fac],to=[n:1.00000000000000000e0,s:base_weight]},{from=[n:1.10000000000000000e1,s:distance],to=[n:1.00000000000000000e0,s:base_diffuse_roughness]},{from=[n:1.10000000000000000e1,s:edge],to=[n:1.00000000000000000e0,s:specular_weight]},{from=[n:1.10000000000000000e1,s:color],to=[n:1.00000000000000000e0,s:specular_color]},{from=[n:1.40000000000000000e1,s:height],to=[n:1.00000000000000000e0,s:specular_ior]},{from=[n:1.30000000000000000e1,s:id],to=[n:1.00000000000000000e0,s:specular_roughness_anisotropy]},{from=[n:1.00000000000000000e1,s:fac],to=[n:1.00000000000000000e0,s:transmission_weight]},{from=[n:1.20000000000000000e1,s:color],to=[n:1.00000000000000000e0,s:transmission_color]},{from=[n:7.00000000000000000e0,s:height],to=[n:1.00000000000000000e0,s:transmission_depth]},{from=[n:7.00000000000000000e0,s:roughness],to=[n:1.00000000000000000e0,s:subsurface_weight]},{from=[n:1.80000000000000000e1,s:color],to=[n:1.00000000000000000e0,s:subsurface_color]},{from=[n:1.00000000000000000e1,s:color],to=[n:1.00000000000000000e0,s:subsurface_radius]},{from=[n:1.40000000000000000e1,s:fac],to=[n:1.00000000000000000e0,s:coat_weight]},{from=[n:1.30000000000000000e1,s:color],to=[n:1.00000000000000000e0,s:coat_color]},{from=[n:1.50000000000000000e1,s:fac],to=[n:1.00000000000000000e0,s:coat_roughness]},{from=[n:1.60000000000000000e1,s:fac],to=[n:1.00000000000000000e0,s:coat_ior]},{from=[n:1.70000000000000000e1,s:fac],to=[n:1.00000000000000000e0,s:fuzz_weight]},{from=[n:1.90000000000000000e1,s:color],to=[n:1.00000000000000000e0,s:fuzz_color]},{from=[n:2.00000000000000000e1,s:color],to=[n:1.00000000000000000e0,s:fuzz_roughness]},{from=[n:2.10000000000000000e1,s:color],to=[n:1.00000000000000000e0,s:thin_film_weight]},{from=[n:2.20000000000000000e1,s:color],to=[n:1.00000000000000000e0,s:thin_film_thickness]},{from=[n:2.50000000000000000e1,s:r],to=[n:1.00000000000000000e0,s:thin_film_ior]},{from=[n:8.00000000000000000e0,s:fac],to=[n:9.00000000000000000e0,s:uv]},{from=[n:9.00000000000000000e0,s:color],to=[n:1.00000000000000000e1,s:uv]},{from=[n:1.20000000000000000e1,s:fac],to=[n:1.70000000000000000e1,s:uv]},{from=[n:1.70000000000000000e1,s:fac],to=[n:2.00000000000000000e1,s:fac]},{from=[n:1.70000000000000000e1,s:color],to=[n:2.40000000000000000e1,s:color]},{from=[n:1.50000000000000000e1,s:color],to=[n:2.20000000000000000e1,s:color]},{from=[n:1.60000000000000000e1,s:color],to=[n:2.30000000000000000e1,s:color]},{from=[n:2.30000000000000000e1,s:color],to=[n:1.90000000000000000e1,s:b]},{from=[n:2.00000000000000000e0,s:color],to=[n:1.90000000000000000e1,s:a]},{from=[n:9.00000000000000000e0,s:fac],to=[n:1.90000000000000000e1,s:fac]},{from=[n:2.40000000000000000e1,s:color],to=[n:2.50000000000000000e1,s:color]},{from=[n:2.50000000000000000e1,s:g],to=[n:2.70000000000000000e1,s:a]},{from=[n:2.50000000000000000e1,s:b],to=[n:2.80000000000000000e1,s:value]},{from=[n:2.80000000000000000e1,s:value],to=[n:2.60000000000000000e1,s:r]},{from=[n:2.70000000000000000e1,s:value],to=[n:2.60000000000000000e1,s:g]},{from=[n:1.30000000000000000e1,s:fac],to=[n:2.60000000000000000e1,s:b]},{from=[n:2.60000000000000000e1,s:color],to=[n:2.10000000000000000e1,s:color]},{from=[n:9.00000000000000000e0,s:fac],to=[n:2.90000000000000000e1,s:height]},{from=[n:1.40000000000000000e1,s:color],to=[n:3.00000000000000000e1,s:color]}],name=s:full,nodes=[{id=n:1.00000000000000000e0,params={},type=s:output,values={base_color=s:#ff0000},x=n:0.00000000000000000e0,y=n:0.00000000000000000e0},{id=n:2.00000000000000000e0,params={color=s:#3366cc},type=s:rgb,values={}},{id=n:3.00000000000000000e0,params={value=n:6.99999999999999956e-1},type=s:value,values={}},{id=n:4.00000000000000000e0,params={offset_u=n:1.00000000000000006e-1,offset_v=n:-2.00000000000000011e-1,repeat_u=n:2.00000000000000000e0,repeat_v=n:3.00000000000000000e0,rotate=s:90},type=s:texcoord,values={}},{id=n:5.00000000000000000e0,params={image=s:img1,space=s:color},type=s:image,values={}},{id=n:6.00000000000000000e0,params={image=s:img1,space=s:data},type=s:image,values={}},{id=n:7.00000000000000000e0,params={material=s:brick-red},type=s:library,values={}},{id=n:8.00000000000000000e0,params={scale=n:4.00000000000000000e0},type=s:checker,values={}},{id=n:9.00000000000000000e0,params={detail=n:3.00000000000000000e0,roughness=n:5.00000000000000000e-1,scale=n:6.00000000000000000e0,seed=n:7.00000000000000000e0},type=s:noise,values={}},{id=n:1.00000000000000000e1,params={detail=n:2.00000000000000000e0,roughness=n:5.00000000000000000e-1,scale=n:4.00000000000000000e0,seed=n:9.00000000000000000e0},type=s:noise,values={}},{id=n:1.10000000000000000e1,params={metric=s:manhattan,randomness=n:8.00000000000000044e-1,scale=n:5.00000000000000000e0,seed=n:3.00000000000000000e0},type=s:voronoi,values={}},{id=n:1.20000000000000000e1,params={bands=n:5.00000000000000000e0,detail=n:2.00000000000000000e0,direction=s:diagonal,distortion=n:1.50000000000000000e0,profile=s:triangle,seed=n:4.00000000000000000e0},type=s:wave,values={}},{id=n:1.30000000000000000e1,params={bevel=n:1.00000000000000002e-2,columns=n:3.00000000000000000e0,gap=n:2.00000000000000004e-2,offset=n:5.00000000000000000e-1,rows=n:4.00000000000000000e0,seed=n:1.00000000000000000e0},type=s:brick,values={}},{id=n:1.40000000000000000e1,params={across=n:3.00000000000000000e0,bevel=n:1.00000000000000002e-2,gap=n:2.00000000000000004e-2,seed=n:2.00000000000000000e0,up=n:2.00000000000000000e0,variation=n:2.99999999999999989e-1},type=s:tiles,values={}},{id=n:1.50000000000000000e1,params={distortion=n:6.99999999999999956e-1,grain=n:2.50000000000000000e-1,rings=n:1.00000000000000000e1,seed=n:6.00000000000000000e0,sharpness=n:2.50000000000000000e0},type=s:wood,values={}},{id=n:1.60000000000000000e1,params={bands=n:4.00000000000000000e0,detail=n:4.00000000000000000e0,seed=n:8.00000000000000000e0,sharpness=n:6.00000000000000000e0,turbulence=n:2.50000000000000000e0},type=s:marble,values={}},{id=n:1.70000000000000000e1,params={kind=s:radial},type=s:gradient,values={}},{id=n:1.80000000000000000e1,params={breakup=n:6.00000000000000000e0,curvature=s:imgc,edges=n:5.99999999999999978e-1,grime=n:4.00000000000000022e-1,occlusion=s:imgo,seed=n:5.00000000000000000e0},type=s:wear,values={}},{id=n:1.90000000000000000e1,params={clamp=true,mode=s:overlay},type=s:mix,values={}},{id=n:2.00000000000000000e1,params={interpolation=s:smooth,stops=[{color=s:#102030,p=n:1.00000000000000006e-1},{color=s:#f0a050,p=n:5.99999999999999978e-1},{color=s:#ffffff,p=n:9.00000000000000022e-1}]},type=s:ramp,values={}},{id=n:2.10000000000000000e1,params={},type=s:hsv,values={fac=n:5.99999999999999978e-1,hue=n:2.00000000000000011e-1,saturation=n:1.19999999999999996e0,value=n:8.00000000000000044e-1}},{id=n:2.20000000000000000e1,params={},type=s:brightcontrast,values={bright=n:1.00000000000000006e-1,contrast=n:-2.00000000000000011e-1}},{id=n:2.30000000000000000e1,params={},type=s:invert,values={fac=n:4.00000000000000022e-1}},{id=n:2.40000000000000000e1,params={},type=s:gamma,values={gamma=n:1.50000000000000000e0}},{id=n:2.50000000000000000e1,params={},type=s:separate,values={}},{id=n:2.60000000000000000e1,params={},type=s:combine,values={}},{id=n:2.70000000000000000e1,params={clamp=false,op=s:smoothstep},type=s:math,values={b=n:2.00000000000000011e-1,c=n:8.00000000000000044e-1}},{id=n:2.80000000000000000e1,params={clamp=false,from_max=n:1.00000000000000000e0,from_min=n:0.00000000000000000e0,to_max=n:5.00000000000000000e0,to_min=n:-2.00000000000000000e0},type=s:maprange,values={value=n:5.00000000000000000e-1}},{id=n:2.90000000000000000e1,params={invert=true},type=s:bump,values={distance=n:2.00000000000000004e-2,strength=n:1.50000000000000000e0}},{id=n:3.00000000000000000e1,params={convention=s:directx},type=s:normalmap,values={strength=n:2.00000000000000000e0}}],version=n:1.00000000000000000e0},raw2={format=s:cc-material,links=[{from=[n:2.00000000000000000e0,s:color],to=[n:1.00000000000000000e0,s:base_color]},{from=[n:3.00000000000000000e0,s:value],to=[n:1.00000000000000000e0,s:specular_roughness]},{from=[n:4.00000000000000000e0,s:fac],to=[n:1.00000000000000000e0,s:base_metalness]},{from=[n:3.00000000000000000e0,s:value],to=[n:1.00000000000000000e0,s:geometry_opacity]},{from=[n:5.00000000000000000e0,s:color],to=[n:1.00000000000000000e0,s:transmission_color]},{from=[n:4.00000000000000000e0,s:fac],to=[n:5.00000000000000000e0,s:fac]},{from=[n:2.00000000000000000e0,s:color],to=[n:5.00000000000000000e0,s:a]},{from=[n:4.00000000000000000e0,s:color],to=[n:5.00000000000000000e0,s:b]}],nodes=[{id=n:1.00000000000000000e0,type=s:output},{id=n:2.00000000000000000e0,params={color=s:#ff0000},type=s:rgb},{id=n:3.00000000000000000e0,params={value=n:2.50000000000000000e-1},type=s:value},{id=n:4.00000000000000000e0,params={detail=n:2.00000000000000000e0,roughness=n:5.00000000000000000e-1,scale=n:3.00000000000000000e0,seed=n:7.00000000000000000e0},type=s:noise},{id=n:5.00000000000000000e0,params={clamp=true,mode=s:overlay},type=s:mix}]},small={bindings={base=n:0.00000000000000000e0,data=n:1.00000000000000000e0},code=s:@group(0) @binding(0) var<storage, read_write> OUT_BASE: array<u32>;
@group(0) @binding(1) var<storage, read_write> OUT_DATA: array<u32>;

fn pcg(v: u32) -> u32 {
  let state = v * 747796405u + 2891336453u;
  let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
  return (word >> 22u) ^ word;
}
fn hash01(x: i32, y: i32, seed: u32) -> f32 { return f32(pcg(bitcast<u32>(x) ^ pcg(bitcast<u32>(y) ^ pcg(seed))) >> 8u) * (1.0 / 16777216.0); }
fn wrapI(a: i32, n: i32) -> i32 { return ((a % n) + n) % n; }
fn smooth1(t: f32) -> f32 { return t * t * (3.0 - 2.0 * t); }
fn vnoise(x: f32, y: f32, px: i32, py: i32, seed: u32) -> f32 {
  let x0 = floor(x); let y0 = floor(y);
  let fx = smooth1(x - x0); let fy = smooth1(y - y0);
  let ix = i32(x0); let iy = i32(y0);
  let xa = wrapI(ix, px); let xb = wrapI(ix + 1, px); let ya = wrapI(iy, py); let yb = wrapI(iy + 1, py);
  let a = hash01(xa, ya, seed); let b = hash01(xb, ya, seed); let c = hash01(xa, yb, seed); let d = hash01(xb, yb, seed);
  return a + (b - a) * fx + (c - a) * fy + (a - b - c + d) * fx * fy;
}
fn fbm(x: f32, y: f32, px: i32, py: i32, octaves: i32, gain: f32, seed: u32) -> f32 {
  var s = 0.0; var amp = 1.0; var norm = 0.0; var f = 1.0; var fi = 1;
  for (var o = 0; o < octaves; o++) {
    s += amp * vnoise(x * f, y * f, px * fi, py * fi, seed + u32(o) * 101u);
    norm += amp; amp *= gain; f *= 2.0; fi *= 2;
  }
  return select(0.0, s / norm, norm > 0.0);
}
fn voronoi(x: f32, y: f32, px: i32, py: i32, rand: f32, seed: u32, manhattan: bool) -> vec4f {
  let ix = i32(floor(x)); let iy = i32(floor(y));
  var f1 = 1e9; var f2 = 1e9; var cx = 0; var cy = 0;
  for (var j = -1; j <= 1; j++) {
    for (var i = -1; i <= 1; i++) {
      let gx = ix + i; let gy = iy + j; let wx = wrapI(gx, px); let wy = wrapI(gy, py);
      let dx = f32(gx) + 0.5 + (hash01(wx, wy, seed) - 0.5) * rand - x;
      let dy = f32(gy) + 0.5 + (hash01(wx, wy, seed + 1u) - 0.5) * rand - y;
      let d = select(sqrt(dx * dx + dy * dy), abs(dx) + abs(dy), manhattan);
      if (d < f1) { f2 = f1; f1 = d; cx = wx; cy = wy; } else if (d < f2) { f2 = d; }
    }
  }
  return vec4f(f1, f2, f32(cx), f32(cy));
}
fn waveProfile(p: f32, kind: i32) -> f32 {
  let f = p - floor(p);
  if (kind == 1) { return f; }
  if (kind == 2) { return 1.0 - abs(2.0 * f - 1.0); }
  return 0.5 + 0.5 * sin(6.283185307179586 * p);
}
fn srgbDecode(c: f32) -> f32 { return select(pow((c + 0.055) / 1.055, 2.4), c / 12.92, c <= 0.04045); }
fn srgbEncode(c: f32) -> f32 { return select(1.055 * pow(c, 1.0 / 2.4) - 0.055, 12.92 * c, c <= 0.0031308); }
fn srgbDecode3(c: vec3f) -> vec3f { return vec3f(srgbDecode(c.x), srgbDecode(c.y), srgbDecode(c.z)); }
fn luminance(c: vec3f) -> f32 { return 0.2126 * c.x + 0.7152 * c.y + 0.0722 * c.z; }
fn rgbToHsv(c: vec3f) -> vec3f {
  let mx = max(c.x, max(c.y, c.z)); let mn = min(c.x, min(c.y, c.z)); let d = mx - mn;
  var h = 0.0;
  if (d > 0.0) {
    if (mx == c.x) { h = (c.y - c.z) / d + select(0.0, 6.0, c.y < c.z); }
    else if (mx == c.y) { h = (c.z - c.x) / d + 2.0; }
    else { h = (c.x - c.y) / d + 4.0; }
    h = h / 6.0;
  }
  return vec3f(h, select(0.0, d / mx, mx > 0.0), mx);
}
fn hsvToRgb(c: vec3f) -> vec3f {
  let h = (c.x - floor(c.x)) * 6.0; let s = c.y; let v = c.z;
  let fi = floor(h); let f = h - fi; let i = i32(fi) % 6;
  let p = v * (1.0 - s); let q = v * (1.0 - s * f); let t = v * (1.0 - s * (1.0 - f));
  if (i == 0) { return vec3f(v, t, p); }
  if (i == 1) { return vec3f(q, v, p); }
  if (i == 2) { return vec3f(p, v, t); }
  if (i == 3) { return vec3f(p, q, v); }
  if (i == 4) { return vec3f(t, p, v); }
  return vec3f(v, p, q);
}

fn avg3(v: vec3f) -> f32 { return (v.x + v.y + v.z) / 3.0; }
fn avg2(v: vec2f) -> f32 { return (v.x + v.y) / 2.0; }
fn q8(x: f32) -> u32 { if (!(x > 0.0)) { return 0u; } if (x >= 1.0) { return 255u; } return u32(floor(x * 255.0 + 0.5)); }
fn qn(x: f32) -> u32 { return u32(clamp(floor(127.0 * x + 128.5), 0.0, 255.0)); }
fn pack4(a: u32, b: u32, c: u32, d: u32) -> u32 { return a | (b << 8u) | (c << 16u) | (d << 24u); }

fn n2_color(uv: vec2f) -> vec3f {  return vec3f(1.0, 0.0, 0.0); }
fn n3_value(uv: vec2f) -> f32 {  return 0.25; }
fn n4_fac(uv: vec2f) -> f32 { let x = uv * 3.0; return fbm(x.x, x.y, 3, 3, 2, 0.5, 7u); }
fn n4_color(uv: vec2f) -> vec3f { let x = uv * 3.0; return vec3f(fbm(x.x, x.y, 3, 3, 2, 0.5, 7u), fbm(x.x, x.y, 3, 3, 2, 0.5, 7926u), fbm(x.x, x.y, 3, 3, 2, 0.5, 15888u)); }
@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) g: vec3u) {
  if (g.x >= 32u || g.y >= 32u) { return; }
  let uv = (vec2f(g.xy) + vec2f(0.5)) / 32.0;
  let o = g.y * 32u + g.x;
  { let c = n2_color(uv); OUT_BASE[o] = pack4(q8(srgbEncode(c.x)), q8(srgbEncode(c.y)), q8(srgbEncode(c.z)), q8(n3_value(uv))); }
  { let n = vec3f(0.0, 0.0, 1.0); let l = length(n); let m = select(n, n / l, l > 0.0); OUT_DATA[o] = pack4(qn(m.x), qn(m.y), q8(n4_fac(uv)), q8(n3_value(uv))); }
},plan={averaged=[s:transmission_color],linked=[s:base_color,s:specular_roughness,s:base_metalness,s:geometry_opacity,s:transmission_color],need={base=true,data=true,emit=false,height=false}}}}"#;
const RAW: &str = r##"{"format":"cc-material","version":1,"name":"full","nodes":[{"id":1,"type":"output","x":0,"y":0,"values":{"base_color":"#ff0000"},"params":{}},{"id":2,"type":"rgb","values":{},"params":{"color":"#3366cc"}},{"id":3,"type":"value","values":{},"params":{"value":0.7}},{"id":4,"type":"texcoord","values":{},"params":{"repeat_u":2,"repeat_v":3,"offset_u":0.1,"offset_v":-0.2,"rotate":"90"}},{"id":5,"type":"image","values":{},"params":{"image":"img1","space":"color"}},{"id":6,"type":"image","values":{},"params":{"image":"img1","space":"data"}},{"id":7,"type":"library","values":{},"params":{"material":"brick-red"}},{"id":8,"type":"checker","values":{},"params":{"scale":4}},{"id":9,"type":"noise","values":{},"params":{"scale":6,"detail":3,"roughness":0.5,"seed":7}},{"id":10,"type":"noise","values":{},"params":{"scale":4,"detail":2,"roughness":0.5,"seed":9}},{"id":11,"type":"voronoi","values":{},"params":{"scale":5,"randomness":0.8,"metric":"manhattan","seed":3}},{"id":12,"type":"wave","values":{},"params":{"bands":5,"direction":"diagonal","profile":"triangle","distortion":1.5,"detail":2,"seed":4}},{"id":13,"type":"brick","values":{},"params":{"rows":4,"columns":3,"offset":0.5,"gap":0.02,"bevel":0.01,"seed":1}},{"id":14,"type":"tiles","values":{},"params":{"across":3,"up":2,"variation":0.3,"gap":0.02,"bevel":0.01,"seed":2}},{"id":15,"type":"wood","values":{},"params":{"rings":10,"distortion":0.7,"sharpness":2.5,"grain":0.25,"seed":6}},{"id":16,"type":"marble","values":{},"params":{"bands":4,"turbulence":2.5,"detail":4,"sharpness":6,"seed":8}},{"id":17,"type":"gradient","values":{},"params":{"kind":"radial"}},{"id":18,"type":"wear","values":{},"params":{"curvature":"imgc","occlusion":"imgo","edges":0.6,"grime":0.4,"breakup":6,"seed":5}},{"id":19,"type":"mix","values":{},"params":{"mode":"overlay","clamp":true}},{"id":20,"type":"ramp","values":{},"params":{"stops":[{"p":0.1,"color":"#102030"},{"p":0.6,"color":"#f0a050"},{"p":0.9,"color":"#ffffff"}],"interpolation":"smooth"}},{"id":21,"type":"hsv","values":{"hue":0.2,"saturation":1.2,"value":0.8,"fac":0.6},"params":{}},{"id":22,"type":"brightcontrast","values":{"bright":0.1,"contrast":-0.2},"params":{}},{"id":23,"type":"invert","values":{"fac":0.4},"params":{}},{"id":24,"type":"gamma","values":{"gamma":1.5},"params":{}},{"id":25,"type":"separate","values":{},"params":{}},{"id":26,"type":"combine","values":{},"params":{}},{"id":27,"type":"math","values":{"b":0.2,"c":0.8},"params":{"op":"smoothstep","clamp":false}},{"id":28,"type":"maprange","values":{"value":0.5},"params":{"from_min":0,"from_max":1,"to_min":-2,"to_max":5,"clamp":false}},{"id":29,"type":"bump","values":{"strength":1.5,"distance":0.02},"params":{"invert":true}},{"id":30,"type":"normalmap","values":{"strength":2},"params":{"convention":"directx"}}],"links":[{"from":[30,"normal"],"to":[1,"base_color"]},{"from":[3,"value"],"to":[1,"base_metalness"]},{"from":[5,"alpha"],"to":[1,"specular_roughness"]},{"from":[29,"normal"],"to":[1,"normal"]},{"from":[4,"uv"],"to":[1,"geometry_opacity"]},{"from":[2,"color"],"to":[1,"emission_color"]},{"from":[7,"color"],"to":[1,"emission_luminance"]},{"from":[9,"fac"],"to":[1,"displacement"]},{"from":[8,"fac"],"to":[1,"base_weight"]},{"from":[11,"distance"],"to":[1,"base_diffuse_roughness"]},{"from":[11,"edge"],"to":[1,"specular_weight"]},{"from":[11,"color"],"to":[1,"specular_color"]},{"from":[14,"height"],"to":[1,"specular_ior"]},{"from":[13,"id"],"to":[1,"specular_roughness_anisotropy"]},{"from":[10,"fac"],"to":[1,"transmission_weight"]},{"from":[12,"color"],"to":[1,"transmission_color"]},{"from":[7,"height"],"to":[1,"transmission_depth"]},{"from":[7,"roughness"],"to":[1,"subsurface_weight"]},{"from":[18,"color"],"to":[1,"subsurface_color"]},{"from":[10,"color"],"to":[1,"subsurface_radius"]},{"from":[14,"fac"],"to":[1,"coat_weight"]},{"from":[13,"color"],"to":[1,"coat_color"]},{"from":[15,"fac"],"to":[1,"coat_roughness"]},{"from":[16,"fac"],"to":[1,"coat_ior"]},{"from":[17,"fac"],"to":[1,"fuzz_weight"]},{"from":[19,"color"],"to":[1,"fuzz_color"]},{"from":[20,"color"],"to":[1,"fuzz_roughness"]},{"from":[21,"color"],"to":[1,"thin_film_weight"]},{"from":[22,"color"],"to":[1,"thin_film_thickness"]},{"from":[25,"r"],"to":[1,"thin_film_ior"]},{"from":[8,"fac"],"to":[9,"uv"]},{"from":[9,"color"],"to":[10,"uv"]},{"from":[12,"fac"],"to":[17,"uv"]},{"from":[17,"fac"],"to":[20,"fac"]},{"from":[17,"color"],"to":[24,"color"]},{"from":[15,"color"],"to":[22,"color"]},{"from":[16,"color"],"to":[23,"color"]},{"from":[23,"color"],"to":[19,"b"]},{"from":[2,"color"],"to":[19,"a"]},{"from":[9,"fac"],"to":[19,"fac"]},{"from":[24,"color"],"to":[25,"color"]},{"from":[25,"g"],"to":[27,"a"]},{"from":[25,"b"],"to":[28,"value"]},{"from":[28,"value"],"to":[26,"r"]},{"from":[27,"value"],"to":[26,"g"]},{"from":[13,"fac"],"to":[26,"b"]},{"from":[26,"color"],"to":[21,"color"]},{"from":[9,"fac"],"to":[29,"height"]},{"from":[14,"color"],"to":[30,"color"]}]}"##;
const RAW2: &str = r##"{"format":"cc-material","nodes":[{"id":1,"type":"output"},{"id":2,"type":"rgb","params":{"color":"#ff0000"}},{"id":3,"type":"value","params":{"value":0.25}},{"id":4,"type":"noise","params":{"scale":3,"detail":2,"roughness":0.5,"seed":7}},{"id":5,"type":"mix","params":{"mode":"overlay","clamp":true}}],"links":[{"from":[2,"color"],"to":[1,"base_color"]},{"from":[3,"value"],"to":[1,"specular_roughness"]},{"from":[4,"fac"],"to":[1,"base_metalness"]},{"from":[3,"value"],"to":[1,"geometry_opacity"]},{"from":[5,"color"],"to":[1,"transmission_color"]},{"from":[4,"fac"],"to":[5,"fac"]},{"from":[2,"color"],"to":[5,"a"]},{"from":[4,"color"],"to":[5,"b"]}]}"##;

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
fn plan_json(p: &PlanBake) -> Value {
    json!({"need": {"base": p.need_base, "data": p.need_data, "emit": p.need_emit, "height": p.need_height}, "linked": p.linked, "averaged": p.averaged})
}
fn summary() -> Value {
    let raw: Value = serde_json::from_str(RAW).unwrap();
    let cleaned = G::clean_graph(Some(&raw)).graph;
    let image_keys = I::image_keys(&cleaned);
    let keys_v: Vec<Value> = image_keys.iter().map(|k| json!(k)).collect();
    let c = W::compile_wgsl(&cleaned, 64.0, None, &image_keys).unwrap();
    let full = json!({"code": c.code, "plan": plan_json(&c.plan), "bindings": Value::Object(c.bindings)});
    let mut gf = W::graph_functions(&cleaned, 64.0, [0.5, 0.25], &image_keys);
    let gf_inputs = vec![
        json!(gf.input("base_color", None)),
        json!(gf.input("coat_color", None)),
        json!(gf.input("normal", None)),
        json!(gf.input("normal", Some("uv + vec2f(0.1, 0.2)"))),
        json!(gf.input("displacement", None)),
    ];
    let gf_code = gf.code();
    let raw2: Value = serde_json::from_str(RAW2).unwrap();
    let cleaned2 = G::clean_graph(Some(&raw2)).graph;
    let c2 = W::compile_wgsl(&cleaned2, 32.0, None, &[]).unwrap();
    let small = json!({"code": c2.code, "plan": plan_json(&c2.plan), "bindings": Value::Object(c2.bindings)});
    let g3 = json!({"nodes": [{"id": 1, "type": "output", "values": {}, "params": G::new_graph("")["nodes"][0]["params"].clone()}], "links": []});
    let c3 = W::compile_wgsl(&g3, 16.0, None, &[]).unwrap();
    let empty = json!({"code": c3.code, "plan": plan_json(&c3.plan), "bindings": Value::Object(c3.bindings)});
    json!({"imageKeys": keys_v, "full": full, "gfInputs": gf_inputs, "gfCode": gf_code, "small": small, "raw2": raw2, "empty": empty, "raw": raw})
}

#[test]
fn shading_wgsl_oracle() {
    let got = canon(&summary());
    if got != ORACLE {
        let i = got.bytes().zip(ORACLE.bytes()).position(|(a, b)| a != b).unwrap_or(got.len().min(ORACLE.len()));
        let lo = i.saturating_sub(200);
        panic!(
            "wgsl oracle mismatch at byte {i}:\n got: {}\nwant: {}",
            &got[lo..(i + 300).min(got.len())],
            &ORACLE[lo..(i + 300).min(ORACLE.len())]
        );
    }
}
