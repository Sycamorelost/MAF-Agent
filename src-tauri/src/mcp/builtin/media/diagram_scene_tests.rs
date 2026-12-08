use super::*;

fn mindmap_scene() -> DiagramScene {
    serde_json::from_value(serde_json::json!({
        "version": 1, "kind": "mindmap", "canvas": {"width": 640.0, "height": 360.0},
        "nodes": [
            {"id":"root", "label":"主题", "geometry":{"x":250.0,"y":20.0,"width":140.0,"height":60.0}},
            {"id":"a", "label":"分支一", "geometry":{"x":60.0,"y":140.0,"width":140.0,"height":60.0}},
            {"id":"b", "label":"分支二", "geometry":{"x":420.0,"y":140.0,"width":140.0,"height":60.0}}
        ],
        "edges": [
            {"id":"e1", "source":"root", "target":"a"},
            {"id":"e2", "source":"root", "target":"b"}
        ]
    }))
    .unwrap()
}

#[test]
fn validates_and_renders_deterministic_svg_and_png() {
    let scene = fixture();
    scene.validate().unwrap();
    assert_eq!(scene.render_svg().unwrap(), scene.render_svg().unwrap());
    assert!(
        scene
            .render_png()
            .unwrap()
            .starts_with(&[0x89, b'P', b'N', b'G'])
    );
}

#[test]
fn rejects_duplicate_dangling_out_of_bounds_and_version() {
    let mut scene = fixture();
    scene.nodes[1].id = "a".into();
    assert!(scene.validate().unwrap_err().contains("重复"));
    let mut scene = fixture();
    scene.edges[0].target = "missing".into();
    assert!(scene.validate().unwrap_err().contains("悬空"));
    let mut scene = fixture();
    scene.nodes[0].geometry.x = 600.0;
    assert!(scene.validate().unwrap_err().contains("超出画布"));
    let mut scene = fixture();
    scene.version = 2;
    assert!(scene.validate().unwrap_err().contains("version"));
    assert!(DiagramScene::from_json(&serde_json::json!({"version":1,"kind":"sequence"})).is_err());
}

#[test]
fn mindmap_rejects_isolated_nodes_and_multiple_roots() {
    let scene = mindmap_scene();
    scene.validate().unwrap();

    // 删掉一条边:b 变成孤立节点
    let mut orphan = mindmap_scene();
    orphan.edges.pop();
    let err = orphan.validate().unwrap_err();
    assert!(err.contains("孤立节点"), "错误信息:{err}");

    // 再加一个无入边但仍有出边的子树:出现第二个根,但没有孤立节点
    let mut two_roots = mindmap_scene();
    for (id, x) in [("c", 250.0), ("d", 430.0)] {
        two_roots.nodes.push(DiagramNode {
            id: id.into(),
            label: format!("另一棵树 {id}"),
            geometry: Geometry {
                x,
                y: 260.0,
                width: 120.0,
                height: 60.0,
            },
            shape: NodeShape::Rectangle,
        });
    }
    two_roots.edges.push(DiagramEdge {
        id: "e3".into(),
        source: "c".into(),
        target: "d".into(),
        label: String::new(),
        points: Vec::new(),
    });
    let err = two_roots.validate().unwrap_err();
    assert!(err.contains("根节点"), "错误信息:{err}");

    // 流程图不受脑图拓扑约束
    let mut flow = fixture();
    flow.nodes.push(DiagramNode {
        id: "c".into(),
        label: "未连线".into(),
        geometry: Geometry {
            x: 500.0,
            y: 250.0,
            width: 100.0,
            height: 60.0,
        },
        shape: NodeShape::Rectangle,
    });
    flow.validate().unwrap();
}
