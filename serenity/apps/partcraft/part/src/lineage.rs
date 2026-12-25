//! lineage.js — MW.946: a face or an edge keeps its identity when a later cut or join splits it (DOM-free).
//!
//! Ported here: [`line_score`], [`edge_score`], [`edge_lines`] and the `parse` they share; [`order_of`], [`step_of`],
//! [`place`], [`before`] and [`set_lines`] (which gives the pieces of a split face their `line`); and the mesh kernel's
//! `order` argument of `namedFaces` (with `meshfaces`' `split`, `join` and `noSpread` surfaces). Not yet ported: the
//! stored references' `restoreLines`/`checkRefs`/`walkRefs`/`isEdgeRef`/`isFaceRef`/`applyStamps`/`lostRefs`/`rePicked`
//! helpers (topo-refs and the panel's lost references) and `usesLineage`.

/// `parse(line)`: the segments after the name and the `#k` ordinal, when the last segment is one.
fn parse(line: &str) -> (Vec<&str>, Option<&str>) {
    let mut segs: Vec<&str> = line.split('/').skip(1).collect();
    let ord = match segs.last().copied() {
        Some(last) if last.starts_with('#') => segs.pop(),
        _ => None,
    };
    (segs, ord)
}

/// `lineScore(want, have)`: how well a face's line `have` answers a reference's `want`: 0 = not the one, otherwise the
/// stronger the answer and the more of the line both share, the higher; 1 when the reference carries no line.
pub fn line_score(want: Option<&str>, have: Option<&str>) -> f64 {
    let want = want.filter(|s| !s.is_empty());
    let have = have.filter(|s| !s.is_empty());
    let Some(want) = want else { return 1.0 };
    let Some(have) = have else { return 0.0 };
    if want == have {
        return 6.0;
    }
    let (w, w_ord) = parse(want);
    let (h, h_ord) = parse(have);
    let all = w.iter().all(|s| h.contains(s));
    let part = !h.is_empty() && h.iter().all(|s| w.contains(s));
    let base = if all && part {
        4.0
    } else if all {
        3.0
    } else if part {
        2.0
    } else {
        0.0
    };
    if base != 0.0 { base + if w_ord == h_ord { 0.5 } else { 0.0 } } else { 0.0 }
}

/// `edgeScore(ref, rec)`: the same for an edge: its lines against a reference's (`ref_faces` is the reference's two face
/// names, `ref_lines` its `lines`; `rec_lines` the edge record's).
pub fn edge_score(ref_faces: &[String], ref_lines: Option<&[Option<String>; 2]>, rec_lines: Option<&[Option<String>; 2]>) -> f64 {
    let Some(want) = ref_lines else { return 1.0 };
    let have: [Option<&str>; 2] = match rec_lines {
        Some(l) => [l[0].as_deref(), l[1].as_deref()],
        None => [None, None],
    };
    let w0 = want[0].as_deref();
    let w1 = want[1].as_deref();
    let truthy = |x: Option<&str>| x.is_some_and(|s| !s.is_empty());
    let two = |i: usize, j: usize| -> f64 {
        let a = line_score(w0, have[i]);
        let b = line_score(w1, have[j]);
        if a != 0.0 && b != 0.0 {
            let s = (if truthy(w0) { a } else { 0.0 }) + (if truthy(w1) { b } else { 0.0 });
            if s != 0.0 { s } else { 1.0 }
        } else {
            0.0
        }
    };
    let straight = two(0, 1);
    let a = ref_faces.first().map(String::as_str);
    let b = ref_faces.get(1).map(String::as_str);
    if a == b { js_max(straight, two(1, 0)) } else { straight }
}

fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b {
        a
    } else {
        b
    }
}

