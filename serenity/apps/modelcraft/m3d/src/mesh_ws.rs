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

impl std::fmt::Debug for Mesh {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Mesh").field("nv", &self.nv).field("nh", &self.nh).field("nf", &self.nf).field("v", &self.v).finish()
    }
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
    pub fn face_flag(&self, f: i32, flag: u8) -> bool {
        self.f_fl.get(f as usize).is_some_and(|f| f & flag != 0)
    }
    pub fn vert_flag(&self, v: i32, flag: u8) -> bool {
        self.v_fl.get(v as usize).is_some_and(|f| f & flag != 0)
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
    /// The vertex the half-edge ends at (JS `head(h)`).
    pub fn half_edge_next_v(&self, h: i32) -> i32 {
        self.head(h)
    }
    pub fn half_edge_vertex(&self, h: i32) -> i32 {
        self.h_v.get(h as usize).copied().unwrap_or(-1)
    }
    pub fn half_edge_next(&self, h: i32) -> i32 {
        self.h_nx.get(h as usize).copied().unwrap_or(-1)
    }
    pub fn half_edge_prev(&self, h: i32) -> i32 {
        self.h_pv.get(h as usize).copied().unwrap_or(-1)
    }
    pub fn vertex_half_edge(&self, v: i32) -> i32 {
        self.v_he.get(v as usize).copied().unwrap_or(-1)
    }
    pub fn face_mat_index(&self, f: i32) -> i32 {
        self.f_mat.get(f as usize).copied().unwrap_or(-1)
    }
    pub fn half_edge_twin(&self, h: i32) -> i32 {
        self.h_tw.get(h as usize).copied().unwrap_or(-1)
    }
    pub fn half_edge_face(&self, h: i32) -> i32 {
        self.h_f.get(h as usize).copied().unwrap_or(-1)
    }
    pub fn half_edge_flag(&self, h: i32) -> u8 {
        self.h_fl.get(h as usize).copied().unwrap_or(0)
    }
    pub fn or_half_edge_flag(&mut self, h: i32, flag: u8) {
        if let Some(x) = self.h_fl.get_mut(h as usize) {
            *x |= flag;
        }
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
    /// The outgoing half-edges of v without the mutable ring scratch (for read-only callers).
    pub fn outgoing_ro(&self, v: i32) -> Vec<i32> {
        let h0 = self.v_he[v as usize];
        if h0 < 0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut h = h0;
        let mut n = 0usize;
        loop {
            out.push(h);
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
        out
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
    fn earcut_face(&self, cs: &[i32], normal: [f64; 3]) -> Vec<(i32, i32, i32)> {
        let l = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        let mut out = Vec::new();
        let want = cs.len().saturating_sub(2);
        if !(l > 0.0) {
            for i in 1..cs.len().saturating_sub(1) {
                out.push((cs[0], cs[i], cs[i + 1]));
            }
            return out;
        }
        let n = [normal[0] / l, normal[1] / l, normal[2] / l];
        let ax = if n[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let mut u = [n[1] * ax[2] - n[2] * ax[1], n[2] * ax[0] - n[0] * ax[2], n[0] * ax[1] - n[1] * ax[0]];
        let ul = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt().max(1e-300);
        for k in 0..3 {
            u[k] /= ul;
        }
        let v = [n[1] * u[2] - n[2] * u[1], n[2] * u[0] - n[0] * u[2], n[0] * u[1] - n[1] * u[0]];
        let mut flat = Vec::with_capacity(cs.len() * 2);
        for &h in cs {
            let a = self.h_v[h as usize] as usize * 3;
            flat.push(self.p[a] * u[0] + self.p[a + 1] * u[1] + self.p[a + 2] * u[2]);
            flat.push(self.p[a] * v[0] + self.p[a + 1] * v[1] + self.p[a + 2] * v[2]);
        }
        let ts = crate::earcut::earcut(&flat, &[]);
        let up = |a: i32, b: i32, c: i32| -> bool {
            let (a, b, c) = (self.h_v[a as usize] as usize * 3, self.h_v[b as usize] as usize * 3, self.h_v[c as usize] as usize * 3);
            let (ux, uy, uz) = (self.p[b] - self.p[a], self.p[b + 1] - self.p[a + 1], self.p[b + 2] - self.p[a + 2]);
            let (vx, vy, vz) = (self.p[c] - self.p[a], self.p[c + 1] - self.p[a + 1], self.p[c + 2] - self.p[a + 2]);
            (uy * vz - uz * vy) * normal[0] + (uz * vx - ux * vz) * normal[1] + (ux * vy - uy * vx) * normal[2] > 0.0
        };
        let mut made = 0usize;
        let mut i = 0usize;
        while i + 2 < ts.len() && made < want {
            let (a, b, c) = (cs[ts[i]], cs[ts[i + 1]], cs[ts[i + 2]]);
            if up(a, b, c) {
                out.push((a, b, c));
            } else {
                out.push((a, c, b));
            }
            made += 1;
            i += 3;
        }
        while made < want {
            out.push((cs[0], cs[0], cs[0]));
            made += 1;
        }
        out
    }
    /// `triangulate({hidden})`: triangles and quads directly; bigger faces (and unsplittable quads) by earcut in their plane.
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
                    for (a, b, c) in self.earcut_face(&cs, normal) {
                        put(a, b, c);
                    }
                }
            } else {
                for (a, b, c) in self.earcut_face(&cs, normal) {
                    put(a, b, c);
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

#[derive(Clone, Debug)]
pub struct ArrayAttr {
    pub name: String,
    pub domain: Domain,
    pub size: usize,
    pub ty: AttrType,
    pub data: Vec<f64>,
}
#[derive(Clone, Debug)]
pub struct MeshArrays {
    pub nv: usize,
    pub nf: usize,
    pub p: Vec<f64>,
    pub fc: Vec<i32>,
    pub fi: Vec<i32>,
    pub fm: Vec<i32>,
    pub ff: Vec<u8>,
    pub vf: Vec<u8>,
    pub hf: Vec<u8>,
    pub paints: Vec<String>,
    pub attrs: Vec<ArrayAttr>,
}
#[derive(Clone, Debug, Default)]
pub struct BulkKeep {
    pub face_of: Vec<i32>,
    pub corner_of: Vec<i32>,
    pub vert_from: Vec<i32>,
    pub dropped: usize,
}
#[derive(Clone, Debug)]
pub struct MeshState {
    pub nv: usize,
    pub nh: usize,
    pub nf: usize,
    pub cap: [usize; 3],
    pub p: Vec<f64>,
    pub v_he: Vec<i32>,
    pub v_fl: Vec<u8>,
    pub h_v: Vec<i32>,
    pub h_nx: Vec<i32>,
    pub h_pv: Vec<i32>,
    pub h_tw: Vec<i32>,
    pub h_f: Vec<i32>,
    pub h_fl: Vec<u8>,
    pub f_he: Vec<i32>,
    pub f_fl: Vec<u8>,
    pub f_mat: Vec<i32>,
    pub attrs: Vec<ArrayAttr>,
    pub paints: Vec<String>,
}
pub struct AppendOut {
    pub verts: i32,
    pub faces: Vec<i32>,
}

fn round_attr(ty: AttrType, v: f64) -> f64 {
    match ty {
        AttrType::F32 => (v as f32) as f64,
        AttrType::I32 => (v as i32) as f64,
    }
}
fn base64_encode(bytes: &[u8]) -> String {
    const B: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let a = bytes[i] as u32;
        let b = if i + 1 < bytes.len() { bytes[i + 1] as u32 } else { 0 };
        let c = if i + 2 < bytes.len() { bytes[i + 2] as u32 } else { 0 };
        out.push(B[(a >> 2) as usize] as char);
        out.push(B[(((a & 3) << 4) | (b >> 4)) as usize] as char);
        if i + 1 < bytes.len() {
            out.push(B[(((b & 15) << 2) | (c >> 6)) as usize] as char);
        } else {
            out.push('=');
        }
        if i + 2 < bytes.len() {
            out.push(B[(c & 63) as usize] as char);
        } else {
            out.push('=');
        }
        i += 3;
    }
    out
}
fn base64_decode(s: &str) -> Option<Vec<u8>> {
    if s.len() % 4 != 0 {
        return None;
    }
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => (c - b'A') as u32,
            b'a'..=b'z' => (c - b'a' + 26) as u32,
            b'0'..=b'9' => (c - b'0' + 52) as u32,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        })
    };
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let a = val(bytes[i])?;
        let b = val(bytes[i + 1])?;
        let last = i + 4 == bytes.len();
        let c = if bytes[i + 2] == b'=' && last { 0 } else { val(bytes[i + 2])? };
        let d = if bytes[i + 3] == b'=' && last { 0 } else { val(bytes[i + 3])? };
        let x = (a << 18) | (b << 12) | (c << 6) | d;
        out.push((x >> 16) as u8);
        if !(bytes[i + 2] == b'=' && last) {
            out.push(((x >> 8) & 255) as u8);
        }
        if !(bytes[i + 3] == b'=' && last) {
            out.push((x & 255) as u8);
        }
        i += 4;
    }
    Some(out)
}
fn b64_f64(v: &[f64]) -> String {
    let mut b = Vec::with_capacity(v.len() * 8);
    for x in v {
        b.extend_from_slice(&x.to_le_bytes());
    }
    base64_encode(&b)
}
fn b64_i32(v: &[i32]) -> String {
    let mut b = Vec::with_capacity(v.len() * 4);
    for x in v {
        b.extend_from_slice(&x.to_le_bytes());
    }
    base64_encode(&b)
}
fn b64_u8(v: &[u8]) -> String {
    base64_encode(v)
}
fn unb64_f64(s: &str, n: usize) -> Option<Vec<f64>> {
    let b = base64_decode(s)?;
    if b.len() != n * 8 {
        return None;
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let arr: [u8; 8] = b[i * 8..i * 8 + 8].try_into().ok()?;
        out.push(f64::from_le_bytes(arr));
    }
    Some(out)
}
fn unb64_i32(s: &str, n: usize) -> Option<Vec<i32>> {
    let b = base64_decode(s)?;
    if b.len() != n * 4 {
        return None;
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let arr: [u8; 4] = b[i * 4..i * 4 + 4].try_into().ok()?;
        out.push(i32::from_le_bytes(arr));
    }
    Some(out)
}
fn unb64_u8(s: &str, n: usize) -> Option<Vec<u8>> {
    let b = base64_decode(s)?;
    if b.len() != n {
        return None;
    }
    Some(b)
}
fn domain_name(d: Domain) -> &'static str {
    match d {
        Domain::Vertex => "vertex",
        Domain::Corner => "corner",
        Domain::Face => "face",
        Domain::Edge => "edge",
    }
}
fn domain_of(s: &str) -> Option<Domain> {
    Some(match s {
        "vertex" => Domain::Vertex,
        "corner" => Domain::Corner,
        "face" => Domain::Face,
        "edge" => Domain::Edge,
        _ => return None,
    })
}

