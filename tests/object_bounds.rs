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

#[test]
fn tile_objects_fill_zero_axes_independently_from_the_atlas_tile() {
    let map = load_map(
        "orthogonal",
        r#"<tileset firstgid="1" name="atlas" tilewidth="32" tileheight="16"
                    tilecount="1" columns="1" objectalignment="bottomleft">
               <image source="atlas.png" width="32" height="16"/>
           </tileset>"#,
        r#"<object id="1" gid="1"/>
           <object id="2" gid="1" width="48"/>
           <object id="3" gid="1" width="0" height="24"/>
           <object id="4" gid="1" width="48" height="24"/>"#,
    );
    assert_eq!(
        bounds(&map),
        [
            rect(0.0, -16.0, 32.0, 0.0),
            rect(0.0, -16.0, 48.0, 0.0),
            rect(0.0, -24.0, 32.0, 0.0),
            rect(0.0, -24.0, 48.0, 0.0),
        ]
    );
}

#[test]
fn tile_objects_use_the_referenced_image_rect_for_collection_tiles() {
    let map = load_map(
        "orthogonal",
        r#"<tileset firstgid="1" name="collection" tilewidth="80" tileheight="60"
                    tilecount="2" columns="0">
               <tile id="0" x="2" y="4" width="12" height="9">
                   <image source="cropped.png" width="30" height="24"/>
               </tile>
               <tile id="1"><image source="full.png" width="21" height="11"/></tile>
           </tileset>"#,
        r#"<object id="1" gid="1"/><object id="2" gid="2"/>"#,
    );
    assert_eq!(
        bounds(&map),
        [rect(0.0, -9.0, 12.0, 0.0), rect(0.0, -11.0, 21.0, 0.0)]
    );
}

#[test]
fn standalone_tsx_collision_polygon_has_shape_local_bounds() {
    let xml = br#"<tileset version="1.10" name="collision" tilewidth="32" tileheight="16"
                         tilecount="1" columns="1">
        <image source="atlas.png" width="32" height="16"/>
        <tile id="0">
            <objectgroup>
                <object id="1" x="12" y="9" rotation="30">
                    <polygon points="-2,1 5,4 0,-3"/>
                </object>
            </objectgroup>
        </tile>
    </tileset>"#;
    let tileset = Loader::with_reader(|_: &Path| std::io::Result::Ok(&xml[..]))
        .load_tsx_tileset("collision.tsx")
        .unwrap();
    let tile = tileset.get_tile(0).unwrap();
    let collision = tile.collision.as_ref().unwrap();
    let [polygon] = collision.object_data() else {
        panic!("expected a single collision shape");
    };
    assert_eq!(
        polygon.shape.local_bounding_rect(),
        rect(-2.0, -3.0, 5.0, 4.0)
    );
}