/// `edgeLines(a, b, names)`: the `lines` of an edge between faces `a` and `b`, in the order of `names` (the edge's sorted
/// face names); `None` when neither face has a line.
pub fn edge_lines(
    a_name: Option<&str>,
    a_line: Option<&str>,
    b_name: Option<&str>,
    b_line: Option<&str>,
    names: &[String; 2],
) -> Option<[Option<String>; 2]> {
    let present = |x: Option<&str>| x.is_some_and(|s| !s.is_empty());
    if !present(a_line) && !present(b_line) {
        return None;
    }
    let (x, y) = if a_name == Some(names[0].as_str()) { (a_line, b_line) } else { (b_line, a_line) };
    let mut lines = [x.filter(|s| !s.is_empty()).map(str::to_string), y.filter(|s| !s.is_empty()).map(str::to_string)];
    let js_string = |o: &Option<String>| o.clone().unwrap_or_else(|| "null".to_string());
    if names[0] == names[1] && js_string(&lines[0]) > js_string(&lines[1]) {
        lines.reverse();
    }
    Some(lines)
}

use crate::js;
use crate::meshfaces::FaceRec;
use crate::re;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

/// feature id → its place in the part's list (`orderOf(part)`).
pub type Order = HashMap<String, usize>;

/// `orderOf(part)`: feature id → its place in the part's list.
pub fn order_of(part: &Value) -> Order {
    let mut m: Order = HashMap::new();
    if let Some(list) = part.get("features").and_then(Value::as_array) {
        for (i, f) in list.iter().enumerate() {
            if let Some(id) = f.get("id").and_then(Value::as_str) {
                m.insert(id.to_string(), i);
            }
        }
    }
    m
}

