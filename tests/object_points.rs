#![cfg(feature = "xml")]

use std::path::Path;

use tiled::{Error, Loader, Map, ObjectShape};

fn load_points(shape: &str, points: &str) -> tiled::Result<Map> {
    let xml = format!(
        r#"<map version="1.10" orientation="orthogonal" width="1" height="1"
               tilewidth="32" tileheight="32">
             <objectgroup id="1">
               <object id="1"><{shape} points="{points}"/></object>
             </objectgroup>
           </map>"#
    );
    Loader::with_reader(|_: &Path| std::io::Result::Ok(xml.as_bytes()))
        .load_tmx_map("object-points.tmx")
}

#[test]
fn polygon_and_polyline_keep_the_order_and_values_of_coordinates() {
    for name in ["polygon", "polyline"] {
        let map = load_points(name, "0,0 -3.5,2 13,-4.25").unwrap();
        let layer = map.get_layer(0).unwrap().as_object_layer().unwrap();
        let object = layer.get_object(0).unwrap();
        let points = match &object.shape {
            ObjectShape::Polygon { points } if name == "polygon" => points,
            ObjectShape::Polyline { points } if name == "polyline" => points,
            other => panic!("unexpected shape {other:?} for {name}"),
        };
        assert_eq!(points, &[(0.0, 0.0), (-3.5, 2.0), (13.0, -4.25)]);
    }
}

#[test]
fn polygon_and_polyline_reject_missing_extra_and_non_numeric_coordinates() {
    for shape in ["polygon", "polyline"] {
        for input in [
            "", "1", "1,2,", "1,2,3", "1,2,3,4", " 1,2", "1,2 ", "1,2  3,4", "1,", ",2", "x,2",
            "1,2 3,y",
        ] {
            assert!(
                matches!(
                    load_points(shape, input),
                    Err(Error::MalformedAttributes(message)) if message == "Error parsing attribute 'points'"
                ),
                "{shape} accepted {input:?} or returned a different error",
            );
        }
    }
}
