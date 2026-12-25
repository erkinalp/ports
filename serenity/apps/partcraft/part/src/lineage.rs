//! lineage.js — the parts of MW.946 that the mesh kernel's `findEdge` needs: how well a face's or an edge's line answers a
//! reference's, and the lines an edge carries (one per face, in the order of its sorted face names).
//!
//! Ported here: [`line_score`], [`edge_score`], [`edge_lines`] and the `parse` they share. Not yet ported (the rest of
//! lineage.js): `orderOf`, `stepOf`, `place`, `before`, `setLines` (which gives the pieces of a split face their `line`),
//! `edgeLines`' callers' `was` tracking in `meshfaces.js` (a Merge faces surface) and the stored references'
//! `restoreLines`/`checkRefs`/`walkRefs` helpers. Until `setLines` lands, face records carry no `line` and edge records no
//! `lines`, so a reference without `lines` scores as before (the nearest edge with the same two face names); a reference
//! that carries `lines` matches only records whose face lines are known.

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