/// `stepOf(name, order)`: the step that made a face of this name (the latest feature its name mentions).
pub fn step_of(name: &str, order: &Order) -> i64 {
    let mut a: i64 = -1;
    for id in re::name_features(name) {
        if let Some(&i) = order.get(&id) {
            if (i as i64) > a {
                a = i as i64;
            }
        }
    }
    a
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(a: [f64; 3]) -> [f64; 3] {
    let l = js::hypot3(a[0], a[1], a[2]);
    let l = if l == 0.0 { 1.0 } else { l };
    [a[0] / l, a[1] / l, a[2] / l]
}

/// `place(face)`: where a piece sits in its parent face's own coordinates (never the order of the triangles).
pub fn place(face: &FaceRec) -> Vec<f64> {
    if let Some(nv) = face.n {
        let n = unit(nv).map(|v| if v.abs() < 1e-9 { 0.0 } else { v });
        let mut k = 0usize;
        for i in 0..3 {
            if n[i].abs() < n[k].abs() - 1e-9 {
                k = i;
            }
        }
        let base = [if k == 0 { 1.0 } else { 0.0 }, if k == 1 { 1.0 } else { 0.0 }, if k == 2 { 1.0 } else { 0.0 }];
        let u = unit(cross(base, n));
        let v = cross(n, u);
        return vec![dot(u, face.at), dot(v, face.at)];
    }
    if let Some(ax) = face.axis {
        let d = unit(ax.d);
        let r = [face.at[0] - ax.o[0], face.at[1] - ax.o[1], face.at[2] - ax.o[2]];
        let z = if d[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        let u = unit(cross(z, d));
        let v = cross(d, u);
        return vec![dot(r, d), js::atan2(dot(r, v), dot(r, u))];
    }
    face.at.to_vec()
}

/// `before(a, b)`: the first coordinate where two places differ (0 when they are the same).
pub fn before(a: &[f64], b: &[f64]) -> f64 {
    for i in 0..a.len() {
        let y = b.get(i).copied().unwrap_or(f64::NAN);
        if (a[i] - y).abs() > 1e-4 {
            return a[i] - y;
        }
    }
    0.0
}

/// `setLines(faces, adj, order)`: gives `line` to the pieces of every split face. `faces` = records `{ name, at, n?, axis? }`;
/// `adj[i]` = the indices of the faces that share an edge with face `i`. Records of faces that are whole are left alone.
pub fn set_lines(faces: &mut [FaceRec], adj: &[Vec<usize>], order: &Order) {
    // name → the indices of its pieces (in order)
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for (i, f) in faces.iter().enumerate() {
        let Some(name) = f.name.as_deref() else { continue };
        if name.is_empty() || name == "?" {
            continue;
        }
        match groups.iter_mut().find(|(n, _)| n == name) {
            Some((_, p)) => p.push(i),
            None => groups.push((name.to_string(), vec![i])),
        }
    }
    for (name, pieces) in groups {
        if pieces.len() < 2 {
            continue;
        }
        let parent = step_of(&name, order);
        // per piece: step → the names of that later step's faces it borders
        let mut by: Vec<Vec<(i64, BTreeSet<String>)>> = Vec::with_capacity(pieces.len());
        for &i in &pieces {
            let mut m: Vec<(i64, BTreeSet<String>)> = Vec::new();
            for &j in adj.get(i).map(Vec::as_slice).unwrap_or(&[]) {
                let Some(nm) = faces.get(j).and_then(|f| f.name.as_deref()) else { continue };
                if nm.is_empty() || nm == "?" || nm == name {
                    continue;
                }
                let s = step_of(nm, order);
                if s <= parent {
                    continue;
                }
                match m.iter_mut().find(|(st, _)| *st == s) {
                    Some((_, set)) => {
                        set.insert(nm.to_string());
                    }
                    None => m.push((s, BTreeSet::from([nm.to_string()]))),
                }
            }
            by.push(m);
        }
        let mut steps: Vec<i64> = Vec::new();
        for m in &by {
            for (s, _) in m {
                if !steps.contains(s) {
                    steps.push(*s);
                }
            }
        }
        steps.retain(|s| by.iter().filter(|m| m.iter().any(|(st, _)| st == s)).count() > 1);
        steps.sort_unstable();
        if steps.is_empty() {
            continue;
        }
        // per step: the names shared by every piece that borders that step
        let shared: Vec<(i64, BTreeSet<String>)> = steps
            .iter()
            .map(|&s| {
                let with: Vec<&BTreeSet<String>> =
                    by.iter().filter_map(|m| m.iter().find(|(st, _)| *st == s).map(|(_, set)| set)).collect();
                let first = with.first().cloned().cloned().unwrap_or_default();
                let inter: BTreeSet<String> = first.into_iter().filter(|n| with.iter().all(|set| set.contains(n))).collect();
                (s, inter)
            })
            .collect();
        let mut lines: Vec<Option<String>> = by
            .iter()
            .map(|m| {
                let mut chain: Vec<String> = Vec::new();
                for (s, sh) in &shared {
                    let Some((_, names)) = m.iter().find(|(st, _)| st == s) else { continue };
                    let own: Vec<&String> = names.iter().filter(|n| !sh.contains(*n)).collect();
                    let pick = if own.is_empty() { names.iter().next() } else { own.into_iter().min_by(|a, b| js::cmp16(a, b)) };
                    if let Some(p) = pick {
                        chain.push(p.clone());
                    }
                }
                if chain.is_empty() { None } else { Some(format!("{name}/{}", chain.join("/"))) }
            })
            .collect();
        // pieces still reading alike get their ordinal by where they sit
        let mut alike: Vec<(String, Vec<usize>)> = Vec::new();
        for (k, l) in lines.iter().enumerate() {
            if let Some(l) = l {
                match alike.iter_mut().find(|(s, _)| s == l) {
                    Some((_, g)) => g.push(k),
                    None => alike.push((l.clone(), vec![k])),
                }
            }
        }
        for (_, g) in alike {
            if g.len() < 2 {
                continue;
            }
            let mut ord: Vec<(usize, Vec<f64>)> = g.iter().map(|&k| (k, place(&faces[pieces[k]]))).collect();
            ord.sort_by(|a, b| before(&a.1, &b.1).partial_cmp(&0.0).unwrap_or(core::cmp::Ordering::Equal));
            for (n, (k, _)) in ord.iter().enumerate() {
                if let Some(l) = lines.get_mut(*k).and_then(|x| x.as_mut()) {
                    l.push_str(&format!("/#{}", n + 1));
                }
            }
        }
        for (k, &i) in pieces.iter().enumerate() {
            if let Some(Some(l)) = lines.get(k) {
                if let Some(f) = faces.get_mut(i) {
                    f.line = Some(l.clone());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_scores_by_how_much_it_answers() {
        assert_eq!(line_score(None, Some("f1.end/f2.side")), 1.0);
        assert_eq!(line_score(Some("f1.end/f2.side"), None), 0.0);
        assert_eq!(line_score(Some("f1.end/f2.side"), Some("f1.end/f2.side")), 6.0);
        // the reference's segments are all on the record's line, which has another segment too
        assert_eq!(line_score(Some("f1.end/f2.side"), Some("f1.end/f2.side/f3.side")), 3.5);
        // both contain the other's segments, but their ordinals differ (none on the reference, #2 on the record)
        assert_eq!(line_score(Some("f1.end/f2.side/f3.side"), Some("f1.end/f2.side/f3.side/#2")), 4.0);
        // the reference's segments are all on the record's line
        assert_eq!(line_score(Some("f1.end/f2.side"), Some("f1.end/f2.side/f3.side/#2")), 3.0);
        // the record's line is a part of the reference's (same ordinal: none on either)
        assert_eq!(line_score(Some("f1.end/f2.side/f3.side"), Some("f1.end/f2.side")), 2.5);
        // nothing shared
        assert_eq!(line_score(Some("f1.end/f2.side"), Some("f1.end/f9.side")), 0.0);
    }

    fn face(name: &str, at: [f64; 3], n: [f64; 3]) -> FaceRec {
        FaceRec {
            name: Some(name.into()),
            ty: "plane".into(),
            area: 1.0,
            at,
            n: Some(n),
            o: Some(at),
            axis: None,
            r: None,
            surf: None,
            was: None,
            split: false,
            line: None,
        }
    }

    #[test]
    fn set_lines_names_the_pieces_of_a_split_face() {
        let order = order_of(&serde_json::json!({"features": [{"id": "f1"}, {"id": "f2"}]}));
        assert_eq!(step_of("f1.end", &order), 0);
        // a line names its later steps after a slash, which the feature-id rule does not read
        assert_eq!(step_of("f1.end/f2.side:l1", &order), 0);
        assert_eq!(step_of("f2.side:l1", &order), 1);
        assert_eq!(step_of("plain", &order), -1);
        // one face (f1.end) split into two pieces by a later cut (f2), each piece bordering one side of the cut
        let mut faces = vec![
            face("f1.end", [0.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            face("f1.end", [10.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            face("f2.side:l1", [0.0, 1.0, 0.0], [0.0, 1.0, 0.0]),
            face("f2.side:l2", [10.0, 1.0, 0.0], [0.0, 1.0, 0.0]),
        ];
        let adj = vec![vec![2], vec![3], vec![0], vec![1]];
        set_lines(&mut faces, &adj, &order);
        assert_eq!(faces[0].line.as_deref(), Some("f1.end/f2.side:l1"));
        assert_eq!(faces[1].line.as_deref(), Some("f1.end/f2.side:l2"));
        // a whole face keeps no line
        let mut whole = vec![face("f1.end", [0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), face("f2.side:l1", [0.0, 1.0, 0.0], [0.0, 1.0, 0.0])];
        set_lines(&mut whole, &vec![vec![1], vec![0]], &order);
        assert_eq!(whole[0].line, None);
        // two pieces bordering the same later face read alike and take their ordinal by where they sit
        let mut alike = vec![
            face("f1.end", [10.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            face("f1.end", [0.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            face("f2.side:l1", [0.0, 1.0, 0.0], [0.0, 1.0, 0.0]),
        ];
        set_lines(&mut alike, &vec![vec![2], vec![2], vec![0, 1]], &order);
        assert_eq!(alike[1].line.as_deref(), Some("f1.end/f2.side:l1/#1"));
        assert_eq!(alike[0].line.as_deref(), Some("f1.end/f2.side:l1/#2"));
    }

    #[test]
    fn edge_lines_follow_the_sorted_face_names() {
        let names = ["a".to_string(), "b".to_string()];
        assert_eq!(edge_lines(Some("a"), None, Some("b"), None, &names), None);
        assert_eq!(edge_lines(Some("a"), Some("a/x"), Some("b"), None, &names), Some([Some("a/x".to_string()), None]));
        assert_eq!(
            edge_lines(Some("b"), Some("b/y"), Some("a"), Some("a/x"), &names),
            Some([Some("a/x".to_string()), Some("b/y".to_string())])
        );
    }
}
