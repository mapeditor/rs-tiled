#![cfg(feature = "xml")]

use std::{collections::HashMap, io::Cursor, path::Path};

use tiled::{Loader, Map, TileLayer};

fn load_chunks(data: &str) -> tiled::Result<Map> {
    let xml = format!(
        "<map version=\"1.4\" orientation=\"orthogonal\" width=\"0\" height=\"0\" tilewidth=\"32\" tileheight=\"32\" infinite=\"1\"><tileset firstgid=\"1\" name=\"tiles\" tilewidth=\"32\" tileheight=\"32\" tilecount=\"84\" columns=\"14\"><image source=\"tiles.png\" width=\"448\" height=\"192\"/></tileset><layer name=\"tiles\" width=\"0\" height=\"0\"><data encoding=\"csv\">{data}</data></layer></map>"
    );
    Loader::with_reader(|_: &Path| Ok::<_, std::io::Error>(Cursor::new(xml.as_bytes())))
        .load_tmx_map("assets/generated.tmx")
}

#[test]
fn test_unaligned_overlapping_chunks() {
    let mut expected = HashMap::new();
    let mut data = String::new();
    for (index, (x, y, width, height)) in [(-19, -17, 37, 35), (3, 2, 19, 18), (15, -3, 5, 30)]
        .into_iter()
        .enumerate()
    {
        let mut values = Vec::new();
        for dy in 0..height {
            for dx in 0..width {
                let i = (dy * width + dx) as u32 + index as u32;
                let gid = i % 85;
                let bits = if gid == 0 { 0 } else { gid | ((i % 8) << 29) };
                expected.insert((x + dx, y + dy), bits);
                values.push(bits.to_string());
            }
        }
        data.push_str(&format!(
            "<chunk x=\"{x}\" y=\"{y}\" width=\"{width}\" height=\"{height}\">{}</chunk>",
            values.join(",")
        ));
    }
    let map = load_chunks(&data).unwrap();
    let layer = map.get_layer(0).unwrap().as_tile_layer().unwrap();
    let TileLayer::Infinite(infinite) = &layer else {
        panic!("expected an infinite layer");
    };
    let occupied: Vec<_> = infinite.tiles().collect();
    assert_eq!(
        occupied.len(),
        expected.values().filter(|&&bits| bits != 0).count()
    );
    let seen: HashMap<_, _> = occupied.into_iter().collect();
    assert_eq!(
        seen.len(),
        expected.values().filter(|&&bits| bits != 0).count()
    );
    let unified: Vec<_> = map
        .get_layer(0)
        .unwrap()
        .as_tile_layer()
        .unwrap()
        .tiles()
        .collect();
    assert_eq!(unified.len(), seen.len());
    assert_eq!(unified.into_iter().collect::<HashMap<_, _>>(), seen);
    for (&(x, y), &bits) in &expected {
        assert_eq!(seen.get(&(x, y)).copied(), layer.get_tile(x, y));
        assert_eq!(seen.contains_key(&(x, y)), bits != 0);
    }
    for y in -40..60 {
        for x in -40..60 {
            let actual = layer.get_tile(x, y).map_or(0, |tile| {
                (tile.id() + 1)
                    | ((tile.flip_h as u32) << 31)
                    | ((tile.flip_v as u32) << 30)
                    | ((tile.flip_d as u32) << 29)
            });
            assert_eq!(
                actual,
                expected.get(&(x, y)).copied().unwrap_or(0),
                "({x}, {y})"
            );
        }
    }
}

#[test]
fn test_empty_chunks_are_ignored() {
    for data in [
        r#"<chunk x="0" y="2147483647" width="0" height="2">0</chunk>"#,
        r#"<chunk x="2147483647" y="0" width="2" height="0">0</chunk>"#,
    ] {
        let map = load_chunks(data).unwrap();
        let TileLayer::Infinite(layer) = map.get_layer(0).unwrap().as_tile_layer().unwrap() else {
            panic!("expected an infinite tile layer");
        };
        assert_eq!(layer.chunks().len(), 0);
        assert_eq!(layer.tiles().count(), 0);
    }
}

#[test]
fn test_tiles_at_coordinate_limits() {
    let map = load_chunks(
        r#"<chunk x="2147483646" y="2147483646" width="2" height="2">1,2,3,4</chunk>
           <chunk x="-2147483648" y="-2147483648" width="1" height="1">5</chunk>"#,
    )
    .unwrap();
    let layer = map.get_layer(0).unwrap().as_tile_layer().unwrap();
    let TileLayer::Infinite(infinite) = &layer else {
        panic!("expected an infinite layer");
    };
    let entries: HashMap<_, _> = infinite.tiles().collect();
    assert_eq!(entries.len(), 5);
    let max = i32::MAX;
    for (x, y, id) in [
        (max - 1, max - 1, 0),
        (max, max - 1, 1),
        (max - 1, max, 2),
        (max, max, 3),
        (i32::MIN, i32::MIN, 4),
    ] {
        assert_eq!(layer.get_tile(x, y).unwrap().id(), id);
        assert_eq!(entries[&(x, y)].id(), id);
    }
}