impl Mesh {
    /// `_bulk(p, nv, fc, fi)`: fill an empty mesh from arrays without the journal; faces with a repeated vertex are
    /// left out, twins paired round each vertex, extra fans split into new vertices.
    pub fn bulk(&mut self, p: &[f64], nv: usize, fc: &[i32], fi: &[i32]) -> Result<BulkKeep, &'static str> {
        if self.nv != 0 || self.nf != 0 {
            return Err("busy");
        }
        let nf_in = fc.len();
        let mut nc = 0usize;
        for &n in fc {
            nc += n as usize;
        }
        self.reserve(0, nv);
        self.reserve(1, nc);
        self.reserve(2, nf_in);
        self.p[..nv * 3].copy_from_slice(&p[..nv * 3]);
        self.nv = nv;
        for i in 0..nv {
            self.v_he[i] = -1;
        }
        let mut face_of = vec![-1i32; nf_in];
        let mut corner_of = vec![-1i32; nc];
        let mut nh = 0usize;
        let mut nf = 0usize;
        let mut dropped = 0usize;
        let mut seen = vec![-1i32; nv];
        let mut c = 0usize;
        for (i, &n) in fc.iter().enumerate() {
            let n = n as usize;
            let mut ok = true;
            for q in 0..n {
                let v = fi[c + q] as usize;
                if seen[v] == i as i32 {
                    ok = false;
                    break;
                }
                seen[v] = i as i32;
            }
            if !ok {
                dropped += 1;
                c += n;
                continue;
            }
            let f = nf;
            let h0 = nh;
            self.f_he[f] = h0 as i32;
            for q in 0..n {
                let h = h0 + q;
                self.h_v[h] = fi[c + q];
                self.h_nx[h] = (h0 + (q + 1) % n) as i32;
                self.h_pv[h] = (h0 + (q + n - 1) % n) as i32;
                self.h_f[h] = f as i32;
                self.h_tw[h] = -1;
                corner_of[c + q] = h as i32;
            }
            nh += n;
            face_of[i] = f as i32;
            nf += 1;
            c += n;
        }
        self.nh = nh;
        self.nf = nf;
        self.topo += 1;
        let mut start = vec![0usize; nv + 1];
        for h in 0..nh {
            start[self.h_v[h] as usize + 1] += 1;
        }
        for v in 0..nv {
            start[v + 1] += start[v];
        }
        let mut fill = start[..nv].to_vec();
        let mut out = vec![0i32; nh];
        for h in 0..nh {
            let v = self.h_v[h] as usize;
            out[fill[v]] = h as i32;
            fill[v] += 1;
        }
        for h in 0..nh {
            if self.h_tw[h] >= 0 {
                continue;
            }
            let a = self.h_v[h];
            let b = self.h_v[self.h_nx[h] as usize];
            for k in start[b as usize]..start[b as usize + 1] {
                let g = out[k] as usize;
                if g != h && self.h_tw[g] < 0 && self.h_v[self.h_nx[g] as usize] == a {
                    self.h_tw[h] = g as i32;
                    self.h_tw[g] = h as i32;
                    break;
                }
            }
        }
        let mut vert_from: Vec<i32> = Vec::new();
        let mut visited = vec![false; nh];
        for v in 0..nv {
            let mut first = true;
            for k in start[v]..start[v + 1] {
                let s = out[k];
                if visited[s as usize] {
                    continue;
                }
                let mut h = s;
                let mut guard = 0;
                loop {
                    let q = self.h_tw[self.h_pv[h as usize] as usize];
                    if q < 0 || q == s || guard > 1_000_000 {
                        break;
                    }
                    guard += 1;
                    h = q;
                }
                let mut target = v as i32;
                if !first {
                    target = self.nv as i32;
                    self.reserve(0, self.nv + 1);
                    self.nv += 1;
                    let t = target as usize;
                    let (x, y, z) = (self.p[v * 3], self.p[v * 3 + 1], self.p[v * 3 + 2]);
                    self.p[t * 3] = x;
                    self.p[t * 3 + 1] = y;
                    self.p[t * 3 + 2] = z;
                    vert_from.push(v as i32);
                }
                let mut g = h;
                loop {
                    visited[g as usize] = true;
                    self.h_v[g as usize] = target;
                    let t = self.h_tw[g as usize];
                    if t < 0 {
                        break;
                    }
                    g = self.h_nx[t as usize];
                    if g == h {
                        break;
                    }
                }
                self.v_he[target as usize] = h;
                first = false;
            }
        }
        Ok(BulkKeep { face_of, corner_of, vert_from, dropped })
    }
    /// `toArrays()`: the mesh as compact typed-array-like lists (dead elements left out, numbered afresh).
    pub fn to_arrays(&self) -> MeshArrays {
        let mut vmap = vec![-1i32; self.nv];
        let mut nv = 0usize;
        for v in 0..self.nv {
            if !self.vert_dead(v as i32) {
                vmap[v] = nv as i32;
                nv += 1;
            }
        }
        let mut faces: Vec<usize> = Vec::new();
        let mut nc = 0usize;
        for f in 0..self.nf {
            if !self.face_dead(f as i32) {
                faces.push(f);
                nc += self.face_size(f as i32);
            }
        }
        let mut p = vec![0.0; nv * 3];
        let mut vf = vec![0u8; nv];
        for v in 0..self.nv {
            let k = vmap[v];
            if k < 0 {
                continue;
            }
            let k = k as usize;
            for j in 0..3 {
                p[k * 3 + j] = self.p[v * 3 + j];
            }
            vf[k] = self.v_fl[v] & FL_HIDE;
        }
        let mut fc = vec![0i32; faces.len()];
        let mut fi = vec![0i32; nc];
        let mut fm = vec![-1i32; faces.len()];
        let mut ff = vec![0u8; faces.len()];
        let mut hf = vec![0u8; nc];
        let mut corners = vec![0i32; nc];
        let mut k = 0usize;
        for (i, &f) in faces.iter().enumerate() {
            let cs = self.face_corners(f as i32);
            fc[i] = cs.len() as i32;
            fm[i] = if (self.f_mat[f] as usize) < self.paints.len() { self.f_mat[f] } else { -1 };
            ff[i] = self.f_fl[f] & FL_HIDE;
            for h in cs {
                corners[k] = h;
                fi[k] = vmap[self.h_v[h as usize] as usize];
                hf[k] = self.h_fl[h as usize] & (FL_SHARP | FL_SEAM);
                k += 1;
            }
        }
        let mut attrs = Vec::new();
        for l in &self.layers {
            let s = l.size;
            let mut data = vec![
                0.0;
                match l.domain {
                    Domain::Vertex => nv * s,
                    Domain::Face => faces.len() * s,
                    _ => nc * s,
                }
            ];
            match l.domain {
                Domain::Vertex => {
                    for v in 0..self.nv {
                        if vmap[v] >= 0 {
                            for j in 0..s {
                                data[vmap[v] as usize * s + j] = round_attr(l.ty, l.data[v * s + j]);
                            }
                        }
                    }
                }
                Domain::Face => {
                    for (i, &f) in faces.iter().enumerate() {
                        for j in 0..s {
                            data[i * s + j] = round_attr(l.ty, l.data[f * s + j]);
                        }
                    }
                }
                _ => {
                    for c in 0..nc {
                        for j in 0..s {
                            data[c * s + j] = round_attr(l.ty, l.data[corners[c] as usize * s + j]);
                        }
                    }
                }
            }
            attrs.push(ArrayAttr { name: l.name.clone(), domain: l.domain, size: s, ty: l.ty, data });
        }
        MeshArrays { nv, nf: faces.len(), p, fc, fi, fm, ff, vf, hf, paints: self.paints.clone(), attrs }
    }
    /// `fromArrays(a)`: a mesh from toArrays()'s shape.
    pub fn from_arrays(a: &MeshArrays) -> Result<Mesh, &'static str> {
        let mut m = Mesh::new();
        let keep = m.bulk(&a.p, a.nv, &a.fc, &a.fi)?;
        m.paints = a.paints.clone();
        let mut c = 0usize;
        for i in 0..a.nf {
            let f = keep.face_of[i];
            let n = a.fc[i] as usize;
            if f >= 0 {
                m.f_mat[f as usize] = a.fm.get(i).copied().unwrap_or(-1);
                if let Some(&fl) = a.ff.get(i) {
                    m.f_fl[f as usize] |= fl & FL_HIDE;
                }
                for q in 0..n {
                    let h = keep.corner_of[c + q];
                    if h >= 0 {
                        m.h_fl[h as usize] |= a.hf.get(c + q).copied().unwrap_or(0) & (FL_SHARP | FL_SEAM);
                    }
                }
            }
            c += n;
        }
        for v in 0..a.nv {
            if let Some(&fl) = a.vf.get(v) {
                m.v_fl[v] |= fl & FL_HIDE;
            }
        }
        let nc: usize = a.fc.iter().map(|x| *x as usize).sum();
        for l in &a.attrs {
            m.add_attr(&l.name, l.domain, l.size, l.ty, 0.0)?;
            let li = m.layers.iter().position(|x| x.name == l.name).unwrap();
            let s = l.size;
            let mut data = vec![0.0; m.layers[li].data.len()];
            match l.domain {
                Domain::Vertex => {
                    for v in 0..a.nv {
                        for q in 0..s {
                            data[v * s + q] = l.data[v * s + q];
                        }
                    }
                    for v in a.nv..m.nv {
                        let o = keep.vert_from[v - a.nv] as usize;
                        for q in 0..s {
                            data[v * s + q] = l.data[o * s + q];
                        }
                    }
                }
                Domain::Face => {
                    for i in 0..a.nf {
                        let f = keep.face_of[i];
                        if f >= 0 {
                            for q in 0..s {
                                data[f as usize * s + q] = l.data[i * s + q];
                            }
                        }
                    }
                }
                _ => {
                    for cc in 0..nc {
                        let h = keep.corner_of[cc];
                        if h >= 0 {
                            for q in 0..s {
                                data[h as usize * s + q] = l.data[cc * s + q];
                            }
                        }
                    }
                }
            }
            m.layers[li].data = data;
        }
        Ok(m)
    }
    /// `fromLists(points, faces)`.
    pub fn from_lists(points: &[[f64; 3]], faces: &[Vec<i32>]) -> Result<Mesh, &'static str> {
        let p: Vec<f64> = points.iter().flat_map(|q| q.iter().copied()).collect();
        let fc: Vec<i32> = faces.iter().map(|f| f.len() as i32).collect();
        let fi: Vec<i32> = faces.iter().flatten().copied().collect();
        let mut m = Mesh::new();
        m.bulk(&p, points.len(), &fc, &fi)?;
        Ok(m)
    }
    /// `appendMesh(src)`: add src's vertices/faces, paints, flags and layers (layers only src has are added).
    pub fn append_mesh(&mut self, src: &Mesh) -> Result<AppendOut, &'static str> {
        let a = src.to_arrays();
        let base = self.nv as i32;
        for v in 0..a.nv {
            self.add_vertex(a.p[v * 3], a.p[v * 3 + 1], a.p[v * 3 + 2]);
        }
        let pmap: Vec<i32> = a.paints.iter().map(|x| if x.is_empty() { -1 } else { self.paint_index(x).unwrap_or(-1) }).collect();
        for l in &a.attrs {
            if !self.has_attr(&l.name) {
                self.add_attr(&l.name, l.domain, l.size, l.ty, 0.0)?;
            }
        }
        let mut adds = Vec::new();
        let mut c = 0usize;
        for i in 0..a.nf {
            let n = a.fc[i] as usize;
            let verts: Vec<i32> = (0..n).map(|q| a.fi[c + q] + base).collect();
            let mat = if a.fm[i] >= 0 { pmap.get(a.fm[i] as usize).copied().unwrap_or(-1) } else { -1 };
            adds.push(AddFace { verts, mat: Some(mat), from: None, corners: None });
            c += n;
        }
        let r = self.replace_faces(&[], &adds, true)?;
        c = 0;
        let mut a_vertex: Vec<(&ArrayAttr, String)> = Vec::new();
        for (i, &f) in r.faces.iter().enumerate() {
            if a.ff.get(i).copied().unwrap_or(0) != 0 {
                self.set_face_flag(f, FL_HIDE, true);
            }
            let cs = self.face_corners(f);
            for q in 0..cs.len() {
                let cc = c + q;
                let hf = a.hf.get(cc).copied().unwrap_or(0);
                if hf != 0 {
                    let cur = self.h_fl[cs[q] as usize] | hf;
                    self.w(C_HFL, cs[q] as usize, cur as f64);
                }
                for l in &a.attrs {
                    if l.domain == Domain::Corner || l.domain == Domain::Edge {
                        let s = l.size;
                        let vals: Vec<f64> = (0..s).map(|k| l.data.get(cc * s + k).copied().unwrap_or(0.0)).collect();
                        self.set_attr(&l.name, cs[q], &vals)?;
                    }
                }
            }
            c += cs.len();
            for l in &a.attrs {
                if l.domain == Domain::Face {
                    let s = l.size;
                    let vals: Vec<f64> = (0..s).map(|k| l.data.get(i * s + k).copied().unwrap_or(0.0)).collect();
                    self.set_attr(&l.name, f, &vals)?;
                }
            }
        }
        for l in &a.attrs {
            if l.domain == Domain::Vertex {
                a_vertex.push((l, l.name.clone()));
            }
        }
        for (l, name) in a_vertex {
            for v in 0..a.nv {
                let s = l.size;
                let vals: Vec<f64> = (0..s).map(|k| l.data.get(v * s + k).copied().unwrap_or(0.0)).collect();
                self.set_attr(&name, base + v as i32, &vals)?;
            }
        }
        Ok(AppendOut { verts: base, faces: r.faces })
    }
    /// `clone()`: a copy with no history.
    pub fn clone_mesh(&self) -> Mesh {
        Mesh::from_arrays(&self.to_arrays()).unwrap_or_default()
    }
    /// `toState()`: the mesh's own columns (slots and spare capacity included), no history.
    pub fn to_state(&self) -> Result<MeshState, &'static str> {
        if self.rec.is_some() {
            return Err("busy");
        }
        let attrs = self
            .layers
            .iter()
            .map(|l| ArrayAttr { name: l.name.clone(), domain: l.domain, size: l.size, ty: l.ty, data: l.data.clone() })
            .collect();
        Ok(MeshState {
            nv: self.nv,
            nh: self.nh,
            nf: self.nf,
            cap: self.cap,
            p: self.p.clone(),
            v_he: self.v_he.clone(),
            v_fl: self.v_fl.clone(),
            h_v: self.h_v.clone(),
            h_nx: self.h_nx.clone(),
            h_pv: self.h_pv.clone(),
            h_tw: self.h_tw.clone(),
            h_f: self.h_f.clone(),
            h_fl: self.h_fl.clone(),
            f_he: self.f_he.clone(),
            f_fl: self.f_fl.clone(),
            f_mat: self.f_mat.clone(),
            attrs,
            paints: self.paints.clone(),
        })
    }
    /// `fromState(s)`: a mesh that takes over toState()'s columns (the same slots, no history).
    pub fn from_state(s: &MeshState) -> Mesh {
        let layers = s
            .attrs
            .iter()
            .map(|l| Layer { name: l.name.clone(), domain: l.domain, size: l.size, ty: l.ty, data: l.data.clone() })
            .collect();
        let mut states = BTreeMap::new();
        states.insert(0, State { p: -1, d: None });
        Mesh {
            nv: s.nv,
            nh: s.nh,
            nf: s.nf,
            cap: s.cap,
            p: s.p.clone(),
            v_he: s.v_he.clone(),
            v_fl: s.v_fl.clone(),
            h_v: s.h_v.clone(),
            h_nx: s.h_nx.clone(),
            h_pv: s.h_pv.clone(),
            h_tw: s.h_tw.clone(),
            h_f: s.h_f.clone(),
            h_fl: s.h_fl.clone(),
            f_he: s.f_he.clone(),
            f_fl: s.f_fl.clone(),
            f_mat: s.f_mat.clone(),
            layers,
            paints: s.paints.clone(),
            v: 0,
            topo: 1,
            live: 0,
            live_topo: 0,
            topo_edit: false,
            states,
            next: 1,
            rec: None,
            ring: Vec::new(),
        }
    }
    /// `toJSON()`: the plain JSON value (format 1, base64 little-endian typed arrays, dead elements left out).
    pub fn to_json(&self) -> serde_json::Value {
        use serde_json::json;
        let a = self.to_arrays();
        let any_fm = a.fm.iter().any(|x| *x >= 0);
        let any_ff = a.ff.iter().any(|x| *x != 0);
        let any_vf = a.vf.iter().any(|x| *x != 0);
        let any_hf = a.hf.iter().any(|x| *x != 0);
        let mut attrs = Vec::new();
        for l in &a.attrs {
            let data = match l.ty {
                AttrType::F32 => {
                    let mut b = Vec::with_capacity(l.data.len() * 4);
                    for x in &l.data {
                        b.extend_from_slice(&(*x as f32).to_le_bytes());
                    }
                    base64_encode(&b)
                }
                AttrType::I32 => b64_i32(&l.data.iter().map(|x| *x as i32).collect::<Vec<_>>()),
            };
            attrs.push(json!({"name": l.name, "domain": domain_name(l.domain), "size": l.size, "type": if l.ty == AttrType::F32 {"f32"} else {"i32"}, "data": data}));
        }
        let mut o = serde_json::Map::new();
        o.insert("format".into(), json!(MESH_FORMAT));
        o.insert("nv".into(), json!(a.nv));
        o.insert("nf".into(), json!(a.nf));
        o.insert("p".into(), json!(b64_f64(&a.p)));
        o.insert("fc".into(), json!(b64_i32(&a.fc)));
        o.insert("fi".into(), json!(b64_i32(&a.fi)));
        if any_fm {
            o.insert("fm".into(), json!(b64_i32(&a.fm)));
            o.insert("paints".into(), json!(a.paints));
        }
        if any_ff {
            o.insert("ff".into(), json!(b64_u8(&a.ff)));
        }
        if any_vf {
            o.insert("vf".into(), json!(b64_u8(&a.vf)));
        }
        if any_hf {
            o.insert("hf".into(), json!(b64_u8(&a.hf)));
        }
        if !attrs.is_empty() {
            o.insert("attrs".into(), json!(attrs));
        }
        serde_json::Value::Object(o)
    }
    /// `fromJSON(j, {isPaint})`: every count, index and number checked; attrs and flags carried over.
    pub fn from_json(j: &serde_json::Value, is_paint: &dyn Fn(&str) -> bool) -> Result<Mesh, &'static str> {
        if j.get("format").and_then(|v| v.as_i64()) != Some(MESH_FORMAT as i64) {
            return Err("bad");
        }
        let nv = j.get("nv").and_then(|v| v.as_u64()).ok_or("bad")? as usize;
        let nf = j.get("nf").and_then(|v| v.as_u64()).ok_or("bad")? as usize;
        if nv > VERT_LIMIT || nf > FACE_LIMIT {
            return Err("bad");
        }
        let p = unb64_f64(j.get("p").and_then(|v| v.as_str()).ok_or("bad")?, nv * 3).ok_or("bad")?;
        if p.iter().any(|x| !x.is_finite() || x.abs() > 1e7) {
            return Err("bad");
        }
        let fc = unb64_i32(j.get("fc").and_then(|v| v.as_str()).ok_or("bad")?, nf).ok_or("bad")?;
        let mut nc = 0usize;
        for &n in &fc {
            if n < 3 || n as usize > FACE_CORNERS_LIMIT {
                return Err("bad");
            }
            nc += n as usize;
        }
        if nc > CORNER_LIMIT {
            return Err("bad");
        }
        let fi = unb64_i32(j.get("fi").and_then(|v| v.as_str()).ok_or("bad")?, nc).ok_or("bad")?;
        for &x in &fi {
            if x < 0 || x as usize >= nv {
                return Err("bad");
            }
        }
        let opt_i32 = |key: &str| -> Option<Vec<i32>> { j.get(key).and_then(|v| v.as_str()).and_then(|s| unb64_i32(s, nf)) };
        let opt_u8 = |key: &str, n: usize| -> Option<Vec<u8>> { j.get(key).and_then(|v| v.as_str()).and_then(|s| unb64_u8(s, n)) };
        let fm = opt_i32("fm");
        let ff = opt_u8("ff", nf);
        let vf = opt_u8("vf", nv);
        let hf = opt_u8("hf", nc);
        let paints: Vec<Option<String>> = match j.get("paints").and_then(|v| v.as_array()) {
            Some(arr) => arr.iter().take(PAINT_LIMIT).map(|x| x.as_str().filter(|s| is_paint(s)).map(|s| s.to_string())).collect(),
            None => Vec::new(),
        };
        let mut m = Mesh::new();
        let keep = m.bulk(&p, nv, &fc, &fi)?;
        m.paints = paints.iter().map(|x| x.clone().unwrap_or_default()).collect();
        let mut c = 0usize;
        for i in 0..nf {
            let f = keep.face_of[i];
            let n = fc[i] as usize;
            if f >= 0 {
                if let Some(fmv) = &fm {
                    let x = fmv[i];
                    m.f_mat[f as usize] = if x >= 0 && (x as usize) < paints.len() && paints[x as usize].is_some() { x } else { -1 };
                }
                if let Some(ffv) = &ff {
                    m.f_fl[f as usize] |= ffv[i] & FL_HIDE;
                }
                if let Some(hfv) = &hf {
                    for q in 0..n {
                        if keep.corner_of[c + q] >= 0 {
                            m.h_fl[keep.corner_of[c + q] as usize] |= hfv[c + q] & (FL_SHARP | FL_SEAM);
                        }
                    }
                }
            }
            c += n;
        }
        if let Some(vfv) = &vf {
            for v in 0..nv {
                m.v_fl[v] |= vfv[v] & FL_HIDE;
            }
        }
        for h in 0..m.nh {
            let t = m.h_tw[h];
            if t > h as i32 {
                let e = (m.h_fl[h] | m.h_fl[t as usize]) & (FL_SHARP | FL_SEAM);
                m.h_fl[h] |= e;
                m.h_fl[t as usize] |= e;
            }
        }
        if let Some(arr) = j.get("attrs").and_then(|v| v.as_array()) {
            for a in arr.iter().take(ATTR_LIMIT) {
                let Some(name) = a.get("name").and_then(|v| v.as_str()) else { continue };
                let Some(domain) = a.get("domain").and_then(|v| v.as_str()).and_then(domain_of) else { continue };
                let Some(size) = a.get("size").and_then(|v| v.as_u64()) else { continue };
                let size = size as usize;
                if !Self::valid_attr_name(name) || m.has_attr(name) || !(1..=16).contains(&size) {
                    continue;
                }
                let Some(ty) = a.get("type").and_then(|v| v.as_str()) else { continue };
                let n = match domain {
                    Domain::Vertex => nv,
                    Domain::Face => nf,
                    _ => nc,
                };
                let Some(ds) = a.get("data").and_then(|v| v.as_str()) else { continue };
                let data: Vec<f64> = if ty == "f32" {
                    let Some(b) = base64_decode(ds) else { continue };
                    if b.len() != n * size * 4 {
                        continue;
                    }
                    let v: Vec<f64> = (0..n * size).map(|i| f32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap()) as f64).collect();
                    if v.iter().any(|x| !x.is_finite()) {
                        continue;
                    }
                    v
                } else if ty == "i32" {
                    let Some(v) = unb64_i32(ds, n * size) else { continue };
                    v.into_iter().map(|x| x as f64).collect()
                } else {
                    continue;
                };
                let tye = if ty == "f32" { AttrType::F32 } else { AttrType::I32 };
                if m.add_attr(name, domain, size, tye, 0.0).is_err() {
                    continue;
                }
                let li = m.layers.iter().position(|x| x.name == name).unwrap();
                let mut dst = vec![0.0; m.layers[li].data.len()];
                match domain {
                    Domain::Vertex => {
                        for v in 0..nv {
                            for q in 0..size {
                                dst[v * size + q] = data[v * size + q];
                            }
                        }
                        for v in nv..m.nv {
                            let o = keep.vert_from[v - nv] as usize;
                            for q in 0..size {
                                dst[v * size + q] = data[o * size + q];
                            }
                        }
                    }
                    Domain::Face => {
                        for i in 0..nf {
                            if keep.face_of[i] >= 0 {
                                for q in 0..size {
                                    dst[keep.face_of[i] as usize * size + q] = data[i * size + q];
                                }
                            }
                        }
                    }
                    _ => {
                        for cc in 0..nc {
                            if keep.corner_of[cc] >= 0 {
                                for q in 0..size {
                                    dst[keep.corner_of[cc] as usize * size + q] = data[cc * size + q];
                                }
                            }
                        }
                    }
                }
                m.layers[li].data = dst;
            }
        }
        Ok(m)
    }
}

