#!/usr/bin/env python3
"""Measure the JS->Rust port gap at 0.16.0 by function-name matching.

For each top-level module app/<name>.js at the target tag:
  - extract module-level functions (function decls + top-level const arrow/function exprs),
    with their line spans (brace counting);
  - convert camelCase -> snake_case and look for a Rust `fn <snake>` in the Rust tree;
  - classify the module as likely browser-UI if DOM/canvas/WebGL markers are dense;
  - emit per-module rows: lines, matched, unmatched, share, and the Rust files that hold matches.

Usage: measure.py <js_app_dir> <rust_tree> <out.json> [--label cadcraft]
"""
import os, re, sys, json

UI_MARKERS = re.compile(r'(document\.|window\.|getContext|WebGL|OffscreenCanvas|requestAnimationFrame|Path2D|addEventListener|HTMLElement|createElement|localStorage|indexedDB|navigator\.|CanvasRenderingContext|devicePixelRatio)')

def camel_to_snake(name):
    s = re.sub(r'([a-z0-9])([A-Z])', r'\1_\2', name)
    s = re.sub(r'([A-Z]+)([A-Z][a-z])', r'\1_\2', s)
    return s.lower()

def rust_fn_index(rust_tree):
    idx = {}
    for root, dirs, files in os.walk(rust_tree):
        if '/target/' in root + '/' or '/.git/' in root + '/':
            continue
        for f in files:
            if not f.endswith('.rs'):
                continue
            p = os.path.join(root, f)
            try:
                src = open(p, errors='ignore').read()
            except Exception:
                continue
            rel = os.path.relpath(p, rust_tree)
            for m in re.finditer(r'^\s*(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)', src, re.M):
                idx.setdefault(m.group(1), set()).add(rel)
    return idx

def js_functions(lines):
    # returns list of (name, start_line, span_lines)
    pat_fn = re.compile(r'^(?:export\s+)?(?:async\s+)?function\s+([A-Za-z_$][\w$]*)\s*\(')
    pat_arrow = re.compile(r'^(?:export\s+)?(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*=\s*(?:async\s*)?(?:function\s*\(|\([^)]*\)\s*=>|\([^)]*\)\s*=>|\(\s*\))')
    n = len(lines)
    out = []
    i = 0
    while i < n:
        m = pat_fn.match(lines[i]) or pat_arrow.match(lines[i])
        if m:
            name = m.group(1)
            depth = 0
            started = False
            j = i
            while j < n:
                for ch in lines[j]:
                    if ch == '{':
                        depth += 1
                        started = True
                    elif ch == '}':
                        depth -= 1
                if started and depth <= 0:
                    break
                if not started and j > i:
                    break
                j += 1
            out.append((name, i + 1, j - i + 1))
            i = j + 1
        else:
            i += 1
    return out

def measure(js_app, rust_tree, label):
    idx = rust_fn_index(rust_tree)
    rows = []
    for f in sorted(os.listdir(js_app)):
        if not f.endswith('.js'):
            continue
        mod = f[:-3]
        path = os.path.join(js_app, f)
        text = open(path, errors='ignore').read()
        lines = text.splitlines()
        funcs = js_functions(lines)
        total = sum(l for _, _, l in funcs)
        if total == 0:
            continue
        matched = 0
        same = 0
        matched_rust = set()
        unmatched = []
        for name, start, ln in funcs:
            sn = camel_to_snake(name)
            hits = idx.get(sn)
            if hits:
                matched += ln
                if any(os.path.basename(h) == mod + '.rs' for h in hits):
                    same += ln
                matched_rust.update(hits)
                continue
            # short names: <= 12 chars are "unconfirmed" when matched, but here unmatched
            unmatched.append((ln, name, start))
        ui_hits = len(UI_MARKERS.findall(text))
        ui = ui_hits >= 5 and (ui_hits / max(len(lines), 1)) > 0.005
        rows.append({
            'module': mod,
            'js_lines': len(lines),
            'funcs': len(funcs),
            'logic_lines': total,
            'matched_lines': matched,
            'same_module_lines': same,
            'unmatched_lines': total - matched,
            'share': round(matched / total, 3) if total else 0.0,
            'ui': ui,
            'ui_markers': ui_hits,
            'rust_files': sorted(matched_rust)[:8],
            'unmatched_top': [{'fn': n, 'lines': l, 'line': s} for l, n, s in sorted(unmatched, reverse=True)[:8]],
        })
    return {'app': label, 'rust_tree': rust_tree, 'rows': rows}

def summarize(res):
    rows = res['rows']
    logic = [r for r in rows if not r['ui']]
    ui = [r for r in rows if r['ui']]
    def agg(rs):
        tl = sum(r['logic_lines'] for r in rs)
        ml = sum(r['matched_lines'] for r in rs)
        sm = sum(r['same_module_lines'] for r in rs)
        return dict(modules=len(rs), logic_lines=tl, matched=ml, same_module=sm,
                    unmatched=tl - ml, share=round(ml / tl, 3) if tl else 0)
    return {'logic': agg(logic), 'ui': agg(ui), 'all': agg(rows)}

if __name__ == '__main__':
    js_app, rust_tree, out = sys.argv[1], sys.argv[2], sys.argv[3]
    label = sys.argv[4] if len(sys.argv) > 4 else os.path.basename(js_app.rstrip('/'))
    res = measure(js_app, rust_tree, label)
    res['summary'] = summarize(res)
    json.dump(res, open(out, 'w'), indent=1)
    s = res['summary']
    print(label, 'logic:', s['logic'], 'ui:', s['ui'], 'all:', s['all'])
