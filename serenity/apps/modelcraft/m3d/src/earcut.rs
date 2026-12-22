//! app/earcut.js — polygon-with-holes triangulation for ModelCraft faces, after mapbox/earcut (ISC, © Mapbox 2016):
//! holes bridged into the outer ring, ear clipping, local self-intersection curing and split along a valid diagonal.
//! Ported from `modelcraft-v0.14.0/app/earcut.js` (the z-order hash is left out there and here).

#[derive(Clone)]
struct Node {
    i: usize,
    x: f64,
    y: f64,
    prev: usize,
    next: usize,
    steiner: bool,
}
fn create(nodes: &mut Vec<Node>, i: usize, x: f64, y: f64) -> usize {
    let idx = nodes.len();
    nodes.push(Node { i, x, y, prev: idx, next: idx, steiner: false });
    idx
}
fn remove(nodes: &mut [Node], p: usize) {
    let (pv, nx) = (nodes[p].prev, nodes[p].next);
    nodes[pv].next = nx;
    nodes[nx].prev = pv;
}
fn insert(nodes: &mut Vec<Node>, i: usize, x: f64, y: f64, last: Option<usize>) -> usize {
    let p = create(nodes, i, x, y);
    match last {
        None => p,
        Some(l) => {
            let nx = nodes[l].next;
            nodes[p].next = nx;
            nodes[p].prev = l;
            nodes[nx].prev = p;
            nodes[l].next = p;
            p
        }
    }
}
fn signed_area(data: &[f64], start: usize, end: usize, dim: usize) -> f64 {
    let mut sum = 0.0;
    let mut i = start;
    let mut j = end - dim;
    while i < end {
        sum += (data[j] - data[i]) * (data[i + 1] + data[j + 1]);
        j = i;
        i += dim;
    }
    sum
}
fn linked_list(nodes: &mut Vec<Node>, data: &[f64], start: usize, end: usize, dim: usize, clockwise: bool, hole: bool) -> Option<usize> {
    let mut last: Option<usize> = None;
    if clockwise == (signed_area(data, start, end, dim) > 0.0) {
        let mut i = start;
        while i < end {
            last = Some(insert(nodes, i / dim, data[i], data[i + 1], last));
            i += dim;
        }
    } else {
        let mut i = end;
        while i >= start + dim {
            i -= dim;
            last = Some(insert(nodes, i / dim, data[i], data[i + 1], last));
        }
    }
    if let Some(l) = last {
        if equals(nodes, l, nodes[l].next) {
            let nx = nodes[l].next;
            remove(nodes, l);
            last = Some(nx);
        }
    }
    if hole && let Some(l) = last {
        if nodes[l].next == l {
            nodes[l].steiner = true;
        }
    }
    last
}
fn equals(nodes: &[Node], a: usize, b: usize) -> bool {
    nodes[a].x == nodes[b].x && nodes[a].y == nodes[b].y
}
fn area(nodes: &[Node], a: usize, b: usize, c: usize) -> f64 {
    (nodes[b].y - nodes[a].y) * (nodes[c].x - nodes[b].x) - (nodes[b].x - nodes[a].x) * (nodes[c].y - nodes[b].y)
}
fn filter_points(nodes: &mut Vec<Node>, start: Option<usize>, end: Option<usize>) -> Option<usize> {
    let Some(mut p) = start else { return None };
    let mut end = end.unwrap_or(p);
    let mut again;
    loop {
        if !tick() {
            break;
        }
        again = false;
        if !nodes[p].steiner && (equals(nodes, p, nodes[p].next) || area(nodes, nodes[p].prev, p, nodes[p].next) == 0.0) {
            let pv = nodes[p].prev;
            remove(nodes, p);
            p = pv;
            end = pv;
            if p == nodes[p].next {
                break;
            }
            again = true;
        } else {
            p = nodes[p].next;
        }
        if !(again || p != end) {
            break;
        }
    }
    Some(end)
}
fn point_in_triangle(ax: f64, ay: f64, bx: f64, by: f64, cx: f64, cy: f64, px: f64, py: f64) -> bool {
    (cx - px) * (ay - py) >= (ax - px) * (cy - py)
        && (ax - px) * (by - py) >= (bx - px) * (ay - py)
        && (bx - px) * (cy - py) >= (cx - px) * (by - py)
}
fn is_ear(nodes: &[Node], ear: usize) -> bool {
    let (a, b, c) = (nodes[ear].prev, ear, nodes[ear].next);
    if area(nodes, a, b, c) >= 0.0 {
        return false;
    }
    let (ax, bx, cx) = (nodes[a].x, nodes[b].x, nodes[c].x);
    let (ay, by, cy) = (nodes[a].y, nodes[b].y, nodes[c].y);
    let x0 = ax.min(bx).min(cx);
    let y0 = ay.min(by).min(cy);
    let x1 = ax.max(bx).max(cx);
    let y1 = ay.max(by).max(cy);
    let mut p = nodes[c].next;
    while p != a {
        if !tick() {
            return false;
        }
        if nodes[p].x >= x0
            && nodes[p].x <= x1
            && nodes[p].y >= y0
            && nodes[p].y <= y1
            && !(ax == nodes[p].x && ay == nodes[p].y)
            && point_in_triangle(ax, ay, bx, by, cx, cy, nodes[p].x, nodes[p].y)
            && area(nodes, nodes[p].prev, p, nodes[p].next) >= 0.0
        {
            return false;
        }
        p = nodes[p].next;
    }
    true
}
fn sign(n: f64) -> i32 {
    if n > 0.0 {
        1
    } else if n < 0.0 {
        -1
    } else {
        0
    }
}
fn on_segment(nodes: &[Node], p: usize, q: usize, r: usize) -> bool {
    nodes[q].x <= nodes[p].x.max(nodes[r].x)
        && nodes[q].x >= nodes[p].x.min(nodes[r].x)
        && nodes[q].y <= nodes[p].y.max(nodes[r].y)
        && nodes[q].y >= nodes[p].y.min(nodes[r].y)
}
fn intersects(nodes: &[Node], p1: usize, q1: usize, p2: usize, q2: usize) -> bool {
    let o1 = sign(area(nodes, p1, q1, p2));
    let o2 = sign(area(nodes, p1, q1, q2));
    let o3 = sign(area(nodes, p2, q2, p1));
    let o4 = sign(area(nodes, p2, q2, q1));
    if o1 != o2 && o3 != o4 {
        return true;
    }
    if o1 == 0 && on_segment(nodes, p1, p2, q1) {
        return true;
    }
    if o2 == 0 && on_segment(nodes, p1, q2, q1) {
        return true;
    }
    if o3 == 0 && on_segment(nodes, p2, p1, q2) {
        return true;
    }
    if o4 == 0 && on_segment(nodes, p2, q1, q2) {
        return true;
    }
    false
}
fn intersects_polygon(nodes: &[Node], a: usize, b: usize) -> bool {
    let mut p = a;
    loop {
        if !tick() {
            break;
        }
        if nodes[p].i != nodes[a].i
            && nodes[nodes[p].next].i != nodes[a].i
            && nodes[p].i != nodes[b].i
            && nodes[nodes[p].next].i != nodes[b].i
            && intersects(nodes, p, nodes[p].next, a, b)
        {
            return true;
        }
        p = nodes[p].next;
        if p == a {
            break;
        }
    }
    false
}
fn locally_inside(nodes: &[Node], a: usize, b: usize) -> bool {
    if area(nodes, nodes[a].prev, a, nodes[a].next) < 0.0 {
        area(nodes, a, b, nodes[a].next) >= 0.0 && area(nodes, a, nodes[a].prev, b) >= 0.0
    } else {
        area(nodes, a, b, nodes[a].prev) < 0.0 || area(nodes, a, nodes[a].next, b) < 0.0
    }
}
fn middle_inside(nodes: &[Node], a: usize, b: usize) -> bool {
    let mut p = a;
    let mut inside = false;
    let px = (nodes[a].x + nodes[b].x) / 2.0;
    let py = (nodes[a].y + nodes[b].y) / 2.0;
    loop {
        if !tick() {
            break;
        }
        let nx = nodes[p].next;
        if ((nodes[p].y > py) != (nodes[nx].y > py))
            && nodes[nx].y != nodes[p].y
            && (px < (nodes[nx].x - nodes[p].x) * (py - nodes[p].y) / (nodes[nx].y - nodes[p].y) + nodes[p].x)
        {
            inside = !inside;
        }
        p = nx;
        if p == a {
            break;
        }
    }
    inside
}
fn is_valid_diagonal(nodes: &[Node], a: usize, b: usize) -> bool {
    nodes[nodes[a].next].i != nodes[b].i
        && nodes[nodes[a].prev].i != nodes[b].i
        && !intersects_polygon(nodes, a, b)
        && ((locally_inside(nodes, a, b)
            && locally_inside(nodes, b, a)
            && middle_inside(nodes, a, b)
            && (area(nodes, nodes[a].prev, a, nodes[b].prev) != 0.0 || area(nodes, a, nodes[b].prev, b) != 0.0))
            || (equals(nodes, a, b)
                && area(nodes, nodes[a].prev, a, nodes[a].next) > 0.0
                && area(nodes, nodes[b].prev, b, nodes[b].next) > 0.0))
}
fn split_polygon(nodes: &mut Vec<Node>, a: usize, b: usize) -> usize {
    let (ai, ax, ay) = (nodes[a].i, nodes[a].x, nodes[a].y);
    let (bi, bx, by) = (nodes[b].i, nodes[b].x, nodes[b].y);
    let a2 = create(nodes, ai, ax, ay);
    let b2 = create(nodes, bi, bx, by);
    let an = nodes[a].next;
    let bp = nodes[b].prev;
    nodes[a].next = b;
    nodes[b].prev = a;
    nodes[a2].next = an;
    nodes[an].prev = a2;
    nodes[b2].next = a2;
    nodes[a2].prev = b2;
    nodes[bp].next = b2;
    nodes[b2].prev = bp;
    b2
}
fn cure_local_intersections(nodes: &mut Vec<Node>, start: usize, triangles: &mut Vec<usize>) -> Option<usize> {
    let mut p = start;
    let mut start = start;
    loop {
        if !tick() {
            break;
        }
        let a = nodes[p].prev;
        let b = nodes[nodes[p].next].next;
        if !equals(nodes, a, b) && intersects(nodes, a, p, nodes[p].next, b) && locally_inside(nodes, a, b) && locally_inside(nodes, b, a) {
            triangles.push(nodes[a].i);
            triangles.push(nodes[p].i);
            triangles.push(nodes[b].i);
            let nx = nodes[p].next;
            remove(nodes, p);
            remove(nodes, nx);
            p = b;
            start = b;
        }
        p = nodes[p].next;
        if p == start {
            break;
        }
    }
    filter_points(nodes, Some(p), None)
}
fn split_earcut(nodes: &mut Vec<Node>, start: usize, triangles: &mut Vec<usize>) {
    let mut a = start;
    loop {
        if !tick() {
            return;
        }
        let mut b = nodes[nodes[a].next].next;
        while b != nodes[a].prev {
            if !tick() {
                return;
            }
            if nodes[a].i != nodes[b].i && is_valid_diagonal(nodes, a, b) {
                let mut c = split_polygon(nodes, a, b);
                let aa = nodes[a].next;
                a = filter_points(nodes, Some(a), Some(aa)).unwrap_or(a);
                let cn = nodes[c].next;
                c = filter_points(nodes, Some(c), Some(cn)).unwrap_or(c);
                earcut_linked(nodes, Some(a), triangles, 0);
                earcut_linked(nodes, Some(c), triangles, 0);
                return;
            }
            b = nodes[b].next;
        }
        a = nodes[a].next;
        if a == start {
            break;
        }
    }
}
fn earcut_linked(nodes: &mut Vec<Node>, ear: Option<usize>, triangles: &mut Vec<usize>, pass: i32) {
    let Some(mut ear) = ear else { return };
    let mut stop = ear;
    while nodes[ear].prev != nodes[ear].next {
        if !tick() {
            break;
        }
        let prev = nodes[ear].prev;
        let next = nodes[ear].next;
        if is_ear(nodes, ear) {
            triangles.push(nodes[prev].i);
            triangles.push(nodes[ear].i);
            triangles.push(nodes[next].i);
            remove(nodes, ear);
            ear = nodes[next].next;
            stop = nodes[next].next;
            continue;
        }
        ear = next;
        if ear == stop {
            if pass == 0 {
                let f = filter_points(nodes, Some(ear), None);
                earcut_linked(nodes, f, triangles, 1);
            } else if pass == 1 {
                let f = filter_points(nodes, Some(ear), None);
                let e2 = f.and_then(|x| cure_local_intersections(nodes, x, triangles));
                earcut_linked(nodes, e2, triangles, 2);
            } else if pass == 2 {
                split_earcut(nodes, ear, triangles);
            }
            break;
        }
    }
}
std::thread_local! {
    /// ring steps left in the current `earcut` call (see [`work_budget`])
    static LEFT: core::cell::Cell<u64> = const { core::cell::Cell::new(u64::MAX) };
}

