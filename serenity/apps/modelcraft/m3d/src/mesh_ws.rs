//! app/mesh.js (0.7 MD.1) — ModelCraft's polygon mesh workspace: half-edge nets in columns, per-element attributes,
//! edge/vert/face flags, the delta journal (begin/end/goto/cancel) and the geometry queries. Ported from
//! `modelcraft-v0.14.0/app/mesh.js`: the core construction and editing operations (addVertex, addFace, removeFaces,
//! replaceFaces, splitFans), attributes, flags, normals, triangulate (triangles/quads directly; the earcut path for
//! n-gons is open), bounds/info and the undo journals. The file JSON (toJSON/fromJSON/_bulk) and append/clone are open.

use std::collections::BTreeMap;

use crate::vec::P3;

pub const MESH_FORMAT: i32 = 1;
pub const FL_DEAD: u8 = 1;
pub const FL_SEL: u8 = 2;
pub const FL_HIDE: u8 = 4;
pub const FL_SHARP: u8 = 8;
pub const FL_SEAM: u8 = 16;
pub const FACE_CORNERS_LIMIT: usize = 100_000;
pub const ATTR_LIMIT: usize = 64;
pub const PAINT_LIMIT: usize = 4096;
pub const VERT_LIMIT: usize = 20_000_000;
pub const CORNER_LIMIT: usize = 120_000_000;
pub const FACE_LIMIT: usize = 40_000_000;

