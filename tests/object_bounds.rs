use std::path::Path;

use tiled::{Loader, Map, ObjectBounds};

fn load_map(orientation: &str, tilesets: &str, objects: &str) -> Map {
    let xml = format!(
        r#"<map version="1.10" orientation="{orientation}" width="1" height="1"
                tilewidth="32" tileheight="16">
            {tilesets}
            <objectgroup id="1" offsetx="30" offsety="40">{objects}</objectgroup>
        </map>"#,
    );
    Loader::with_reader(|_: &Path| std::io::Result::Ok(xml.as_bytes()))
        .load_tmx_map("bounds.tmx")
        .unwrap()
}

fn bounds(map: &Map) -> Vec<Option<ObjectBounds>> {
    map.get_layer(0)
        .unwrap()
        .as_object_layer()
        .unwrap()
        .objects()
        .map(|object| object.local_bounding_rect())
        .collect()
}

fn rect(min_x: f32, min_y: f32, max_x: f32, max_y: f32) -> Option<ObjectBounds> {
    Some(ObjectBounds {
        min_x,
        min_y,
        max_x,
        max_y,
    })
}

#[test]
fn bounds_use_local_geometry_not_object_or_layer_transforms() {
    let map = load_map(
        "orthogonal",
        "",
        r#"<object id="1" x="100" y="200" width="12" height="8" rotation="45"/>
           <object id="2" width="14" height="6"><ellipse/></object>
           <object id="3" width="16" height="7"><capsule/></object>
           <object id="4" width="25" height="10"><text>Hi</text></object>
           <object id="5" x="7" y="8"><point/></object>
           <object id="6" x="99" rotation="90"><polygon points="2,3 -4,5 1,-7"/></object>
           <object id="7"><polyline points="2,3 5,6"/></object>
           <object id="8"><polyline points="-3,7"/></object>"#,
    );
    let actual = bounds(&map);
    assert_eq!(
        actual,
        [
            rect(0.0, 0.0, 12.0, 8.0),
            rect(0.0, 0.0, 14.0, 6.0),
            rect(0.0, 0.0, 16.0, 7.0),
            rect(0.0, 0.0, 25.0, 10.0),
            rect(0.0, 0.0, 0.0, 0.0),
            rect(-4.0, -7.0, 2.0, 5.0),
            rect(2.0, 3.0, 5.0, 6.0),
            rect(-3.0, 7.0, -3.0, 7.0),
        ]
    );
    let polygon = actual[5].unwrap();
    assert_eq!((polygon.width(), polygon.height()), (6.0, 12.0));
}

#[test]
fn rejects_non_finite_vertices_and_invalid_dimensions() {
    let map = load_map(
        "orthogonal",
        "",
        r#"<object id="1"><polygon points="0,0 2,NaN 3,4"/></object>
           <object id="2"><polyline points="inf,2 0,0"/></object>
           <object id="3" width="-4" height="8"/>
           <object id="4" width="4" height="inf"/>"#,
    );
    assert_eq!(bounds(&map), [None; 4]);
}

#[test]
fn rejects_finite_vertices_when_the_span_overflows() {
    let map = load_map(
        "orthogonal",
        "",
        r#"<object id="1"><polygon points="-3e38,0 3e38,1 0,2"/></object>
           <object id="2"><polyline points="0,-3e38 1,3e38"/></object>
           <object id="3"><polyline points="0,0 3e38,1"/></object>"#,
    );
    let actual = bounds(&map);
    assert_eq!(actual, [None, None, rect(0.0, 0.0, 3e38, 1.0)]);
    assert!(actual[2].unwrap().width().is_finite());
}

#[test]
fn tile_objects_use_their_declared_size_and_all_nine_anchors() {
    for (alignment, x, y) in [
        ("topleft", 0.0, 0.0),
        ("top", -10.0, 0.0),
        ("topright", -20.0, 0.0),
        ("left", 0.0, -6.0),
        ("center", -10.0, -6.0),
        ("right", -20.0, -6.0),
        ("bottomleft", 0.0, -12.0),
        ("bottom", -10.0, -12.0),
        ("bottomright", -20.0, -12.0),
    ] {
        let map = load_tile_object("orthogonal", alignment);
        assert_eq!(
            bounds(&map),
            [rect(x, y, x + 20.0, y + 12.0)],
            "{alignment}"
        );
    }
}

#[test]
fn unspecified_tile_alignment_depends_on_map_orientation() {
    let orthogonal = load_tile_object("orthogonal", "unspecified");
    let isometric = load_tile_object("isometric", "unspecified");
    assert_eq!(bounds(&orthogonal), [rect(0.0, -12.0, 20.0, 0.0)]);
    assert_eq!(bounds(&isometric), [rect(-10.0, -12.0, 10.0, 0.0)]);
}

fn load_tile_object(orientation: &str, alignment: &str) -> Map {
    let tileset = format!(
        r#"<tileset firstgid="1" name="test" tilewidth="32" tileheight="16"
                    tilecount="1" columns="1" objectalignment="{alignment}">
               <image source="tile.png" width="32" height="16"/>
           </tileset>"#,
    );
    load_map(
        orientation,
        &tileset,
        r#"<object id="1" gid="1" x="100" y="200" width="20" height="12" rotation="90"/>"#,
    )
}
