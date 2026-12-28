use std::{io::Cursor, path::Path};

use tiled::{Color, Loader, Tileset, WangId, WangSet, WangSetType};

fn load_tsx(wang_sets: &str) -> tiled::Result<Tileset> {
    let xml = format!(
        r#"<tileset name="t" tilewidth="8" tileheight="8" tilecount="4" columns="2">
 <image source="t.png" width="16" height="16"/>
 <wangsets>{wang_sets}</wangsets>
</tileset>"#
    );
    Loader::with_reader(|_: &Path| Ok::<_, std::io::Error>(Cursor::new(xml.as_bytes())))
        .load_tsx_tileset("t.tsx")
}

fn color_names(set: &WangSet) -> Vec<&str> {
    set.wang_colors.iter().map(|c| c.name.as_str()).collect()
}

// Before Tiled 1.5, Wang sets had no type, their edge and corner colors were
// stored separately and Wang IDs were saved as hexadecimal numbers.
#[test]
fn corner_and_edge_colors_in_tsx() {
    let tileset = load_tsx(
        r##"<wangset name="corners" tile="-1">
  <wangcornercolor name="grass" color="#ff0000" tile="2" probability="1"/>
  <wangcornercolor name="water" color="#00ff00" tile="-1" probability="0.5"/>
  <wangtile tileid="0" wangid="0x10201020"/>
 </wangset>
 <wangset name="edges" tile="3">
  <wangedgecolor name="path" color="#ff0000" tile="-1" probability="1"/>
  <wangedgecolor name="wall" color="#00ff00" tile="-1" probability="1"/>
  <wangtile tileid="1" wangid="0x2010102"/>
 </wangset>
 <wangset name="both" tile="-1">
  <wangedgecolor name="path" color="#ff0000" tile="-1" probability="1"/>
  <wangedgecolor name="wall" color="#00ff00" tile="-1" probability="1"/>
  <wangcornercolor name="grass" color="#0000ff" tile="-1" probability="1"/>
  <wangcornercolor name="water" color="#ff7700" tile="-1" probability="1"/>
  <wangtile tileid="2" wangid="0x12210012"/>
 </wangset>"##,
    )
    .unwrap();
    let [corners, edges, both] = &tileset.wang_sets[..] else {
        panic!("{:?}", tileset.wang_sets);
    };

    assert_eq!(corners.wang_set_type, WangSetType::Corner);
    assert_eq!(corners.tile, None);
    assert_eq!(color_names(corners), ["grass", "water"]);
    assert_eq!(
        corners.wang_colors[0].color,
        Color {
            alpha: 0xff,
            red: 0xff,
            green: 0,
            blue: 0,
        }
    );
    assert_eq!(corners.wang_colors[0].tile, Some(2));
    assert_eq!(corners.wang_colors[1].probability, 0.5);
    assert_eq!(
        corners.wang_tiles[&0].wang_id,
        WangId([0, 2, 0, 1, 0, 2, 0, 1])
    );

    assert_eq!(edges.wang_set_type, WangSetType::Edge);
    assert_eq!(edges.tile, Some(3));
    assert_eq!(color_names(edges), ["path", "wall"]);
    assert_eq!(
        edges.wang_tiles[&1].wang_id,
        WangId([2, 0, 1, 0, 1, 0, 2, 0])
    );

    // The corner colors come after the edge colors, so their indexes shift.
    assert_eq!(both.wang_set_type, WangSetType::Mixed);
    assert_eq!(color_names(both), ["path", "wall", "grass", "water"]);
    assert_eq!(
        both.wang_tiles[&2].wang_id,
        WangId([2, 3, 0, 0, 1, 4, 2, 3])
    );
}

#[test]
fn wang_set_without_type_or_colors_in_tsx() {
    let tileset = load_tsx(r#"<wangset name="empty" tile="-1"/>"#).unwrap();
    assert_eq!(tileset.wang_sets[0].wang_set_type, WangSetType::Mixed);
    assert!(tileset.wang_sets[0].wang_colors.is_empty());
}

#[test]
fn malformed_wang_id_in_tsx() {
    for id in ["", "0x", "0xg", "0x100000000", "1,2,3"] {
        let result = load_tsx(&format!(
            r#"<wangset name="s" tile="-1"><wangtile tileid="0" wangid="{id}"/></wangset>"#
        ));
        assert!(result.is_err(), "{id:?}: {result:?}");
    }
}

#[cfg(feature = "json")]
#[test]
fn corner_and_edge_colors_in_json() {
    let json = br##"{"type":"tileset","name":"t","tilewidth":8,"tileheight":8,"tilecount":4,
      "columns":2,"image":"t.png","imagewidth":16,"imageheight":16,"wangsets":[{
        "name":"both","tile":-1,
        "cornercolors":[
          {"name":"grass","color":"#0000ff","tile":-1,"probability":1},
          {"name":"water","color":"#ff7700","tile":-1,"probability":1}],
        "edgecolors":[
          {"name":"path","color":"#ff0000","tile":-1,"probability":1},
          {"name":"wall","color":"#00ff00","tile":-1,"probability":1}],
        "wangtiles":[{"tileid":2,"wangid":[2,1,0,0,1,2,2,1],
          "hflip":false,"vflip":false,"dflip":false}]
      }]}"##;
    let tileset = Loader::with_reader(|_: &Path| Ok::<_, std::io::Error>(&json[..]))
        .load_tileset("t.tsj")
        .unwrap();
    let both = &tileset.wang_sets[0];
    assert_eq!(both.wang_set_type, WangSetType::Mixed);
    assert_eq!(color_names(both), ["path", "wall", "grass", "water"]);
    assert_eq!(
        both.wang_tiles[&2].wang_id,
        WangId([2, 3, 0, 0, 1, 4, 2, 3])
    );
}