#[derive(Clone, Debug)]
pub struct PaintOp {
    pub at: usize,
    pub value: String,
}
#[derive(Clone, Debug)]
pub struct PathStep {
    pub dir: i32,
    pub c: Vec<i32>,
    pub cn: Vec<String>,
    pub i: Vec<usize>,
    pub val: Vec<f64>,
    pub ops: Vec<PaintOp>,
    pub c0: [usize; 3],
    pub c1: [usize; 3],
}

impl Mesh {
    /// `slotCopy()`: toState() as copies cut to the slots in use (dead ones included in the slot count).
    pub fn slot_copy(&self) -> MeshState {
        let per = |dom: Domain, size: usize| -> usize {
            (match dom {
                Domain::Vertex => self.nv,
                Domain::Face => self.nf,
                _ => self.nh,
            }) * size
        };
        let attrs = self
            .layers
            .iter()
            .map(|l| {
                let n = per(l.domain, l.size);
                ArrayAttr { name: l.name.clone(), domain: l.domain, size: l.size, ty: l.ty, data: l.data[..n.min(l.data.len())].to_vec() }
            })
            .collect();
        MeshState {
            nv: self.nv,
            nh: self.nh,
            nf: self.nf,
            cap: [self.nv, self.nh, self.nf],
            p: self.p[..self.nv * 3].to_vec(),
            v_he: self.v_he[..self.nv].to_vec(),
            v_fl: self.v_fl[..self.nv].to_vec(),
            h_v: self.h_v[..self.nh].to_vec(),
            h_nx: self.h_nx[..self.nh].to_vec(),
            h_pv: self.h_pv[..self.nh].to_vec(),
            h_tw: self.h_tw[..self.nh].to_vec(),
            h_f: self.h_f[..self.nh].to_vec(),
            h_fl: self.h_fl[..self.nh].to_vec(),
            f_he: self.f_he[..self.nf].to_vec(),
            f_fl: self.f_fl[..self.nf].to_vec(),
            f_mat: self.f_mat[..self.nf].to_vec(),
            attrs,
            paints: self.paints.clone(),
        }
    }
    /// `slotHash()`: FNV-1a over the counts, corners, first corners and flags, as base36 + the counts.
    pub fn slot_hash(&self) -> String {
        let mut h: u32 = 0x811c_9dc5 ^ self.nv as u32;
        let mix = |h: &mut u32, x: i32| {
            *h = (*h ^ x as u32).wrapping_mul(0x0100_0193);
        };
        mix(&mut h, self.nh as i32);
        mix(&mut h, self.nf as i32);
        for i in 0..self.nh {
            mix(&mut h, self.h_v[i]);
            mix(&mut h, self.h_nx[i]);
            mix(&mut h, (self.h_fl[i] & (FL_DEAD | FL_SHARP | FL_SEAM)) as i32);
        }
        for i in 0..self.nf {
            mix(&mut h, self.f_he[i]);
            mix(&mut h, (self.f_fl[i] & (FL_DEAD | FL_HIDE)) as i32);
        }
        for i in 0..self.nv {
            mix(&mut h, (self.v_fl[i] & (FL_DEAD | FL_HIDE)) as i32);
        }
        fn b36(mut x: u32) -> String {
            const D: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
            if x == 0 {
                return "0".into();
            }
            let mut s = Vec::new();
            while x > 0 {
                s.push(D[(x % 36) as usize]);
                x /= 36;
            }
            s.reverse();
            String::from_utf8(s).unwrap_or_default()
        }
        format!("{}.{}.{}.{}", b36(h), self.nv, self.nh, self.nf)
    }
    /// `pathSteps(from)`: the edits from state `from` back to the current state as names/values a copy with the same
    /// slots can replay; None when unavailable (open edit, state let go, or a step adding/removing a layer).
    pub fn path_steps(&self, from: i64) -> Option<Vec<PathStep>> {
        if self.rec.is_some() || !self.states.contains_key(&from) {
            return None;
        }
        if from == self.v {
            return Some(Vec::new());
        }
        let mut up: std::collections::HashSet<i64> = std::collections::HashSet::new();
        let mut x = self.v;
        while x >= 0 {
            up.insert(x);
            x = self.states.get(&x).map(|st| st.p).unwrap_or(-1);
        }
        let mut back: Vec<i64> = Vec::new();
        let mut x = from;
        while !up.contains(&x) {
            back.push(x);
            x = self.states.get(&x).map(|st| st.p).unwrap_or(-1);
            if x < 0 {
                return None;
            }
        }
        let mut down: Vec<i64> = Vec::new();
        let mut y = self.v;
        while y != x {
            down.push(y);
            y = self.states.get(&y).map(|st| st.p).unwrap_or(-1);
        }
        down.reverse();
        let step = |s: i64, dir: i32| -> Option<PathStep> {
            let d = self.states.get(&s)?.d.as_ref()?;
            if d.ops.iter().any(|o| !matches!(o.kind, OpKind::Paint(_))) {
                return None;
            }
            let mut c = Vec::with_capacity(d.c.len());
            let mut cn: Vec<String> = Vec::new();
            let mut ii = Vec::with_capacity(d.i.len());
            for k in 0..d.c.len() {
                if d.c[k] == 0xFF {
                    let li = d.i[k] >> 32;
                    let idx = d.i[k] & 0xFFFF_FFFF;
                    let nm = self.layers.get(li)?.name.clone();
                    let j = match cn.iter().position(|x| *x == nm) {
                        Some(j) => j,
                        None => {
                            cn.push(nm);
                            cn.len() - 1
                        }
                    };
                    c.push(-1 - j as i32);
                    ii.push(idx);
                } else {
                    c.push(d.c[k] as i32);
                    ii.push(d.i[k]);
                }
            }
            let val: Vec<f64> = (0..d.c.len()).map(|k| if dir < 0 { d.o[k] } else { d.w[k] }).collect();
            let ops: Vec<PaintOp> = d
                .ops
                .iter()
                .filter_map(|o| match &o.kind {
                    OpKind::Paint(v) => Some(PaintOp { at: o.at, value: v.clone() }),
                    _ => None,
                })
                .collect();
            Some(PathStep { dir, c, cn, i: ii, val, ops, c0: d.c0, c1: d.c1 })
        };
        let mut out = Vec::new();
        for s in back {
            out.push(step(s, -1)?);
        }
        for s in down {
            out.push(step(s, 1)?);
        }
        Some(out)
    }
    /// `applySteps(steps)`: replay pathSteps()'s edits on this mesh (no journal, no states made).
    pub fn apply_steps(&mut self, steps: &[PathStep]) -> Result<(), &'static str> {
        for st in steps {
            let cols: Vec<Option<usize>> = st.cn.iter().map(|nm| self.layers.iter().position(|l| &l.name == nm)).collect();
            if st.dir > 0 {
                self.reserve(0, st.c1[0]);
                self.reserve(1, st.c1[1]);
                self.reserve(2, st.c1[2]);
                let mut oi = 0usize;
                for k in 0..st.c.len() {
                    while oi < st.ops.len() && st.ops[oi].at <= k {
                        self.paints.push(st.ops[oi].value.clone());
                        oi += 1;
                    }
                    let code = st.c[k];
                    if code >= 0 {
                        self.col_set(code as u8, st.i[k], st.val[k]);
                    } else {
                        let j = (-1 - code) as usize;
                        let li = cols.get(j).and_then(|x| *x).ok_or("bad")?;
                        if let Some(x) = self.layers[li].data.get_mut(st.i[k]) {
                            *x = st.val[k];
                        } else {
                            return Err("bad");
                        }
                    }
                }
                while oi < st.ops.len() {
                    self.paints.push(st.ops[oi].value.clone());
                    oi += 1;
                }
                self.nv = st.c1[0];
                self.nh = st.c1[1];
                self.nf = st.c1[2];
            } else {
                let mut oi = st.ops.len() as i64 - 1;
                for k in (0..st.c.len()).rev() {
                    while oi >= 0 && st.ops[oi as usize].at > k {
                        self.paints.pop();
                        oi -= 1;
                    }
                    let code = st.c[k];
                    if code >= 0 {
                        self.col_set(code as u8, st.i[k], st.val[k]);
                    } else {
                        let j = (-1 - code) as usize;
                        let li = cols.get(j).and_then(|x| *x).ok_or("bad")?;
                        if let Some(x) = self.layers[li].data.get_mut(st.i[k]) {
                            *x = st.val[k];
                        } else {
                            return Err("bad");
                        }
                    }
                }
                while oi >= 0 {
                    self.paints.pop();
                    oi -= 1;
                }
                self.nv = st.c0[0];
                self.nh = st.c0[1];
                self.nf = st.c0[2];
            }
        }
        self.topo += 1;
        Ok(())
    }
}