/// One step of a walk round a ring; false once the call's budget is spent.
#[inline]
fn tick() -> bool {
    LEFT.with(|l| {
        let v = l.get();
        if v == 0 {
            return false;
        }
        l.set(v - 1);
        true
    })
}

/// Ring steps one call may take: 64 (n + 16)^2, far above what clipping a real face takes (at most about n^2 steps).
/// Spec gap: a self-crossing face with NaN-split corners can leave a ring that no longer passes its start (the JS
/// spins there forever; fuzz m3d_tools `timeout-follow.bin`); here every walk stops once the budget is spent and the
/// face keeps the triangles made so far.
fn work_budget(n: usize) -> u64 {
    let n = u64::try_from(n).unwrap_or(u64::MAX).saturating_add(16);
    n.saturating_mul(n).saturating_mul(64)
}

pub fn earcut(data: &[f64], hole_indices: &[usize]) -> Vec<usize> {
    LEFT.with(|l| l.set(work_budget(data.len() / 2)));
    let mut nodes: Vec<Node> = Vec::new();
    let dim = 2usize;
    let outer_len = if hole_indices.is_empty() { data.len() } else { hole_indices[0] * dim };
    let mut outer = linked_list(&mut nodes, data, 0, outer_len, dim, true, false);
    let mut triangles = Vec::new();
    match outer {
        None => return triangles,
        Some(o) if nodes[o].next == nodes[o].prev => return triangles,
        _ => {}
    }
    if !hole_indices.is_empty() {
        let mut queue: Vec<usize> = Vec::new();
        for i in 0..hole_indices.len() {
            let start = hole_indices[i] * dim;
            let end = if i + 1 < hole_indices.len() { hole_indices[i + 1] * dim } else { data.len() };
            if let Some(list) = linked_list(&mut nodes, data, start, end, dim, false, true) {
                queue.push(get_leftmost(&nodes, list));
            }
        }
        // sort holes by their leftmost point
        queue.sort_by(|a, b| {
            let la = get_leftmost(&nodes, *a);
            let lb = get_leftmost(&nodes, *b);
            nodes[la]
                .x
                .partial_cmp(&nodes[lb].x)
                .unwrap_or(core::cmp::Ordering::Equal)
                .then(nodes[la].y.partial_cmp(&nodes[lb].y).unwrap_or(core::cmp::Ordering::Equal))
        });
        for h in queue {
            if let Some(oo) = outer {
                outer = Some(eliminate_hole(&mut nodes, h, oo));
            }
        }
    }
    earcut_linked(&mut nodes, outer, &mut triangles, 0);
    triangles
}
fn get_leftmost(nodes: &[Node], start: usize) -> usize {
    let mut p = start;
    let mut left = start;
    loop {
        if !tick() {
            break;
        }
        if nodes[p].x < nodes[left].x || (nodes[p].x == nodes[left].x && nodes[p].y < nodes[left].y) {
            left = p;
        }
        p = nodes[p].next;
        if p == start {
            break;
        }
    }
    left
}
fn eliminate_hole(nodes: &mut Vec<Node>, hole: usize, outer: usize) -> usize {
    let Some(bridge) = find_hole_bridge(nodes, hole, outer) else { return outer };
    let bridge_reverse = split_polygon(nodes, bridge, hole);
    let bn = nodes[bridge_reverse].next;
    filter_points(nodes, Some(bridge_reverse), Some(bn));
    let bnext = nodes[bridge].next;
    filter_points(nodes, Some(bridge), Some(bnext)).unwrap_or(bridge)
}
fn find_hole_bridge(nodes: &[Node], hole: usize, outer: usize) -> Option<usize> {
    let mut p = outer;
    let hx = nodes[hole].x;
    let hy = nodes[hole].y;
    let mut qx = f64::NEG_INFINITY;
    let mut m: Option<usize> = None;
    if equals(nodes, hole, p) {
        return Some(p);
    }
    loop {
        if !tick() {
            break;
        }
        if equals(nodes, hole, nodes[p].next) {
            return Some(nodes[p].next);
        }
        let nx = nodes[p].next;
        if hy <= nodes[p].y && hy >= nodes[nx].y && nodes[nx].y != nodes[p].y {
            let x = nodes[p].x + (hy - nodes[p].y) * (nodes[nx].x - nodes[p].x) / (nodes[nx].y - nodes[p].y);
            if x <= hx && x > qx {
                qx = x;
                m = Some(if nodes[p].x < nodes[nx].x { p } else { nx });
                if x == hx {
                    return m;
                }
            }
        }
        p = nx;
        if p == outer {
            break;
        }
    }
    let mut m = m?;
    let stop = m;
    let mx = nodes[m].x;
    let my = nodes[m].y;
    let mut tan_min = f64::INFINITY;
    p = m;
    loop {
        if !tick() {
            break;
        }
        let nx = nodes[p].next;
        if hx >= nodes[p].x && nodes[p].x >= mx && hx != nodes[p].x {
            let (x1, x2) = if hy < my { (hx, qx) } else { (qx, hx) };
            if point_in_triangle(x1, hy, mx, my, x2, hy, nodes[p].x, nodes[p].y) {
                let tan = (hy - nodes[p].y).abs() / (hx - nodes[p].x);
                let sector = area(nodes, nodes[m].prev, m, nodes[p].prev) < 0.0 && area(nodes, nodes[p].next, m, nodes[m].next) < 0.0;
                if locally_inside(nodes, p, hole)
                    && (tan < tan_min || (tan == tan_min && (nodes[p].x > nodes[m].x || (nodes[p].x == nodes[m].x && sector))))
                {
                    m = p;
                    tan_min = tan;
                }
            }
        }
        p = nx;
        if p == stop {
            break;
        }
    }
    Some(m)
}