const C_P: u8 = 0;
const C_VHE: u8 = 1;
const C_VFL: u8 = 2;
const C_HV: u8 = 3;
const C_HNX: u8 = 4;
const C_HPV: u8 = 5;
const C_HTW: u8 = 6;
const C_HF: u8 = 7;
const C_HFL: u8 = 8;
const C_FHE: u8 = 9;
const C_FFL: u8 = 10;
const C_FMAT: u8 = 11;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Domain {
    Vertex,
    Corner,
    Face,
    Edge,
}
impl Domain {
    pub fn dom(self) -> u8 {
        match self {
            Domain::Vertex => 0,
            Domain::Corner => 1,
            Domain::Face => 2,
            Domain::Edge => 1,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttrType {
    F32,
    I32,
}

#[derive(Clone)]
pub struct Layer {
    pub name: String,
    pub domain: Domain,
    pub size: usize,
    pub ty: AttrType,
    pub data: Vec<f64>,
}

#[derive(Clone)]
enum OpKind {
    Paint(String),
    AttrAdd(Layer),
    AttrDel(Layer),
}
#[derive(Clone)]
struct Op {
    at: usize,
    kind: OpKind,
}
#[derive(Clone)]
struct Delta {
    c: Vec<u8>,
    i: Vec<usize>,
    o: Vec<f64>,
    w: Vec<f64>,
    ops: Vec<Op>,
    c0: [usize; 3],
    c1: [usize; 3],
    pos_only: bool,
}
#[derive(Clone)]
struct State {
    p: i64,
    d: Option<Delta>,
}
#[derive(Clone)]
struct Rec {
    c: Vec<u8>,
    i: Vec<usize>,
    o: Vec<f64>,
    w: Vec<f64>,
    ops: Vec<Op>,
    c0: [usize; 3],
}

#[derive(Clone)]
pub struct Mesh {
    pub nv: usize,
    pub nh: usize,
    pub nf: usize,
    cap: [usize; 3],
    p: Vec<f64>,
    v_he: Vec<i32>,
    v_fl: Vec<u8>,
    h_v: Vec<i32>,
    h_nx: Vec<i32>,
    h_pv: Vec<i32>,
    h_tw: Vec<i32>,
    h_f: Vec<i32>,
    h_fl: Vec<u8>,
    f_he: Vec<i32>,
    f_fl: Vec<u8>,
    f_mat: Vec<i32>,
    pub layers: Vec<Layer>,
    pub paints: Vec<String>,
    pub v: i64,
    pub topo: i64,
    pub live: i64,
    pub live_topo: i64,
    topo_edit: bool,
    states: BTreeMap<i64, State>,
    next: i64,
    rec: Option<Rec>,
    ring: Vec<i32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AttrInfo {
    pub name: String,
    pub domain: Domain,
    pub size: usize,
    pub ty: AttrType,
}

#[derive(Clone, Default)]
pub struct Bounds {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

#[derive(Clone, Debug, Default)]
pub struct MeshInfo {
    pub verts: usize,
    pub faces: usize,
    pub edges: usize,
    pub boundary: usize,
    pub loose: usize,
    pub closed: bool,
    pub area: f64,
    pub volume: Option<f64>,
    pub tris: usize,
}

pub struct Triangulated {
    pub tri: Vec<i32>,
    pub face: Vec<i32>,
    pub n: usize,
}

#[derive(Clone, Debug)]
pub enum CornerSource {
    One(i32),
    Blend(Vec<(i32, f64)>),
}
#[derive(Clone, Debug)]
pub struct AddFace {
    pub verts: Vec<i32>,
    pub mat: Option<i32>,
    pub from: Option<i32>,
    pub corners: Option<Vec<Option<CornerSource>>>,
}
impl AddFace {
    pub fn verts(v: Vec<i32>) -> AddFace {
        AddFace { verts: v, mat: None, from: None, corners: None }
    }
}
pub struct ReplaceOut {
    pub faces: Vec<i32>,
    pub split: Vec<i32>,
}

impl Default for Mesh {
    fn default() -> Self {
        Mesh::new()
    }
}

impl Mesh {
    pub fn new() -> Mesh {
        let mut states = BTreeMap::new();
        states.insert(0, State { p: -1, d: None });
        Mesh {
            nv: 0,
            nh: 0,
            nf: 0,
            cap: [0; 3],
            p: Vec::new(),
            v_he: Vec::new(),
            v_fl: Vec::new(),
            h_v: Vec::new(),
            h_nx: Vec::new(),
            h_pv: Vec::new(),
            h_tw: Vec::new(),
            h_f: Vec::new(),
            h_fl: Vec::new(),
            f_he: Vec::new(),
            f_fl: Vec::new(),
            f_mat: Vec::new(),
            layers: Vec::new(),
            paints: Vec::new(),
            v: 0,
            topo: 0,
            live: 0,
            live_topo: 0,
            topo_edit: false,
            states,
            next: 1,
            rec: None,
            ring: Vec::new(),
        }
    }
    fn col_get(&self, c: u8, i: usize) -> f64 {
        match c {
            C_P => self.p[i],
            C_VHE => self.v_he[i] as f64,
            C_VFL => self.v_fl[i] as f64,
            C_HV => self.h_v[i] as f64,
            C_HNX => self.h_nx[i] as f64,
            C_HPV => self.h_pv[i] as f64,
            C_HTW => self.h_tw[i] as f64,
            C_HF => self.h_f[i] as f64,
            C_HFL => self.h_fl[i] as f64,
            C_FHE => self.f_he[i] as f64,
            C_FFL => self.f_fl[i] as f64,
            C_FMAT => self.f_mat[i] as f64,
            _ => 0.0,
        }
    }
    fn col_set(&mut self, c: u8, i: usize, v: f64) {
        match c {
            C_P => self.p[i] = v,
            C_VHE => self.v_he[i] = v as i32,
            C_VFL => self.v_fl[i] = v as u8,
            C_HV => self.h_v[i] = v as i32,
            C_HNX => self.h_nx[i] = v as i32,
            C_HPV => self.h_pv[i] = v as i32,
            C_HTW => self.h_tw[i] = v as i32,
            C_HF => self.h_f[i] = v as i32,
            C_HFL => self.h_fl[i] = v as u8,
            C_FHE => self.f_he[i] = v as i32,
            C_FFL => self.f_fl[i] = v as u8,
            C_FMAT => self.f_mat[i] = v as i32,
            _ => {}
        }
    }
    fn reserve(&mut self, dom: u8, n: usize) {
        if self.cap[dom as usize] >= n {
            return;
        }
        let old = self.cap[dom as usize].max(16);
        let mut c = old;
        while c < n {
            c *= 2;
        }
        let cap = c;
        match dom {
            0 => {
                self.p.resize(cap * 3, 0.0);
                self.v_he.resize(cap, -1);
                self.v_fl.resize(cap, 0);
            }
            1 => {
                self.h_v.resize(cap, 0);
                self.h_nx.resize(cap, 0);
                self.h_pv.resize(cap, 0);
                self.h_tw.resize(cap, 0);
                self.h_f.resize(cap, 0);
                self.h_fl.resize(cap, 0);
            }
            _ => {
                self.f_he.resize(cap, 0);
                self.f_fl.resize(cap, 0);
                self.f_mat.resize(cap, 0);
            }
        }
        for l in self.layers.iter_mut() {
            if l.domain.dom() == dom {
                l.data.resize(cap * l.size, 0.0);
            }
        }
        self.cap[dom as usize] = cap;
    }
    fn w(&mut self, c: u8, i: usize, val: f64) {
        if c != C_P {
            self.topo_edit = true;
        }
        if self.rec.is_some() {
            let old = self.col_get(c, i);
            if let Some(r) = self.rec.as_mut() {
                r.c.push(c);
                r.i.push(i);
                r.o.push(old);
                r.w.push(val);
            }
        }
        self.col_set(c, i, val);
    }
    pub fn vert_dead(&self, v: i32) -> bool {
        self.v_fl.get(v as usize).is_some_and(|f| f & FL_DEAD != 0)
    }
    pub fn face_dead(&self, f: i32) -> bool {
        self.f_fl.get(f as usize).is_some_and(|f| f & FL_DEAD != 0)
    }
    pub fn he_dead(&self, h: i32) -> bool {
        self.h_fl.get(h as usize).is_some_and(|f| f & FL_DEAD != 0)
    }
    pub fn head(&self, h: i32) -> i32 {
        self.h_v[self.h_nx[h as usize] as usize]
    }
    pub fn edge_of(&self, h: i32) -> i32 {
        let t = self.h_tw[h as usize];
        if t >= 0 && t < h { t } else { h }
    }
    pub fn vertex_count(&self) -> usize {
        (0..self.nv).filter(|&i| !self.vert_dead(i as i32)).count()
    }
    pub fn face_count(&self) -> usize {
        (0..self.nf).filter(|&i| !self.face_dead(i as i32)).count()
    }
    pub fn corner_count(&self) -> usize {
        (0..self.nh).filter(|&i| !self.he_dead(i as i32)).count()
    }
    pub fn edge_count(&self) -> usize {
        (0..self.nh).filter(|&i| !self.he_dead(i as i32) && (self.h_tw[i] < 0 || self.h_tw[i] > i as i32)).count()
    }
    pub fn face_corners(&self, f: i32) -> Vec<i32> {
        let mut out = Vec::new();
        let h0 = self.f_he[f as usize];
        let mut h = h0;
        let mut guard = 0;
        loop {
            out.push(h);
            h = self.h_nx[h as usize];
            guard += 1;
            if h == h0 || guard >= FACE_CORNERS_LIMIT {
                break;
            }
        }
        out
    }
    pub fn face_size(&self, f: i32) -> usize {
        self.face_corners(f).len()
    }
    pub fn face_verts(&self, f: i32) -> Vec<i32> {
        self.face_corners(f).into_iter().map(|h| self.h_v[h as usize]).collect()
    }
    fn walk(&mut self, v: i32) -> Vec<i32> {
        let h0 = self.v_he[v as usize];
        if h0 < 0 {
            return Vec::new();
        }
        self.ring.clear();
        let mut h = h0;
        let mut n = 0usize;
        loop {
            self.ring.push(h);
            n += 1;
            let t = self.h_tw[h as usize];
            if t < 0 {
                break;
            }
            h = self.h_nx[t as usize];
            if h == h0 || n >= 1_000_000 {
                break;
            }
        }
        self.ring.clone()
    }
    pub fn outgoing(&mut self, v: i32) -> Vec<i32> {
        self.walk(v)
    }
    pub fn find_he(&mut self, a: i32, b: i32) -> i32 {
        for h in self.walk(a) {
            if self.head(h) == b {
                return h;
            }
        }
        -1
    }
    pub fn is_boundary_vert(&mut self, v: i32) -> bool {
        let ring = self.walk(v);
        !ring.is_empty() && self.h_tw[ring[ring.len() - 1] as usize] < 0
    }
    fn fix_v(&mut self, v: i32, hs: i32) {
        if hs < 0 {
            if self.v_he[v as usize] != -1 {
                self.w(C_VHE, v as usize, -1.0);
            }
            return;
        }
        let mut h = hs;
        let mut guard = 0;
        loop {
            let pv = self.h_pv[h as usize];
            let p = self.h_tw[pv as usize];
            if p < 0 || p == hs || guard > 1_000_000 {
                break;
            }
            guard += 1;
            h = p;
        }
        if self.v_he[v as usize] != h {
            self.w(C_VHE, v as usize, h as f64);
        }
    }
    fn zero_attrs(&mut self, dom: u8, el: usize) {
        for li in 0..self.layers.len() {
            if self.layers[li].domain.dom() != dom {
                continue;
            }
            let size = self.layers[li].size;
            for k in 0..size {
                let idx = el * size + k;
                let cur = self.layers[li].data.get(idx).copied().unwrap_or(0.0);
                if cur != 0.0 {
                    self.set_layer_raw(li, idx, 0.0, true);
                }
            }
        }
    }
    fn set_layer_raw(&mut self, li: usize, idx: usize, val: f64, journal: bool) {
        if journal {
            if let Some(r) = self.rec.as_mut() {
                r.c.push(0xFF);
                r.i.push((li << 32) | idx);
                r.o.push(self.layers[li].data.get(idx).copied().unwrap_or(0.0));
                r.w.push(val);
            }
        }
        if let Some(x) = self.layers[li].data.get_mut(idx) {
            *x = val;
        }
    }
    pub fn add_vertex(&mut self, x: f64, y: f64, z: f64) -> i32 {
        let v = self.nv;
        self.reserve(0, v + 1);
        self.nv = v + 1;
        self.w(C_P, v * 3, x);
        self.w(C_P, v * 3 + 1, y);
        self.w(C_P, v * 3 + 2, z);
        self.w(C_VHE, v, -1.0);
        self.w(C_VFL, v, 0.0);
        self.zero_attrs(0, v);
        v as i32
    }
    pub fn set_pos(&mut self, v: i32, x: f64, y: f64, z: f64) {
        let i = v as usize * 3;
        self.w(C_P, i, x);
        self.w(C_P, i + 1, y);
        self.w(C_P, i + 2, z);
    }
    pub fn pos(&self, v: i32) -> P3 {
        let i = v as usize * 3;
        [self.p[i], self.p[i + 1], self.p[i + 2]]
    }
    /// `addFace(vs, mat)`: throws (Err) 'bad' / 'nonmanifold' / 'limit'.
    pub fn add_face(&mut self, vs: &[i32], mat: i32) -> Result<i32, &'static str> {
        let n = vs.len();
        if !(3..=FACE_CORNERS_LIMIT).contains(&n) {
            return Err("bad");
        }
        for i in 0..n {
            let a = vs[i];
            if a < 0 || a as usize >= self.nv || self.vert_dead(a) {
                return Err("bad");
            }
            for j in i + 1..n {
                if vs[j] == a {
                    return Err("bad");
                }
            }
        }
        let mut twin = vec![-1i32; n];
        for i in 0..n {
            let a = vs[i];
            let b = vs[(i + 1) % n];
            if self.find_he(a, b) >= 0 {
                return Err("nonmanifold");
            }
            let g = self.find_he(b, a);
            if g >= 0 && self.h_tw[g as usize] >= 0 {
                return Err("nonmanifold");
            }
            twin[i] = g;
        }
        for i in 0..n {
            let a = vs[i];
            if self.v_he[a as usize] < 0 {
                continue;
            }
            if twin[i] < 0 && twin[(i + n - 1) % n] < 0 {
                return Err("nonmanifold");
            }
            if !self.is_boundary_vert(a) {
                return Err("nonmanifold");
            }
        }
        let f = self.nf;
        let h0 = self.nh;
        self.reserve(2, f + 1);
        self.reserve(1, h0 + n);
        self.nf = f + 1;
        self.nh = h0 + n;
        self.w(C_FHE, f, h0 as f64);
        self.w(C_FFL, f, 0.0);
        self.w(C_FMAT, f, mat as f64);
        self.zero_attrs(2, f);
        let mut edge_vals: Vec<(usize, Vec<f64>)> = Vec::new();
        for li in 0..self.layers.len() {
            if self.layers[li].domain == Domain::Edge {
                edge_vals.push((li, Vec::new()));
            }
        }
        for i in 0..n {
            let h = h0 + i;
            self.w(C_HV, h, vs[i] as f64);
            self.w(C_HNX, h, (h0 + (i + 1) % n) as f64);
            self.w(C_HPV, h, (h0 + (i + n - 1) % n) as f64);
            self.w(C_HF, h, f as f64);
            let g = twin[i];
            self.w(C_HTW, h, g as f64);
            let fl = if g >= 0 { self.h_fl[g as usize] & (FL_SHARP | FL_SEAM) } else { 0 };
            self.w(C_HFL, h, fl as f64);
            self.zero_attrs(1, h);
            if g >= 0 {
                self.w(C_HTW, g as usize, h as f64);
                for &(li, _) in &edge_vals {
                    let size = self.layers[li].size;
                    let gi = g as usize * size;
                    let hi = h * size;
                    let vals: Vec<f64> = (0..size).map(|k| self.layers[li].data[gi + k]).collect();
                    for (k, val) in vals.into_iter().enumerate() {
                        self.set_layer_raw(li, hi + k, val, true);
                    }
                }
            }
        }
        for i in 0..n {
            self.fix_v(vs[i], (h0 + i) as i32);
        }
        Ok(f as i32)
    }
    pub fn set_edge_flag(&mut self, h: i32, flag: u8, on: bool) {
        let t = self.h_tw[h as usize];
        let list = if t >= 0 { vec![h, t] } else { vec![h] };
        for x in list {
            let o = self.h_fl[x as usize];
            let n = if on { o | flag } else { o & !flag };
            if n != o {
                self.w(C_HFL, x as usize, n as f64);
            }
        }
    }
    pub fn edge_flag(&self, h: i32, flag: u8) -> bool {
        self.h_fl[h as usize] & flag != 0
    }
    pub fn set_face_flag(&mut self, f: i32, flag: u8, on: bool) {
        let o = self.f_fl[f as usize];
        let n = if on { o | flag } else { o & !flag };
        if n != o {
            self.w(C_FFL, f as usize, n as f64);
        }
    }
    pub fn set_vert_flag(&mut self, v: i32, flag: u8, on: bool) {
        let o = self.v_fl[v as usize];
        let n = if on { o | flag } else { o & !flag };
        if n != o {
            self.w(C_VFL, v as usize, n as f64);
        }
    }
    pub fn set_face_mat(&mut self, f: i32, i: i32) {
        if self.f_mat[f as usize] != i {
            self.w(C_FMAT, f as usize, i as f64);
        }
    }
    pub fn paint_index(&mut self, p: &str) -> Result<i32, &'static str> {
        if p.is_empty() {
            return Ok(-1);
        }
        if let Some(i) = self.paints.iter().position(|x| x == p) {
            return Ok(i as i32);
        }
        if self.paints.len() >= PAINT_LIMIT {
            return Err("limit");
        }
        let i = self.paints.len() as i32;
        self.paints.push(p.to_string());
        if let Some(r) = self.rec.as_mut() {
            let at = r.c.len();
            r.ops.push(Op { at, kind: OpKind::Paint(p.to_string()) });
        }
        Ok(i)
    }
    pub fn face_paint(&self, f: i32) -> Option<String> {
        let i = self.f_mat[f as usize];
        if i >= 0 { self.paints.get(i as usize).cloned() } else { None }
    }
    fn valid_attr_name(name: &str) -> bool {
        let mut chars = name.chars();
        match chars.next() {
            Some(c) if c.is_ascii_lowercase() => {}
            _ => return false,
        }
        name.len() <= 64 && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.' || c == ':' || c == '-')
    }
    pub fn add_attr(&mut self, name: &str, domain: Domain, size: usize, ty: AttrType, fill: f64) -> Result<AttrInfo, &'static str> {
        if !Self::valid_attr_name(name) || !(1..=16).contains(&size) {
            return Err("bad");
        }
        if self.layers.iter().any(|l| l.name == name) {
            return Err("exists");
        }
        if self.layers.len() >= ATTR_LIMIT {
            return Err("limit");
        }
        let dom = domain.dom();
        let mut data = vec![0.0; self.cap[dom as usize] * size];
        if fill != 0.0 {
            data.fill(fill);
        }
        let l = Layer { name: name.to_string(), domain, size, ty, data };
        self.layers.push(l.clone());
        if let Some(r) = self.rec.as_mut() {
            let at = r.c.len();
            r.ops.push(Op { at, kind: OpKind::AttrAdd(l) });
        }
        Ok(AttrInfo { name: name.to_string(), domain, size, ty })
    }
    pub fn remove_attr(&mut self, name: &str) -> bool {
        let Some(pos) = self.layers.iter().position(|l| l.name == name) else { return false };
        let l = self.layers.remove(pos);
        if let Some(r) = self.rec.as_mut() {
            let at = r.c.len();
            r.ops.push(Op { at, kind: OpKind::AttrDel(l) });
        }
        true
    }
    pub fn has_attr(&self, name: &str) -> bool {
        self.layers.iter().any(|l| l.name == name)
    }
    pub fn attr_info(&self, name: &str) -> Option<AttrInfo> {
        self.layers.iter().find(|l| l.name == name).map(|l| AttrInfo { name: l.name.clone(), domain: l.domain, size: l.size, ty: l.ty })
    }
    pub fn attr_names(&self) -> Vec<String> {
        self.layers.iter().map(|l| l.name.clone()).collect()
    }
    pub fn attr_array(&self, name: &str) -> Option<&[f64]> {
        self.layers.iter().find(|l| l.name == name).map(|l| l.data.as_slice())
    }
    pub fn get_attr(&self, name: &str, el: usize) -> Option<Vec<f64>> {
        let l = self.layers.iter().find(|l| l.name == name)?;
        Some((0..l.size).map(|k| l.data[el * l.size + k]).collect())
    }
    pub fn set_attr(&mut self, name: &str, el: i32, values: &[f64]) -> Result<(), &'static str> {
        let li = self.layers.iter().position(|l| l.name == name).ok_or("missing")?;
        let (size, domain) = (self.layers[li].size, self.layers[li].domain);
        let put = |m: &mut Mesh, x: usize| {
            for k in 0..size {
                let val = values.get(k).copied().unwrap_or(0.0);
                let idx = x * size + k;
                if m.layers[li].data[idx] != val {
                    m.set_layer_raw(li, idx, val, true);
                }
            }
        };
        put(self, el as usize);
        if domain == Domain::Edge {
            let t = self.h_tw[el as usize];
            if t >= 0 {
                put(self, t as usize);
            }
        }
        Ok(())
    }
    pub fn uv(&self, c: i32) -> Option<[f64; 2]> {
        let a = self.attr_array("uv")?;
        Some([a[c as usize * 2], a[c as usize * 2 + 1]])
    }
    pub fn set_uv(&mut self, c: i32, u: f64, v: f64) -> Result<(), &'static str> {
        if !self.has_attr("uv") {
            self.add_attr("uv", Domain::Corner, 2, AttrType::F32, 0.0)?;
        }
        self.set_attr("uv", c, &[u, v])
    }
    pub fn face_normal_raw(&self, f: i32) -> P3 {
        let mut x = 0.0;
        let mut y = 0.0;
        let mut z = 0.0;
        for h in self.face_corners(f) {
            let a = self.h_v[h as usize] as usize * 3;
            let b = self.h_v[self.h_nx[h as usize] as usize] as usize * 3;
            x += (self.p[a + 1] - self.p[b + 1]) * (self.p[a + 2] + self.p[b + 2]);
            y += (self.p[a + 2] - self.p[b + 2]) * (self.p[a] + self.p[b]);
            z += (self.p[a] - self.p[b]) * (self.p[a + 1] + self.p[b + 1]);
        }
        [x, y, z]
    }
    pub fn face_normal(&self, f: i32) -> P3 {
        let n = self.face_normal_raw(f);
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if l > 0.0 { [n[0] / l, n[1] / l, n[2] / l] } else { n }
    }
    pub fn face_area(&self, f: i32) -> f64 {
        let n = self.face_normal_raw(f);
        (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() / 2.0
    }
    pub fn face_center(&self, f: i32) -> P3 {
        let mut x = 0.0;
        let mut y = 0.0;
        let mut z = 0.0;
        let mut n = 0;
        for h in self.face_corners(f) {
            let a = self.h_v[h as usize] as usize * 3;
            x += self.p[a];
            y += self.p[a + 1];
            z += self.p[a + 2];
            n += 1;
        }
        let n = n.max(1) as f64;
        [x / n, y / n, z / n]
    }
    pub fn face_planar(&self, f: i32, tol: f64) -> bool {
        let n = self.face_normal(f);
        let c = self.face_center(f);
        for h in self.face_corners(f) {
            let a = self.h_v[h as usize] as usize * 3;
            if ((self.p[a] - c[0]) * n[0] + (self.p[a + 1] - c[1]) * n[1] + (self.p[a + 2] - c[2]) * n[2]).abs() > tol {
                return false;
            }
        }
        true
    }
    /// `triangulate({hidden})`: triangles and quads directly, bigger faces by a fan (the earcut path of the JS is open).
    pub fn triangulate(&self, hidden: bool) -> Triangulated {
        let mut tri = Vec::new();
        let mut face = Vec::new();
        let mut k = 0usize;
        for f in 0..self.nf {
            let fl = self.f_fl[f];
            if fl & FL_DEAD != 0 || (!hidden && fl & FL_HIDE != 0) {
                continue;
            }
            let cs = self.face_corners(f as i32);
            let normal = self.face_normal_raw(f as i32);
            let up = |a: i32, b: i32, c: i32| -> bool {
                let (a, b, c) = (self.h_v[a as usize] as usize * 3, self.h_v[b as usize] as usize * 3, self.h_v[c as usize] as usize * 3);
                let (ux, uy, uz) = (self.p[b] - self.p[a], self.p[b + 1] - self.p[a + 1], self.p[b + 2] - self.p[a + 2]);
                let (vx, vy, vz) = (self.p[c] - self.p[a], self.p[c + 1] - self.p[a + 1], self.p[c + 2] - self.p[a + 2]);
                (uy * vz - uz * vy) * normal[0] + (uz * vx - ux * vz) * normal[1] + (ux * vy - uy * vx) * normal[2] > 0.0
            };
            let mut put = |a: i32, b: i32, c: i32| {
                tri.push(a);
                tri.push(b);
                tri.push(c);
                face.push(f as i32);
                k += 1;
            };
            if cs.len() == 3 {
                put(cs[0], cs[1], cs[2]);
            } else if cs.len() == 4 {
                let (h0, h1, h2, h3) = (cs[0], cs[1], cs[2], cs[3]);
                if up(h0, h1, h2) && up(h0, h2, h3) {
                    put(h0, h1, h2);
                    put(h0, h2, h3);
                } else if up(h1, h2, h3) && up(h1, h3, h0) {
                    put(h1, h2, h3);
                    put(h1, h3, h0);
                } else {
                    for i in 1..cs.len() - 1 {
                        if up(cs[0], cs[i], cs[i + 1]) {
                            put(cs[0], cs[i], cs[i + 1]);
                        } else {
                            put(cs[0], cs[i + 1], cs[i]);
                        }
                    }
                }
            } else {
                for i in 1..cs.len() - 1 {
                    if up(cs[0], cs[i], cs[i + 1]) {
                        put(cs[0], cs[i], cs[i + 1]);
                    } else {
                        put(cs[0], cs[i + 1], cs[i]);
                    }
                }
            }
        }
        let n = k;
        Triangulated { tri, face, n }
    }
    /// `cornerNormals({flat})`.
    pub fn corner_normals(&self, flat: bool) -> Vec<f32> {
        let mut out = vec![0.0_f32; self.nh * 3];
        let custom = self.layers.iter().find(|l| l.name == "normal" && l.domain == Domain::Corner && l.size == 3);
        let mut fnrm = vec![0.0_f64; self.nf * 3];
        for f in 0..self.nf {
            if self.face_dead(f as i32) {
                continue;
            }
            let n = self.face_normal_raw(f as i32);
            fnrm[f * 3] = n[0];
            fnrm[f * 3 + 1] = n[1];
            fnrm[f * 3 + 2] = n[2];
        }
        if let Some(l) = custom {
            for h in 0..self.nh {
                if self.he_dead(h as i32) {
                    continue;
                }
                for k in 0..3 {
                    out[h * 3 + k] = l.data[h * 3 + k] as f32;
                }
            }
            return out;
        }
        let unit = |out: &mut Vec<f32>, o: usize, x: f64, y: f64, z: f64| {
            let l = (x * x + y * y + z * z).sqrt();
            let l = if l == 0.0 { 1.0 } else { l };
            out[o] = (x / l) as f32;
            out[o + 1] = (y / l) as f32;
            out[o + 2] = (z / l) as f32;
        };
        if flat {
            for h in 0..self.nh {
                if self.he_dead(h as i32) {
                    continue;
                }
                let f = self.h_f[h] as usize * 3;
                unit(&mut out, h * 3, fnrm[f], fnrm[f + 1], fnrm[f + 2]);
            }
            return out;
        }
        let mut mesh = self.clone();
        for v in 0..self.nv {
            if self.vert_dead(v as i32) {
                continue;
            }
            let ring = mesh.walk(v as i32);
            let n = ring.len();
            if n == 0 {
                continue;
            }
            let closed = self.h_tw[ring[n - 1] as usize] >= 0;
            let mut s = 0usize;
            if closed {
                for i in 0..n {
                    if self.h_fl[ring[i] as usize] & FL_SHARP != 0 {
                        s = (i + 1) % n;
                        break;
                    }
                }
            }
            let mut i0 = 0usize;
            while i0 < n {
                let (mut x, mut y, mut z) = (0.0, 0.0, 0.0);
                let mut i1 = i0;
                loop {
                    let h = ring[(s + i1) % n];
                    let f = self.h_f[h as usize] as usize * 3;
                    x += fnrm[f];
                    y += fnrm[f + 1];
                    z += fnrm[f + 2];
                    i1 += 1;
                    if i1 >= n || self.h_fl[h as usize] & FL_SHARP != 0 {
                        break;
                    }
                }
                for i in i0..i1 {
                    let h = ring[(s + i) % n] as usize;
                    unit(&mut out, h * 3, x, y, z);
                }
                i0 = i1;
            }
        }
        out
    }
    pub fn bounds(&self) -> Option<Bounds> {
        let mut bb: Option<Bounds> = None;
        for v in 0..self.nv {
            if self.vert_dead(v as i32) {
                continue;
            }
            let q = self.pos(v as i32);
            match bb.as_mut() {
                None => bb = Some(Bounds { min: q, max: q }),
                Some(b) => {
                    for k in 0..3 {
                        b.min[k] = b.min[k].min(q[k]);
                        b.max[k] = b.max[k].max(q[k]);
                    }
                }
            }
        }
        bb
    }
    pub fn info(&self) -> MeshInfo {
        let boundary = (0..self.nh).filter(|&h| !self.he_dead(h as i32) && self.h_tw[h] < 0).count();
        let loose = (0..self.nv).filter(|&v| !self.vert_dead(v as i32) && self.v_he[v] < 0).count();
        let t = self.triangulate(true);
        let mut area = 0.0_f64;
        let mut vol = 0.0_f64;
        for i in 0..t.n {
            let a = self.h_v[t.tri[i * 3] as usize] as usize * 3;
            let b = self.h_v[t.tri[i * 3 + 1] as usize] as usize * 3;
            let c = self.h_v[t.tri[i * 3 + 2] as usize] as usize * 3;
            let (ux, uy, uz) = (self.p[b] - self.p[a], self.p[b + 1] - self.p[a + 1], self.p[b + 2] - self.p[a + 2]);
            let (vx, vy, vz) = (self.p[c] - self.p[a], self.p[c + 1] - self.p[a + 1], self.p[c + 2] - self.p[a + 2]);
            area += ((uy * vz - uz * vy).powi(2) + (uz * vx - ux * vz).powi(2) + (ux * vy - uy * vx).powi(2)).sqrt() / 2.0;
            vol += (self.p[a] * (self.p[b + 1] * self.p[c + 2] - self.p[b + 2] * self.p[c + 1])
                - self.p[a + 1] * (self.p[b] * self.p[c + 2] - self.p[b + 2] * self.p[c])
                + self.p[a + 2] * (self.p[b] * self.p[c + 1] - self.p[b + 1] * self.p[c]))
                / 6.0;
        }
        let faces = self.face_count();
        let closed = faces > 0 && boundary == 0;
        MeshInfo {
            verts: self.vertex_count(),
            faces,
            edges: self.edge_count(),
            boundary,
            loose,
            closed,
            area,
            volume: if closed { Some(vol) } else { None },
            tris: t.n,
        }
    }
}

impl Mesh {
    fn split_fans(&mut self, v: i32, hs: &[i32]) -> Vec<i32> {
        let mut todo: std::collections::BTreeSet<i32> = hs.iter().copied().collect();
        let mut made = Vec::new();
        let mut first = true;
        while let Some(&s) = todo.iter().next() {
            let mut h = s;
            let mut guard = 0;
            loop {
                let p = self.h_tw[self.h_pv[h as usize] as usize];
                if p < 0 || p == s || guard > 1_000_000 {
                    break;
                }
                guard += 1;
                h = p;
            }
            let mut fan = Vec::new();
            let mut g = h;
            loop {
                fan.push(g);
                todo.remove(&g);
                let t = self.h_tw[g as usize];
                if t < 0 {
                    break;
                }
                g = self.h_nx[t as usize];
                if g == h || fan.len() >= 1_000_000 {
                    break;
                }
            }
            if first {
                first = false;
                if self.v_he[v as usize] != h {
                    self.w(C_VHE, v as usize, h as f64);
                }
                continue;
            }
            let q = self.pos(v);
            let u = self.add_vertex(q[0], q[1], q[2]);
            for li in 0..self.layers.len() {
                if self.layers[li].domain == Domain::Vertex {
                    let size = self.layers[li].size;
                    for k in 0..size {
                        let val = self.layers[li].data[v as usize * size + k];
                        self.set_layer_raw(li, u as usize * size + k, val, true);
                    }
                }
            }
            for x in fan {
                self.w(C_HV, x as usize, u as f64);
            }
            self.w(C_VHE, u as usize, h as f64);
            made.push(u);
        }
        made
    }
    /// `removeFaces(fs, {keepLoose})`: unlink the faces; vertices left with no face die unless keepLoose; split fans.
    pub fn remove_faces(&mut self, fs: &[i32], keep_loose: bool) -> Vec<i32> {
        let mut verts: Vec<i32> = Vec::new();
        let mut seen: std::collections::HashSet<i32> = std::collections::HashSet::new();
        let mut rings: std::collections::HashMap<i32, Vec<i32>> = std::collections::HashMap::new();
        for &f in fs {
            if self.face_dead(f) {
                continue;
            }
            for v in self.face_verts(f) {
                if seen.insert(v) {
                    verts.push(v);
                    rings.insert(v, self.outgoing(v));
                }
            }
        }
        let mut gone: std::collections::HashSet<i32> = std::collections::HashSet::new();
        for &f in fs {
            if self.face_dead(f) || gone.contains(&f) {
                continue;
            }
            gone.insert(f);
            for h in self.face_corners(f) {
                let t = self.h_tw[h as usize];
                if t >= 0 {
                    self.w(C_HTW, t as usize, -1.0);
                }
                self.w(C_HTW, h as usize, -1.0);
                let fl = self.h_fl[h as usize] | FL_DEAD;
                self.w(C_HFL, h as usize, fl as f64);
            }
            let fl = self.f_fl[f as usize] | FL_DEAD;
            self.w(C_FFL, f as usize, fl as f64);
        }
        let mut made = Vec::new();
        for v in verts {
            let ring = rings.get(&v).cloned().unwrap_or_default();
            let left: Vec<i32> = ring.into_iter().filter(|h| !self.he_dead(*h)).collect();
            if left.is_empty() {
                if self.v_he[v as usize] != -1 {
                    self.w(C_VHE, v as usize, -1.0);
                }
                if !keep_loose && self.v_fl[v as usize] & FL_DEAD == 0 {
                    let fl = self.v_fl[v as usize] | FL_DEAD;
                    self.w(C_VFL, v as usize, fl as f64);
                }
                continue;
            }
            made.extend(self.split_fans(v, &left));
        }
        made
    }
    fn ekey2(a: i32, b: i32) -> (i32, i32) {
        if a < b { (a, b) } else { (b, a) }
    }
    fn blend_layer(&self, li: usize, src: &Option<CornerSource>) -> Vec<f64> {
        let l = &self.layers[li];
        let mut out = vec![0.0; l.size];
        match src {
            None => {}
            Some(CornerSource::One(c)) => {
                for k in 0..l.size {
                    out[k] = l.data[*c as usize * l.size + k];
                }
            }
            Some(CornerSource::Blend(list)) => {
                for (c, w) in list {
                    for k in 0..l.size {
                        out[k] += l.data[*c as usize * l.size + k] * w;
                    }
                }
            }
        }
        out
    }
    /// `replaceFaces(remove, add, {keepLoose})`: the one general topology change (remove then add, pairing openings,
    /// copying layers/flags), returning the new faces and any split vertices.
    pub fn replace_faces(&mut self, remove: &[i32], add: &[AddFace], keep_loose: bool) -> Result<ReplaceOut, &'static str> {
        let mut touched: Vec<i32> = Vec::new();
        let mut tseen: std::collections::HashSet<i32> = std::collections::HashSet::new();
        let mut rings: std::collections::HashMap<i32, Vec<i32>> = std::collections::HashMap::new();
        {
            let mut me = self.clone();
            let want = |m: &mut Mesh,
                        v: i32,
                        shared: &mut Vec<i32>,
                        sseen: &mut std::collections::HashSet<i32>,
                        rr: &mut std::collections::HashMap<i32, Vec<i32>>| {
                if sseen.insert(v) {
                    shared.push(v);
                    rr.insert(v, m.outgoing(v));
                }
            };
            for &f in remove {
                if !self.face_dead(f) {
                    for v in self.face_verts(f) {
                        want(&mut me, v, &mut touched, &mut tseen, &mut rings);
                    }
                }
            }
            for a in add {
                for &v in &a.verts {
                    if v < 0 || v as usize >= self.nv || self.vert_dead(v) {
                        return Err("bad");
                    }
                    want(&mut me, v, &mut touched, &mut tseen, &mut rings);
                }
            }
        }
        let corner_layers: Vec<usize> = (0..self.layers.len()).filter(|&i| self.layers[i].domain == Domain::Corner).collect();
        let edge_layers: Vec<usize> = (0..self.layers.len()).filter(|&i| self.layers[i].domain == Domain::Edge).collect();
        let face_layers: Vec<usize> = (0..self.layers.len()).filter(|&i| self.layers[i].domain == Domain::Face).collect();
        let corner_vals: Vec<Option<Vec<Vec<Vec<f64>>>>> = add
            .iter()
            .map(|a| {
                a.corners
                    .as_ref()
                    .map(|cs| cs.iter().map(|src| corner_layers.iter().map(|&li| self.blend_layer(li, src)).collect()).collect())
            })
            .collect();
        let face_vals: Vec<Option<(u8, Vec<Vec<f64>>)>> = add
            .iter()
            .map(|a| {
                a.from.and_then(|fid| {
                    if fid < 0 || fid as usize >= self.nf {
                        return None;
                    }
                    let fl = self.f_fl[fid as usize] & FL_HIDE;
                    let vals = face_layers
                        .iter()
                        .map(|&li| {
                            let l = &self.layers[li];
                            (0..l.size).map(|k| l.data[fid as usize * l.size + k]).collect()
                        })
                        .collect();
                    Some((fl, vals))
                })
            })
            .collect();
        let mut edge_info: std::collections::HashMap<(i32, i32), (u8, Vec<Vec<f64>>)> = std::collections::HashMap::new();
        for &v in &touched {
            if let Some(ring) = rings.get(&v) {
                for &h in ring {
                    let k = Self::ekey2(self.h_v[h as usize], self.head(h));
                    if !edge_info.contains_key(&k) {
                        let fl = self.h_fl[h as usize] & (FL_SHARP | FL_SEAM);
                        let vals: Vec<Vec<f64>> = edge_layers
                            .iter()
                            .map(|&li| {
                                let l = &self.layers[li];
                                (0..l.size).map(|q| l.data[h as usize * l.size + q]).collect()
                            })
                            .collect();
                        edge_info.insert(k, (fl, vals));
                    }
                }
            }
        }
        // remove: unlink, mark dead (vertices stay for now)
        let mut gone: std::collections::HashSet<i32> = std::collections::HashSet::new();
        for &f in remove {
            if self.face_dead(f) || gone.contains(&f) {
                continue;
            }
            gone.insert(f);
            for h in self.face_corners(f) {
                let t = self.h_tw[h as usize];
                if t >= 0 {
                    self.w(C_HTW, t as usize, -1.0);
                }
                self.w(C_HTW, h as usize, -1.0);
                let fl = self.h_fl[h as usize] | FL_DEAD;
                self.w(C_HFL, h as usize, fl as f64);
            }
            let fl = self.f_fl[f as usize] | FL_DEAD;
            self.w(C_FFL, f as usize, fl as f64);
        }
        // open half-edges by directed key
        let mut open: std::collections::HashMap<(i32, i32), i32> = std::collections::HashMap::new();
        for &v in &touched {
            if let Some(ring) = rings.get(&v) {
                for &h in ring {
                    if self.he_dead(h) || self.h_tw[h as usize] >= 0 {
                        continue;
                    }
                    open.insert((self.h_v[h as usize], self.head(h)), h);
                    let p = self.h_pv[h as usize];
                    if !self.he_dead(p) && self.h_tw[p as usize] < 0 {
                        open.insert((self.h_v[p as usize], self.head(p)), p);
                    }
                }
            }
        }
        let mut made_f: Vec<i32> = Vec::new();
        let mut new_he: Vec<i32> = Vec::new();
        for (ai, a) in add.iter().enumerate() {
            let n = a.verts.len();
            let mut uniq: std::collections::HashSet<i32> = std::collections::HashSet::new();
            if n < 3 || !a.verts.iter().all(|v| uniq.insert(*v)) {
                return Err("bad");
            }
            let f = self.nf;
            let h0 = self.nh;
            self.reserve(2, f + 1);
            self.reserve(1, h0 + n);
            self.nf = f + 1;
            self.nh = h0 + n;
            self.w(C_FHE, f, h0 as f64);
            let fl = face_vals.get(ai).and_then(|x| x.as_ref()).map(|x| x.0).unwrap_or(0);
            self.w(C_FFL, f, fl as f64);
            self.w(C_FMAT, f, a.mat.unwrap_or(-1) as f64);
            self.zero_attrs(2, f);
            if let Some(Some((_, vals))) = face_vals.get(ai) {
                for (li, &lidx) in face_layers.iter().enumerate() {
                    let size = self.layers[lidx].size;
                    for k in 0..size {
                        self.set_layer_raw(lidx, f * size + k, vals[li][k], true);
                    }
                }
            }
            for i in 0..n {
                let h = h0 + i;
                self.w(C_HV, h, a.verts[i] as f64);
                self.w(C_HNX, h, (h0 + (i + 1) % n) as f64);
                self.w(C_HPV, h, (h0 + (i + n - 1) % n) as f64);
                self.w(C_HF, h, f as f64);
                self.w(C_HTW, h, -1.0);
                self.w(C_HFL, h, 0.0);
                self.zero_attrs(1, h);
                if let Some(Some(cs)) = corner_vals.get(ai) {
                    for (li, &lidx) in corner_layers.iter().enumerate() {
                        let size = self.layers[lidx].size;
                        for k in 0..size {
                            self.set_layer_raw(lidx, h * size + k, cs[i][li][k], true);
                        }
                    }
                }
                new_he.push(h as i32);
            }
            made_f.push(f as i32);
        }
        for &h in &new_he {
            let a = self.h_v[h as usize];
            let b = self.head(h);
            if open.contains_key(&(a, b)) {
                return Err("nonmanifold");
            }
            open.insert((a, b), h);
        }
        for &h in &new_he {
            if self.h_tw[h as usize] >= 0 {
                continue;
            }
            let a = self.h_v[h as usize];
            let b = self.head(h);
            let g = match open.get(&(b, a)).copied() {
                None => continue,
                Some(g) if g == h => continue,
                Some(g) => g,
            };
            if self.h_tw[g as usize] >= 0 {
                return Err("nonmanifold");
            }
            self.w(C_HTW, h as usize, g as f64);
            self.w(C_HTW, g as usize, h as f64);
            open.remove(&(b, a));
            open.remove(&(a, b));
        }
        let is_new: std::collections::HashSet<i32> = new_he.iter().copied().collect();
        for &h in &new_he {
            let t = self.h_tw[h as usize];
            let info = edge_info.get(&Self::ekey2(self.h_v[h as usize], self.head(h))).cloned();
            let fl = if t >= 0 && !is_new.contains(&t) {
                self.h_fl[t as usize] & (FL_SHARP | FL_SEAM)
            } else {
                info.as_ref().map(|i| i.0).unwrap_or(0)
            };
            if fl != 0 {
                let cur = self.h_fl[h as usize] | fl;
                self.w(C_HFL, h as usize, cur as f64);
            }
            for (li, &lidx) in edge_layers.iter().enumerate() {
                let src: Option<Vec<f64>> = if t >= 0 && !is_new.contains(&t) {
                    let size = self.layers[lidx].size;
                    Some((0..size).map(|q| self.layers[lidx].data[t as usize * size + q]).collect())
                } else {
                    info.as_ref().map(|i| i.1[li].clone())
                };
                if let Some(src) = src {
                    let size = self.layers[lidx].size;
                    for k in 0..size {
                        if src[k] != 0.0 {
                            self.set_layer_raw(lidx, h as usize * size + k, src[k], true);
                        }
                    }
                }
            }
        }
        let mut out_of: std::collections::HashMap<i32, Vec<i32>> = std::collections::HashMap::new();
        for &v in &touched {
            if let Some(ring) = rings.get(&v) {
                for &h in ring {
                    if !self.he_dead(h) && self.h_v[h as usize] == v {
                        out_of.entry(v).or_default().push(h);
                    }
                }
            }
        }
        for &h in &new_he {
            out_of.entry(self.h_v[h as usize]).or_default().push(h);
        }
        let mut split: Vec<i32> = Vec::new();
        for &v in &touched {
            let hs = out_of.get(&v).cloned().unwrap_or_default();
            if hs.is_empty() {
                if self.v_he[v as usize] != -1 {
                    self.w(C_VHE, v as usize, -1.0);
                }
                if !keep_loose && self.v_fl[v as usize] & FL_DEAD == 0 {
                    let fl = self.v_fl[v as usize] | FL_DEAD;
                    self.w(C_VFL, v as usize, fl as f64);
                }
                continue;
            }
            split.extend(self.split_fans(v, &hs));
        }
        Ok(ReplaceOut { faces: made_f, split })
    }
    // ---- states (delta undo) ----
    pub fn recording(&self) -> bool {
        self.rec.is_some()
    }
    pub fn begin(&mut self) -> Result<(), &'static str> {
        if self.rec.is_some() {
            return Err("busy");
        }
        self.rec =
            Some(Rec { c: Vec::new(), i: Vec::new(), o: Vec::new(), w: Vec::new(), ops: Vec::new(), c0: [self.nv, self.nh, self.nf] });
        self.topo_edit = false;
        Ok(())
    }
    pub fn end(&mut self) -> bool {
        let Some(r) = self.rec.take() else { return false };
        let c1 = [self.nv, self.nh, self.nf];
        if r.c.is_empty() && r.ops.is_empty() && r.c0 == c1 {
            return false;
        }
        let pos_only = !self.topo_edit && r.ops.is_empty() && r.c0 == c1;
        if !pos_only {
            self.topo += 1;
        }
        let s = self.next;
        self.next += 1;
        let d = Delta { c: r.c, i: r.i, o: r.o, w: r.w, ops: r.ops, c0: r.c0, c1, pos_only };
        self.states.insert(s, State { p: self.v, d: Some(d) });
        self.v = s;
        true
    }
    pub fn cancel(&mut self) {
        let Some(r) = self.rec.take() else { return };
        let c1 = [self.nv, self.nh, self.nf];
        let pos_only = !self.topo_edit && r.ops.is_empty() && r.c0 == c1;
        let d = Delta { c: r.c, i: r.i, o: r.o, w: r.w, ops: r.ops, c0: r.c0, c1, pos_only };
        self.back(&d);
        if !pos_only {
            self.topo += 1;
        }
    }
    fn back(&mut self, d: &Delta) {
        let mut oi = d.ops.len() as i64 - 1;
        for k in (0..d.c.len()).rev() {
            while oi >= 0 && d.ops[oi as usize].at > k {
                self.undo_op(&d.ops[oi as usize].kind);
                oi -= 1;
            }
            if d.c[k] == 0xFF {
                let li = d.i[k] >> 32;
                let idx = d.i[k] & 0xFFFF_FFFF;
                if let Some(l) = self.layers.get_mut(li) {
                    l.data[idx] = d.o[k];
                }
            } else {
                self.col_set(d.c[k], d.i[k], d.o[k]);
            }
        }
        while oi >= 0 {
            self.undo_op(&d.ops[oi as usize].kind);
            oi -= 1;
        }
        self.nv = d.c0[0];
        self.nh = d.c0[1];
        self.nf = d.c0[2];
    }
    fn fwd(&mut self, d: &Delta) {
        self.reserve(0, d.c1[0]);
        self.reserve(1, d.c1[1]);
        self.reserve(2, d.c1[2]);
        let mut oi = 0usize;
        for k in 0..d.c.len() {
            while oi < d.ops.len() && d.ops[oi].at <= k {
                self.do_op(&d.ops[oi].kind);
                oi += 1;
            }
            if d.c[k] == 0xFF {
                let li = d.i[k] >> 32;
                let idx = d.i[k] & 0xFFFF_FFFF;
                if let Some(l) = self.layers.get_mut(li) {
                    l.data[idx] = d.w[k];
                }
            } else {
                self.col_set(d.c[k], d.i[k], d.w[k]);
            }
        }
        while oi < d.ops.len() {
            self.do_op(&d.ops[oi].kind);
            oi += 1;
        }
        self.nv = d.c1[0];
        self.nh = d.c1[1];
        self.nf = d.c1[2];
    }
    fn undo_op(&mut self, k: &OpKind) {
        match k {
            OpKind::Paint(_) => {
                self.paints.pop();
            }
            OpKind::AttrAdd(l) => {
                if let Some(pos) = self.layers.iter().position(|x| x.name == l.name) {
                    self.layers.remove(pos);
                }
            }
            OpKind::AttrDel(l) => {
                self.layers.push(l.clone());
            }
        }
    }
    fn do_op(&mut self, k: &OpKind) {
        match k {
            OpKind::Paint(v) => self.paints.push(v.clone()),
            OpKind::AttrAdd(l) => {
                let mut l2 = l.clone();
                let dom = l.domain.dom() as usize;
                l2.data.resize(self.cap[dom] * l.size, 0.0);
                self.layers.push(l2);
            }
            OpKind::AttrDel(l) => {
                if let Some(pos) = self.layers.iter().position(|x| x.name == l.name) {
                    self.layers.remove(pos);
                }
            }
        }
    }
    pub fn has_state(&self, s: i64) -> bool {
        self.states.contains_key(&s)
    }
    pub fn goto(&mut self, s: i64) -> Result<(), &'static str> {
        if s == self.v {
            return Ok(());
        }
        if self.rec.is_some() {
            return Err("busy");
        }
        if !self.states.contains_key(&s) {
            return Err("gone");
        }
        let mut up: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
        let mut x = self.v;
        let mut i = 0;
        while x >= 0 {
            up.insert(x, i);
            i += 1;
            let p = self.states.get(&x).map(|st| st.p).unwrap_or(-1);
            x = p;
        }
        let mut down: Vec<i64> = Vec::new();
        let mut x = s;
        while !up.contains_key(&x) {
            down.push(x);
            let Some(st) = self.states.get(&x) else { return Err("gone") };
            x = st.p;
            if x < 0 {
                return Err("gone");
            }
        }
        let mut pos_only = true;
        let mut y = self.v;
        while y != x {
            let Some(st) = self.states.get(&y).cloned() else { break };
            let Some(d) = st.d else { break };
            if !d.pos_only {
                pos_only = false;
            }
            self.back(&d);
            y = st.p;
        }
        for &yy in down.iter().rev() {
            if let Some(st) = self.states.get(&yy).cloned() {
                if let Some(d) = st.d {
                    if !d.pos_only {
                        pos_only = false;
                    }
                    self.fwd(&d);
                }
            }
        }
        if !pos_only {
            self.topo += 1;
        }
        self.v = s;
        Ok(())
    }
    pub fn state_count(&self) -> usize {
        self.states.len()
    }
    pub fn journal_bytes(&self) -> usize {
        self.states.values().filter_map(|s| s.d.as_ref()).map(|d| d.c.len() * 28 + 64).sum()
    }
    pub fn gc(&mut self, keep: &[i64]) {
        let mut k: std::collections::HashSet<i64> = keep.iter().copied().filter(|s| self.states.contains_key(s)).collect();
        k.insert(self.v);
        let mut live: std::collections::HashSet<i64> = std::collections::HashSet::new();
        for &s in &k {
            let mut x = s;
            while x >= 0 && live.insert(x) {
                x = self.states.get(&x).map(|st| st.p).unwrap_or(-1);
            }
        }
        let keys: Vec<i64> = self.states.keys().copied().collect();
        for s in keys {
            if !live.contains(&s) {
                self.states.remove(&s);
            }
        }
        loop {
            let root: i64 = self.states.iter().find(|(_, st)| st.p < 0).map(|(s, _)| *s).unwrap_or(-1);
            if root < 0 || k.contains(&root) {
                break;
            }
            let kids = self.states.values().filter(|st| st.p == root).count();
            if kids != 1 {
                break;
            }
            let child = self.states.iter().find(|(_, st)| st.p == root).map(|(s, _)| *s).unwrap_or(-1);
            self.states.remove(&root);
            if let Some(st) = self.states.get_mut(&child) {
                st.p = -1;
                st.d = None;
            }
        }
    }
}
