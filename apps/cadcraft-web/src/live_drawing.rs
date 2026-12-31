//! The account host can request one typed operation on a drawing. No macros,
//! paths, entity text or arbitrary engine parameters cross it. PDF import
//! accepts only the host's bounded source bytes and typed placement options.
use cadcraft_engine::{
    DocState,
    doc::{EntityKind, Space},
};
use serde_json::{Value, json};

const MAX_BYTES: usize = 16 * 1024 * 1024;
pub(crate) const MAX_ENCODED: usize = MAX_BYTES.div_ceil(3) * 4;

fn pdf_ready(d: &DocState, a: &Value) -> bool {
    d.path.is_none()
        && !d.is_dirty()
        && d.undo.is_empty()
        && d.redo.is_empty()
        && d.doc.entity_count() == 0
        && a["page"].as_u64().is_some_and(|p| (1..=1000).contains(&p))
        && a["scale"].as_f64().is_some_and(|n| (1e-6..=1e6).contains(&n))
        && a.get("expectedSizeMm").is_none_or(|v| {
            v.as_array().is_some_and(|pair| pair.len() == 2 && pair.iter().all(|n| n.as_f64().is_some_and(|size| (1e-6..=1e9).contains(&size))))
        })
        && ["text", "fills", "lineweights"].iter().all(|key| a[*key].is_boolean())
        && a["data"].as_str().is_some_and(|data| {
            data.starts_with("JVBERi0")
                && data.len() <= MAX_ENCODED
                && data.len().is_multiple_of(4)
                && data.len() / 4 * 3 - (data.len() - data.trim_end_matches('=').len()).min(2) <= MAX_BYTES
        })
}

fn point(v: &Value) -> bool {
    v.as_array().is_some_and(|p| p.len() == 2 && p.iter().all(|n| n.as_f64().is_some_and(|a| a.is_finite() && a.abs() <= 1e9)))
}

fn label(a: &Value) -> bool {
    a.as_str().is_some_and(|s| {
        !s.trim().is_empty()
            && s.len() <= 128
            && !s.contains(['\\', '\u{2028}', '\u{2029}'])
            && !s.contains("%%")
            && !s.contains("%<")
            && !s.contains(">%")
            && !s.chars().any(|ch| {
                ch.is_control() || matches!(ch, '\u{061c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
            })
    })
}

// The caller supplies the original and replacement strings, never an
// instruction to read back the contents of an arbitrary entity.
fn can_replace(d: &DocState, a: &Value) -> bool {
    if !label(&a["text"]) || !label(&a["expected"]) || a["text"] == a["expected"] {
        return false;
    }
    let mut matches = d.doc.model.iter().filter(|e| matches!(&e.kind, EntityKind::Text(t) if Some(t.value.as_str()) == a["expected"].as_str()));
    matches.next().is_some_and(|e| a["handle"] == e.handle.hex()) && matches.next().is_none()
}

pub(crate) fn label_match(result: &Value, expected: &str) -> Option<Value> {
    let matches = result["count"].as_u64()?;
    let first = &result["texts"][0];
    let handle = if matches == 1 && first["text"] == expected && first["type"] == "Text" { Some(first["handle"].as_str()?) } else { None };
    Some(json!({"matches":matches,"handle":handle}))
}

pub(crate) fn command(d: &DocState, id: &str, a: &Value) -> Option<&'static str> {
    let n = a.as_object()?.len();
    // Undo must stay available. Never fold an assistant edit into a user's group.
    if d.space != Space::Model || d.mspace.is_some() || (id != "cad-inspect" && d.undo_ctl.bits() & 9 != 1) {
        return None;
    }
    let pair = || point(&a["p1"]) && point(&a["p2"]);
    match id {
        "cad-inspect" if n == 0 => Some("inspect"),
        "cad-pdf" if n == 6 + usize::from(a.get("expectedSizeMm").is_some()) && pdf_ready(d, a) => Some("pdfimport"),
        // A fresh import is a dirty draft. A reopened file may be checked only
        // while it still represents the saved drawing. Never extend cad-label to saved files.
        "cad-texts" if n == 1 && label(&a["contains"]) && matches!((&d.path, d.is_dirty()), (None, true) | (Some(_), false)) => Some("texts"),
        "cad-label" if n == 3 && d.path.is_none() && d.is_dirty() && can_replace(d, a) => Some("textedit"),
        "cad-line" if n == 1 && a["points"].as_array().is_some_and(|pts| pts.len() == 2 && pts.iter().all(point)) => Some("line"),
        "cad-circle" if n == 2 && point(&a["center"]) && a["radius"].as_f64().is_some_and(|r| r > 0.0 && r <= 1e9) => Some("circle"),
        "cad-rectangle" if n == 2 && pair() => Some("rectang"),
        "cad-dimension" if n == 3 && pair() && point(&a["at"]) => Some("dimlinear"),
        "cad-fit" if n == 0 && d.doc.entity_count() > 0 => Some("zoom.extents"),
        "cad-history" if n == 1 && a["direction"] == "undo" && !d.undo.is_empty() => Some("u"),
        "cad-history" if n == 1 && a["direction"] == "redo" && !d.redo.is_empty() => Some("redo"),
        _ => None,
    }
}

