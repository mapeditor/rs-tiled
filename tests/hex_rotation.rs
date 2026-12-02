#![cfg(any(feature = "xml", feature = "json"))]

use std::{io, path::Path};

use tiled::{Loader, Map};

fn check_hex_rotation(map: Map) {
    let layer = map.get_layer(0).unwrap().as_tile_layer().unwrap();
    let plain = layer.get_tile(0, 0).unwrap();
    let rotated = layer.get_tile(1, 0).unwrap();
    assert_eq!(plain.id(), 1);
    assert_eq!(rotated.id(), plain.id());
    assert!(!plain.rotate_hex_120);
    assert!(rotated.rotate_hex_120);
    assert!(!rotated.flip_d);
    assert!(rotated.get_tile().is_some());

    let objects = map.get_layer(1).unwrap().as_object_layer().unwrap();
    let tile = objects.get_object(0).unwrap().get_tile().unwrap();
    assert_eq!(tile.id(), plain.id());
    assert!(tile.rotate_hex_120 && tile.flip_d);
    assert!(tile.get_tile().is_some());
}

#[cfg(feature = "xml")]
#[test]
fn tmx_hex_rotation() {
    // Layer GIDs are 2 and 0x10000002. The object uses 0x30000002 (60 + 120 degrees).
    let xml = br#"<map version="1.10" orientation="hexagonal" width="2" height="1"
        tilewidth="8" tileheight="8" staggeraxis="x" staggerindex="odd" hexsidelength="4">
        <tileset firstgid="1" name="tiles" tilewidth="8" tileheight="8" columns="2" tilecount="2">
            <image source="tiles.png" width="16" height="8"/>
        </tileset>
        <layer width="2" height="1"><data encoding="csv">2,268435458</data></layer>
        <objectgroup><object id="1" gid="805306370"/></objectgroup>
    </map>"#;
    let mut loader = Loader::with_reader(|_: &Path| io::Result::Ok(&xml[..]));
    check_hex_rotation(loader.load_tmx_map("hex.tmx").unwrap());
}

#[cfg(feature = "json")]
#[test]
fn json_hex_rotation() {
    let json = br#"{
        "version":"1.10","orientation":"hexagonal","width":2,"height":1,"tilewidth":8,"tileheight":8,
        "staggeraxis":"x","staggerindex":"odd","hexsidelength":4,
        "tilesets":[{"firstgid":1,"name":"tiles","tilewidth":8,"tileheight":8,"columns":2,
            "tilecount":2,"image":"tiles.png","imagewidth":16,"imageheight":8}],
        "layers":[{"type":"tilelayer","width":2,"height":1,"data":[2,268435458]},
            {"type":"objectgroup","objects":[{"id":1,"gid":805306370}]}]
    }"#;
    let mut loader = Loader::with_reader(|_: &Path| io::Result::Ok(&json[..]));
    check_hex_rotation(loader.load_json_map("hex.tmj").unwrap());
}
