//! NEWTEMPLATE and -NEWTEMPLATE (new-template-cmd.js, CadCraft 0.16.0 MW.1111): a drawing of your own as the template
//! every new drawing starts from. The rules and the store are `cc_cad_geom::newtemplate`; the host does the keeping
//! (`Host::new_template`), so a window with a dialog shows it for NEWTEMPLATE and a host with none still takes the
//! words of -NEWTEMPLATE.

use cc_cad_geom::newtemplate::TemplateMode;

use crate::engine::{Ctx, Opts, R, Reply};
use crate::input::{Def, Opt};

/// NEWTEMPLATE: the dialog.
pub async fn newtemplate(c: Ctx) -> R {
    if !c.sh().host.borrow().has_new_template() {
        c.print(&c.t("newtemplate.unavailable"));
        return Ok(());
    }
    c.sh().host.borrow_mut().new_template(TemplateMode::Dialog);
    Ok(())
}

/// -NEWTEMPLATE: the same by words, Use, File, None, Show (Enter is Show).
pub async fn newtemplate_words(c: Ctx) -> R {
    if !c.sh().host.borrow().has_new_template() {
        c.print(&c.t("newtemplate.unavailable"));
        return Ok(());
    }
    let word = |key: &str, k: &str, en: &str| Opt { key: key.into(), label: c.t(k), en: Some(en.into()), hidden: false };
    let options = vec![
        word("U", "newtemplate.opt.use", "Use"),
        word("F", "newtemplate.opt.file", "File"),
        word("N", "newtemplate.opt.none", "None"),
        word("S", "newtemplate.opt.show", "Show"),
    ];
    let k = c.keyword(c.t("newtemplate.prompt"), Opts { options, default: Some(Def::Str("S".into())), ..Opts::default() }).await?;
    let key = match &k {
        Reply::Opt(o) | Reply::Str(o) => o.as_str(),
        _ => "S",
    };
    let mode = match key {
        "U" => TemplateMode::Use,
        "F" => TemplateMode::File,
        "N" => TemplateMode::None,
        _ => TemplateMode::Show,
    };
    c.sh().host.borrow_mut().new_template(mode);
    Ok(())
}