pub(crate) fn describe(d: &DocState) -> Value {
    let store = d.doc.space(&Space::Model);
    let entities: Vec<_> = store
        .into_iter()
        .flat_map(|s| s.iter_rev())
        .take(5)
        .map(|e| {
            let kind = e.kind.type_name();
            match &e.kind {
                EntityKind::Line(l) => json!({"type":kind,"points":[[l.a.x,l.a.y],[l.b.x,l.b.y]]}),
                EntityKind::Circle(c) => json!({"type":kind,"center":[c.center.x,c.center.y],"radius":c.radius}),
                EntityKind::LwPolyline(p) if p.vertices.len() <= 4 => {
                    json!({"type":kind,"closed":p.closed,"points":p.vertices.iter().map(|v|[v.p.x,v.p.y]).collect::<Vec<_>>()})
                }
                EntityKind::Dimension(m) => json!({"type":kind,"p1":[m.p13.x,m.p13.y],"p2":[m.p14.x,m.p14.y]}),
                _ => json!({"type":kind}),
            }
        })
        .collect();
    json!({"entityCount":store.map_or(0,|s|s.len()),"topEntities":entities,"dirty":d.is_dirty(),"canUndo":!d.undo.is_empty(),"canRedo":!d.redo.is_empty()})
}

/// Return only types and measured profile bounds. Never include layer or
/// label strings from a document in a model response.
pub(crate) fn measurements(d: &DocState) -> Value {
    let mut types = std::collections::BTreeMap::new();
    let mut closed = Vec::new();
    let mut total = 0;
    for entity in d.doc.model.iter() {
        *types.entry(entity.kind.type_name()).or_insert(0usize) += 1;
        if matches!(&entity.kind, EntityKind::Circle(_)) || matches!(&entity.kind, EntityKind::LwPolyline(poly) if poly.closed) {
            total += 1;
            if closed.len() < 8 {
                let bounds = cadcraft_engine::doc::entity_bounds(&d.doc, entity, 0);
                if !bounds.is_empty() {
                    closed.push(json!({"type":entity.kind.type_name(),"min":[bounds.min.x,bounds.min.y],"max":[bounds.max.x,bounds.max.y]}));
                }
            }
        }
    }
    json!({"insunits":d.doc.header.i64("INSUNITS", 0),"counts":types,"closedCount":total,"closedBounds":closed})
}

pub(crate) fn pdf_result(result: &Value, scale: f64) -> Option<Value> {
    // Categorise the importer's notes without sending arbitrary PDF strings.
    let warnings = result["warnings"].as_array()?;
    let mentions = |pattern: &str| warnings.iter().any(|note| note.as_str().is_some_and(|s| s.contains(pattern)));
    let mut report = json!({"page":result["page"].as_u64()?, "pages":result["pages"].as_u64()?, "scale":scale,
        "imported":result["imported"].as_u64()?, "warningCount":warnings.len(),
        "standardFont":mentions("text runs using the drawing's Standard font"),
        "omittedContent":mentions("they were left out:"), "approximate":mentions("drawn only approximately:")});
    if let Some(size) = result.get("verifiedSizeMm") {
        let [width, height] = size.as_array()?.as_slice() else { return None };
        report["verifiedSizeMm"] = json!([width.as_f64()?, height.as_f64()?]);
    }
    Some(report)
}

