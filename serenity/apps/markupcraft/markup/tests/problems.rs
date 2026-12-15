//! `problems-markupcraft.js` against the JS module run under node: the page problems (an image-only failure, a page that
//! failed to draw with its long message cut, the OCR failed/empty pages, other entries ignored) and the overdue tasks
//! (due day, title fallbacks and cut, the assignee name / assistant / none).

use cc_markup::json::stringify;
use cc_markup::problems::*;
use serde_json::Value;

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

#[test]
fn the_page_and_task_problems() {
    let title_of = |id: &str| format!("S-{id}");
    let t = |k: &str, vars: &Value| format!("{k}|{}", stringify(vars));
    let render = want(
        r##"{"s1":{"kind":"image","n":2,"total":5},"s2":{"message":"boomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboom"},"s3":null,"s4":{"kind":"other","message":"x"}}"##,
    );
    let ocr = want(r##"{"s1":"failed","s2":"empty","s3":"other"}"##);
    assert_eq!(
        stringify(&Value::Array(page_problems(&render, &ocr, &title_of, &t))),
        stringify(&want(
            r##"[{"code":"page.image","severity":"warning","text":"render.image_failed|{\"sheet\":\"S-s1\",\"n\":2}","about":[{"kind":"sheet","id":"s1","label":"S-s1"}],"where":{"space":"sheet","sheet":"s1"},"source":{"name":"markupcraft.pages"},"msg":{"key":"render.image_failed","vars":{"sheet":"S-s1","n":2}}},{"code":"page.draw","severity":"error","text":"render.failed|{\"sheet\":\"S-s2\",\"reason\":\"boomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboom\"}","about":[{"kind":"sheet","id":"s2","label":"S-s2"}],"where":{"space":"sheet","sheet":"s2"},"source":{"name":"markupcraft.pages"},"msg":{"key":"render.failed","vars":{"sheet":"S-s2","reason":"boomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboomboom"}}},{"code":"page.draw","severity":"error","text":"render.failed|{\"sheet\":\"S-s4\",\"reason\":\"x\"}","about":[{"kind":"sheet","id":"s4","label":"S-s4"}],"where":{"space":"sheet","sheet":"s4"},"source":{"name":"markupcraft.pages"},"msg":{"key":"render.failed","vars":{"sheet":"S-s4","reason":"x"}}},{"code":"page.ocr.failed","severity":"warning","text":"S-s1: ocr.done.failed|{\"n\":1}","about":[{"kind":"sheet","id":"s1","label":"S-s1"}],"where":{"space":"sheet","sheet":"s1"},"source":{"name":"markupcraft.pages"}},{"code":"page.ocr.empty","severity":"note","text":"S-s2: ocr.done.empty|{\"n\":1}","about":[{"kind":"sheet","id":"s2","label":"S-s2"}],"where":{"space":"sheet","sheet":"s2"},"source":{"name":"markupcraft.pages"}}]"##
        ))
    );
    let markups = want(
        r##"[{"id":"m1","sheet":"s1","text":"Fix door","task":{"state":"Open","due":"2026-12-01","title":"Door fix","assignee":{"name":"Ali"}}},{"id":"m2","sheet":"s2","text":"Overdue thing","task":{"state":"Open","due":"2026-12-20","title":"","assignee":{"kind":"assistant"}}},{"id":"m3","sheet":"s3","text":"Comment only","comment":"from comment","task":{"state":"Open","due":"2026-11-30","assignee":{"name":"","kind":"human"}}},{"id":"m4","sheet":"s1","task":{"state":"Done","due":"2026-01-01","title":"done"}},{"id":"m5","sheet":"s1","text":"no due","task":{"state":"Open"}},{"id":"m6","sheet":"s1","text":"long","task":{"state":"Open","due":"2026-10-01","title":"tttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttt","assignee":null}},{"id":"m7","sheet":"s4","text":"id fallback","task":{"state":"Open","due":"2026-10-02"}}]"##,
    );
    assert_eq!(
        stringify(&Value::Array(task_problems(&markups, &title_of, "2026-12-15", &t))),
        stringify(&want(
            r##"[{"code":"task.overdue","severity":"warning","text":"tasks.problem.overdue|{\"title\":\"Door fix\",\"due\":\"2026-12-01\",\"who\":\"Ali\"}","msg":{"key":"tasks.problem.overdue","vars":{"title":"Door fix","due":"2026-12-01","who":"Ali"}},"about":[{"kind":"markup","id":"m1","label":"S-s1"}],"where":{"space":"sheet","sheet":"s1"},"source":{"name":"markupcraft.tasks"}},{"code":"task.overdue","severity":"warning","text":"tasks.problem.overdue|{\"title\":\"Comment only\",\"due\":\"2026-11-30\",\"who\":\"\"}","msg":{"key":"tasks.problem.overdue","vars":{"title":"Comment only","due":"2026-11-30","who":""}},"about":[{"kind":"markup","id":"m3","label":"S-s3"}],"where":{"space":"sheet","sheet":"s3"},"source":{"name":"markupcraft.tasks"}},{"code":"task.overdue","severity":"warning","text":"tasks.problem.overdue|{\"title\":\"tttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttt\",\"due\":\"2026-10-01\",\"who\":\"\"}","msg":{"key":"tasks.problem.overdue","vars":{"title":"tttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttttt","due":"2026-10-01","who":""}},"about":[{"kind":"markup","id":"m6","label":"S-s1"}],"where":{"space":"sheet","sheet":"s1"},"source":{"name":"markupcraft.tasks"}},{"code":"task.overdue","severity":"warning","text":"tasks.problem.overdue|{\"title\":\"id fallback\",\"due\":\"2026-10-02\",\"who\":\"\"}","msg":{"key":"tasks.problem.overdue","vars":{"title":"id fallback","due":"2026-10-02","who":""}},"about":[{"kind":"markup","id":"m7","label":"S-s4"}],"where":{"space":"sheet","sheet":"s4"},"source":{"name":"markupcraft.tasks"}}]"##
        ))
    );
    assert!(page_problems(&want("{}"), &want("{}"), &title_of, &t).is_empty());
    assert!(task_problems(&want("[]"), &title_of, "2026-12-15", &t).is_empty());
}
