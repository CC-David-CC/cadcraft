//! The account host can request one typed operation on a drawing. No macros,
//! file commands, entity text, paths or arbitrary engine parameters cross it.
use cadcraft_engine::{
    DocState,
    doc::{EntityKind, Space},
};
use serde_json::{Value, json};

fn point(v: &Value) -> bool {
    v.as_array().is_some_and(|p| p.len() == 2 && p.iter().all(|n| n.as_f64().is_some_and(|a| a.is_finite() && a.abs() <= 1e9)))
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