pub(crate) fn pdf_error(message: &str) -> Value {
    let reason = if message.contains("no closed PDF outline matches the requested size") {
        "size"
    } else if message.contains("no editable vector content") {
        "no-vectors"
    } else if message.contains("doesn't exist; the file has") {
        "page"
    } else {
        "invalid"
    };
    json!({"pdfError":reason})
}

#[cfg(test)]
mod tests {
    use super::*;
    use cadcraft_engine::Session;
    #[test]
    fn native_history_and_file() -> Result<(), Box<dyn std::error::Error>> {
        crate::install_test_io();
        let mut s = Session::account_drawing();
        s.new_drawing(true);
        for (id, mut args, count) in [
            ("cad-line", json!({"points":[[0,0],[12,5]]}), 1),
            ("cad-circle", json!({"center":[4,4],"radius":3}), 2),
            ("cad-rectangle", json!({"p1":[0,0],"p2":[12,8]}), 3),
            ("cad-dimension", json!({"p1":[0,0],"p2":[12,0],"at":[6,-2]}), 4),
            ("cad-fit", json!({}), 4),
            ("cad-history", json!({"direction":"undo"}), 3),
            ("cad-history", json!({"direction":"redo"}), 4),
        ] {
            let before = s.state()?.revision;
            let cmd = command(s.state()?, id, &args).ok_or("command rejected")?;
            if id == "cad-history" {
                args = json!({});
            }
            s.execute(cmd, &args)?;
            assert_eq!(describe(s.state()?)["entityCount"], count);
            if id != "cad-fit" {
                assert!(s.state()?.revision > before);
            }
        }
        let summary = describe(s.state()?);
        assert_eq!(summary["topEntities"][2]["radius"], 3.0);
        let (_, bytes) = s.prepare_account_save("Documents/Drawing.dxf")?;
        let mut other = Session::account_drawing();
        other.open_account_drawing(Some("Documents/Drawing.dxf"), &bytes, false)?;
        let read = describe(other.state()?);
        assert_eq!(read["entityCount"], 4);
        assert_eq!(read["topEntities"], summary["topEntities"]);
        assert!(!read.to_string().contains("Drawing.dxf"));
        Ok(())
    }
    #[test]
    fn typed_pdf_import_uses_our_own_plot_and_one_history_step() -> Result<(), Box<dyn std::error::Error>> {
        crate::install_test_io();
        cadcraft_engine::cmd::exchange::set_pdf_import(|bytes, options| cadcraft_io::pdf_read::read_json(bytes, options).map_err(|e| e.to_string()));
        let mut original = Session::account_drawing();
        original.new_drawing(true);
        original.execute("rectang", &json!({"p1":[1,2],"p2":[61,32]}))?;
        let pdf = cadcraft_io::pdf::plot(original.doc()?, &Space::Model, &json!({"fit":false,"scale":1.0}))?;
        let data = cadcraft_engine::cmd::file::base64_encode(&pdf);
        let args = json!({"data":data,"page":1,"scale":2,"text":true,"fills":true,"lineweights":true});
        let mut s = Session::account_drawing();
        s.new_drawing(true);
        for (key, bad) in [
            ("data", json!("not a PDF")),
            ("page", json!(0)),
            ("page", json!(1001)),
            ("scale", json!(0)),
            ("scale", json!(-1)),
            ("text", json!(0)),
            ("fills", Value::Null),
            ("lineweights", json!("yes")),
            ("password", json!("")),
            ("path", json!("other.pdf")),
            ("at", json!([2, 1])),
        ] {
            let mut changed = args.clone();
            changed[key] = bad;
            assert!(command(s.state()?, "cad-pdf", &changed).is_none());
        }
        let id = command(s.state()?, "cad-pdf", &args).ok_or("typed PDF import unavailable")?;
        let mut missing = args.clone();
        missing["page"] = json!(2);
        let before = s.state()?.revision;
        let failure = s.execute(id, &missing).err().ok_or("missing page succeeded")?;
        assert_eq!(pdf_error(&failure.to_string())["pdfError"], "page");
        assert_eq!(s.state()?.revision, before);
        assert!(s.state()?.undo.is_empty());
        let mut guarded = args.clone();
        guarded["expectedSizeMm"] = json!([120, 60]);
        // The printed page is 60 by 30. Applying the print factor again
        // would leave a quarter-size drawing. Reject it before creating history.
        guarded["scale"] = json!(0.5);
        let error = s.execute(id, &guarded).err().ok_or("wrong size imported")?;
        assert_eq!(pdf_error(&error.to_string())["pdfError"], "size");
        assert_eq!(s.state()?.revision, before);
        assert!(s.doc()?.model.is_empty() && s.state()?.undo.is_empty());
        guarded["scale"] = json!(2);
        assert_eq!(command(s.state()?, "cad-pdf", &guarded), Some("pdfimport"));
        let mut native = guarded.clone();
        native.as_object_mut().ok_or("command parameters")?.remove("scale");
        native["printedScale"] = json!("1:2");
        let mut other = Session::account_drawing();
        other.new_drawing(true);
        other.execute(id, &native)?;
        let result = s.execute(id, &guarded)?;
        assert_eq!(measurements(other.state()?), measurements(s.state()?));
        let report = pdf_result(&result, 2.0).ok_or("missing receipt")?;
        assert_eq!(report["pages"], 1);
        let [w, h]: [f64; 2] = serde_json::from_value(report["verifiedSizeMm"].clone())?;
        assert!((w - 120.0).abs() <= 0.05 && (h - 60.0).abs() <= 0.05);
        assert_eq!(report["imported"], s.doc()?.entity_count());
        let geometry = measurements(s.state()?);
        assert_eq!(geometry["insunits"], 4);
        assert_eq!(geometry["closedCount"], 1);
        let count = s.doc()?.entity_count();
        assert!(count > 0);
        assert!(command(s.state()?, "cad-pdf", &args).is_none());
        s.execute("u", &json!({}))?;
        assert_eq!(s.doc()?.entity_count(), 0);
        s.execute("redo", &json!({}))?;
        assert_eq!(s.doc()?.entity_count(), count);
        let (_, bytes) = s.prepare_account_save("Plans/Sample.dxf")?;
        let mut reopened = Session::account_drawing();
        reopened.open_account_drawing(Some("Plans/Sample.dxf"), &bytes, false)?;
        assert_eq!(reopened.doc()?.entity_count(), count);
        let reread = measurements(reopened.state()?);
        assert_eq!(geometry["counts"], reread["counts"]);
        assert_eq!(geometry["closedCount"], reread["closedCount"]);
        Ok(())
    }

