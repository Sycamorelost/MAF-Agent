use std::collections::HashSet;

use serde_json::{Value, json};

use super::super::diagram_scene::{
    Canvas, DiagramEdge, DiagramNode, DiagramScene, Geometry, NodeShape, SceneKind,
};

pub(super) fn base(id: &str, kind: &str, g: Geometry) -> Value {
    json!({
        "id":id,"type":kind,"x":g.x,"y":g.y,"width":g.width,"height":g.height,"angle":0,
        "strokeColor":"#3568b8","backgroundColor":"#f5f8ff","fillStyle":"solid","strokeWidth":2,
        "strokeStyle":"solid","roughness":0,"opacity":100,"groupIds":[],"frameId":null,
        "seed":1,"version":1,"versionNonce":0,"isDeleted":false,"boundElements":[],
        "updated":0,"link":null,"locked":false
    })
}

pub(super) fn text(id: &str, label: &str, g: Geometry, container: &str) -> Value {
    let mut v = base(id, "text", g);
    let o = v.as_object_mut().unwrap();
    o.insert("text".into(), json!(label));
    o.insert("originalText".into(), json!(label));
    o.insert("fontSize".into(), json!(18));
    o.insert("fontFamily".into(), json!(1));
    o.insert("textAlign".into(), json!("center"));
    o.insert("verticalAlign".into(), json!("middle"));
    o.insert("containerId".into(), json!(container));
    o.insert("lineHeight".into(), json!(1.25));
    o.insert("autoResize".into(), json!(false));
    v
}

pub(super) fn text_id(owner: &str, used: &mut HashSet<String>) -> String {
    let base = format!("{owner}--text");
    let mut id = base.clone();
    let mut i = 2;
    while used.contains(&id) {
        id = format!("{base}-{i}");
        i += 1;
    }
    used.insert(id.clone());
    id
}
pub(super) fn node<'a>(scene: &'a DiagramScene, id: &str) -> &'a DiagramNode {
    scene.nodes.iter().find(|n| n.id == id).unwrap()
}
pub(super) fn shape_name(shape: NodeShape) -> &'static str {
    match shape {
        NodeShape::Rectangle => "rectangle",
        NodeShape::Ellipse => "ellipse",
        NodeShape::Diamond => "diamond",
    }
}
pub(super) fn text_of<'a>(v: Option<&'a Value>, name: &str) -> Result<&'a str, String> {
    v.and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("缺少有效 {name}"))
}
pub(super) fn number(v: Option<&Value>, name: &str) -> Result<f64, String> {
    v.and_then(Value::as_f64)
        .filter(|n| n.is_finite())
        .ok_or_else(|| format!("{name} 必须为有限数值"))
}
pub(super) fn geometry(v: &Value) -> Result<Geometry, String> {
    Ok(Geometry {
        x: number(v.get("x"), "x")?,
        y: number(v.get("y"), "y")?,
        width: number(v.get("width"), "width")?,
        height: number(v.get("height"), "height")?,
    })
}
pub(super) fn parse_num(raw: &str, name: &str) -> Result<f64, String> {
    raw.parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
        .ok_or_else(|| format!("{name} 必须为有限数值"))
}
pub(super) fn xml_num(node: roxmltree::Node<'_, '_>, name: &str) -> Result<f64, String> {
    parse_num(
        node.attribute(name)
            .ok_or_else(|| format!("缺少几何属性 {name}"))?,
        name,
    )
}
pub(super) fn parse_kind(raw: Option<&str>) -> Result<SceneKind, String> {
    match raw.unwrap_or("flowchart") {
        "flowchart" => Ok(SceneKind::Flowchart),
        "mindmap" => Ok(SceneKind::Mindmap),
        other => Err(format!("图类型「{other}」不受支持")),
    }
}

pub(super) fn attach_labels(
    nodes: &mut [DiagramNode],
    edges: &mut [DiagramEdge],
    labels: Vec<(String, String, String)>,
) -> Result<(), String> {
    let mut attached = HashSet::new();
    for (tid, cid, label) in labels {
        if !attached.insert(cid.clone()) {
            return Err(format!("容器「{cid}」绑定了多个文本"));
        }
        if let Some(n) = nodes.iter_mut().find(|n| n.id == cid) {
            n.label = label;
        } else if let Some(e) = edges.iter_mut().find(|e| e.id == cid) {
            e.label = label;
        } else {
            return Err(format!("文本「{tid}」的容器「{cid}」不存在"));
        }
    }
    Ok(())
}

pub(super) fn infer_canvas(nodes: &[DiagramNode], edges: &[DiagramEdge]) -> Canvas {
    let mut w = 640.0_f64;
    let mut h = 360.0_f64;
    for n in nodes {
        w = w.max(n.geometry.x + n.geometry.width + 40.0);
        h = h.max(n.geometry.y + n.geometry.height + 40.0);
    }
    for p in edges.iter().flat_map(|e| e.points.iter()) {
        w = w.max(p.x + 40.0);
        h = h.max(p.y + 40.0);
    }
    Canvas {
        width: w,
        height: h,
    }
}