#[test]
fn test_chunks_outside_coordinate_range_are_rejected() {
    for data in [
        r#"<chunk x="2147483647" y="0" width="2" height="1">1,2</chunk>"#,
        r#"<chunk x="0" y="2147483647" width="1" height="2">1,2</chunk>"#,
        r#"<chunk x="0" y="0" width="4294967295" height="1">1</chunk>"#,
    ] {
        assert!(matches!(
            load_chunks(data),
            Err(tiled::Error::RangeError(_))
        ));
    }
}

#[test]
fn test_incomplete_chunks_are_rejected() {
    for data in [
        "<chunk x=\"-3\" y=\"-1\" width=\"17\" height=\"2\">1,2,3</chunk>",
        "<chunk x=\"0\" y=\"0\" width=\"16\" height=\"1\">1</chunk>",
        "<chunk x=\"-2147483648\" y=\"-2147483648\" width=\"4294967295\" height=\"4294967295\">1</chunk>",
    ] {
        assert!(matches!(
            load_chunks(data),
            Err(tiled::Error::InvalidTileFound)
        ));
    }
}

#[test]
fn viewport_visits_complete_rows_across_chunk_boundaries() {
    use tiled::{RenderOrder, TileBounds};

    // Input order is deliberately right chunk first, across negative and positive X.
    let map = load_chunks(
        r#"<chunk x="0" y="-1" width="2" height="2">3,0,7,8</chunk>
           <chunk x="-2" y="-1" width="2" height="2">1,2,0,6</chunk>
           <chunk x="4096" y="-1" width="1" height="1">4</chunk>"#,
    )
    .unwrap();
    let bounds = TileBounds::new((-2, -1), (1, 0));
    let top = [((-2, -1), 0), ((-1, -1), 1), ((0, -1), 2)];
    let bottom = [((-1, 0), 5), ((0, 0), 6), ((1, 0), 7)];

    for (order, expected) in [
        (
            RenderOrder::RightDown,
            top.into_iter().chain(bottom).collect::<Vec<_>>(),
        ),
        (
            RenderOrder::LeftDown,
            top.into_iter()
                .rev()
                .chain(bottom.into_iter().rev())
                .collect(),
        ),
        (
            RenderOrder::RightUp,
            bottom.into_iter().chain(top).collect(),
        ),
        (
            RenderOrder::LeftUp,
            bottom
                .into_iter()
                .rev()
                .chain(top.into_iter().rev())
                .collect(),
        ),
    ] {
        // Build the iterator from a temporary layer wrapper.
        let tiles = map
            .get_layer(0)
            .unwrap()
            .as_tile_layer()
            .unwrap()
            .tiles_in(bounds, order);
        let actual: Vec<_> = tiles
            .map(|(position, tile)| (position, tile.id()))
            .collect();
        assert_eq!(actual, expected, "{order:?}");
    }
}

#[test]
fn viewport_accepts_inclusive_coordinate_limits() {
    use tiled::{RenderOrder, TileBounds};
    let map = load_chunks(
        r#"<chunk x="2147483647" y="2147483647" width="1" height="1">1</chunk>
           <chunk x="-2147483648" y="-2147483648" width="1" height="1">2</chunk>"#,
    )
    .unwrap();
    let layer = map.get_layer(0).unwrap().as_tile_layer().unwrap();
    for (position, expected_id) in [((i32::MAX, i32::MAX), 0), ((i32::MIN, i32::MIN), 1)] {
        let actual: Vec<_> = layer
            .tiles_in(TileBounds::new(position, position), RenderOrder::LeftUp)
            .map(|(xy, tile)| (xy, tile.id()))
            .collect();
        assert_eq!(actual, [(position, expected_id)]);
    }

    let empty = TileBounds::new((1, i32::MIN), (0, i32::MAX));
    assert!(
        layer
            .tiles_in(empty, RenderOrder::RightDown)
            .next()
            .is_none()
    );
}

#[test]
fn finite_viewport_clips_to_the_layer() {
    use tiled::{RenderOrder, TileBounds};
    let xml = r#"<map version="1.4" orientation="orthogonal" renderorder="left-up"
          width="3" height="2" tilewidth="8" tileheight="8">
        <tileset firstgid="1" name="tiles" tilewidth="8" tileheight="8" columns="2"
                 tilecount="2"><image source="tiles.png" width="16" height="8"/></tileset>
        <layer width="3" height="2"><data encoding="csv">1,0,2,2,1,0</data></layer>
        </map>"#;
    let map = Loader::with_reader(|_: &Path| Ok::<_, std::io::Error>(Cursor::new(xml.as_bytes())))
        .load_tmx_map("generated.tmx")
        .unwrap();
    let layer = map.get_layer(0).unwrap().as_tile_layer().unwrap();
    let actual: Vec<_> = layer
        .tiles_in(TileBounds::new((-10, -20), (1, 100)), map.render_order)
        .map(|(xy, tile)| (xy, tile.id()))
        .collect();
    assert_eq!(actual, [((1, 1), 0), ((0, 1), 1), ((0, 0), 0)]);
    assert!(
        layer
            .tiles_in(TileBounds::new((3, 0), (5, 2)), RenderOrder::RightDown)
            .next()
            .is_none()
    );
}