    #[test]
    fn verify_saved_label_without_editing_reopened_drawing() -> Result<(), Box<dyn std::error::Error>> {
        crate::install_test_io();
        let mut s = Session::account_drawing();
        s.new_drawing(true);
        s.execute("text", &json!({"at":[0,1],"height":1,"text":"REV B"}))?;
        let path = "Documents/Verified.dxf";
        let (_, bytes) = s.prepare_account_save(path)?;
        let mut saved = Session::account_drawing();
        saved.open_account_drawing(Some(path), &bytes, false)?;
        let query = json!({"contains":"REV B"});
        let id = command(saved.state()?, "cad-texts", &query).ok_or("saved lookup rejected")?;
        let result = label_match(&saved.execute(id, &query)?, "REV B").ok_or("missing label")?;
        assert_eq!(result["matches"], 1);
        assert!(result["handle"].is_string());
        assert!(!saved.state()?.is_dirty());
        let edit = json!({"handle":result["handle"],"expected":"REV B","text":"REV C"});
        assert!(command(saved.state()?, "cad-label", &edit).is_none());
        saved.execute("text", &json!({"at":[0,3],"height":1,"text":"manual change"}))?;
        assert!(command(saved.state()?, "cad-texts", &query).is_none());
        Ok(())
    }

    #[test]
    fn replace_only_one_exact_plain_label_without_returning_text() -> Result<(), Box<dyn std::error::Error>> {
        let mut s = Session::account_drawing();
        s.new_drawing(true);
        s.execute("text", &json!({"at":[0,1],"height":1,"text":"REV A"}))?;
        s.execute("text", &json!({"at":[0,3],"height":1,"text":"REV EXTRA"}))?;
        let query = json!({"contains":"REV A"});
        let id = command(s.state()?, "cad-texts", &query).ok_or("lookup rejected")?;
        let broad = s.execute(id, &json!({"contains":"REV","limit":1}))?;
        assert_eq!(label_match(&broad, "REV"), Some(json!({"matches":2,"handle":null})));
        let list = s.execute(id, &query)?;
        assert_eq!(label_match(&list, "REV"), Some(json!({"matches":1,"handle":null})));
        let result = label_match(&list, "REV A").ok_or("expected a label")?;
        assert!(!result.to_string().contains("REV"));
        let a = json!({"handle":result["handle"],"expected":"REV A","text":"REV B"});
        for (key, bad) in [("handle", "0"), ("expected", "REV EXTRA"), ("text", "x\\Py"), ("text", "%<field>%")] {
            let mut wrong = a.clone();
            wrong[key] = json!(bad);
            assert!(command(s.state()?, "cad-label", &wrong).is_none());
        }
        let edit = command(s.state()?, "cad-label", &a).ok_or("expected edit")?;
        s.execute(edit, &json!({"handle":a["handle"],"text":a["text"]}))?;
        assert_eq!(s.execute(id, &query)?["count"], 0);
        assert!(command(s.state()?, "cad-label", &a).is_none());
        s.execute("u", &json!({}))?;
        assert_eq!(s.execute(id, &query)?["count"], 1);
        s.execute("text", &json!({"at":[0,6],"height":1,"text":"REV A"}))?;
        assert!(command(s.state()?, "cad-label", &a).is_none());
        Ok(())
    }

    #[test]
    fn pdf_notes_return_categories_without_document_text() -> Result<(), Box<dyn std::error::Error>> {
        let raw = json!({"page":2,"pages":3,"imported":19,"warnings":[
            "PDF: drawn only approximately: 1 text runs using the drawing's Standard font",
            "PDF: CADCraft doesn't import these, so they were left out: private details"
        ]});
        let report = pdf_result(&raw, 1.0).ok_or("missing PDF result")?;
        assert_eq!(report["warningCount"], 2);
        assert_eq!(report["standardFont"], true);
        assert_eq!(report["omittedContent"], true);
        assert_eq!(report["approximate"], true);
        assert!(!report.to_string().contains("private"));
        Ok(())
    }

    #[test]
    fn narrow_commands() -> Result<(), Box<dyn std::error::Error>> {
        let mut s = Session::account_drawing();
        s.new_drawing(true);
        for (id, args) in [
            ("cad-history", json!({"direction":"undo"})),
            ("cad-history", json!({"direction":"redo"})),
            ("cad-line", json!({"points":[[1,1],[1e10,0]]})),
            ("cad-circle", json!({"center":[0,0],"radius":-1})),
            ("cad-rectangle", json!({"p1":[0,0],"p2":[1,1],"fillet":1})),
            ("cad-inspect", json!({"path":"x"})),
            ("save", json!({})),
            ("erase", json!({})),
            ("cad-dimension", json!({"p1":[0,0],"p2":[2,1]})),
        ] {
            assert!(command(s.state()?, id, &args).is_none());
        }
        s.state_mut()?.begin_undo_group();
        assert!(command(s.state()?, "cad-circle", &json!({"center":[0,0],"radius":1})).is_none());
        Ok(())
    }
}
