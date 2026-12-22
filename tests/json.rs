use tiled::Loader;

#[cfg(not(feature = "xml"))]
#[test]
fn xml_requires_feature() {
    assert!(matches!(
        Loader::new().load_map("map.tmx"),
        Err(tiled::Error::XmlFeatureDisabled)
    ));
    assert!(matches!(
        Loader::new().load_tileset("tiles.tsx"),
        Err(tiled::Error::XmlFeatureDisabled)
    ));
}

#[cfg(not(feature = "json"))]
#[test]
fn json_requires_feature() {
    assert!(matches!(
        Loader::new().load_map("map.tmj"),
        Err(tiled::Error::JsonFeatureDisabled)
    ));
    assert!(matches!(
        Loader::new().load_tileset("tiles.json"),
        Err(tiled::Error::JsonFeatureDisabled)
    ));
}

#[cfg(all(feature = "xml", not(feature = "json")))]
#[test]
fn xml_map_rejects_json_template() {
    use std::{io, path::Path};

    let map = br#"<map version="1.10" orientation="orthogonal" width="1" height="1" tilewidth="16" tileheight="16">
        <objectgroup><object id="1" template="enemy.tj" x="0" y="0"/></objectgroup>
    </map>"#;
    let mut loader = Loader::with_reader(|path: &Path| {
        assert_eq!(path, Path::new("map.tmx"));
        io::Result::Ok(&map[..])
    });
    assert!(matches!(
        loader.load_map("map.tmx"),
        Err(tiled::Error::JsonFeatureDisabled)
    ));
}

#[cfg(feature = "json")]
mod json {
    #[cfg(feature = "xml")]
    use std::sync::Arc;
    use std::{io, path::Path};

    use super::Loader;
    use tiled::{Error, ObjectShape, PropertyValue::*};

    #[test]
    fn explicit_json_loaders_accept_extensionless_paths() {
        let mut loader = Loader::with_reader(|path: &Path| -> io::Result<&[u8]> {
            Ok(match path.to_str().unwrap() {
                "map" => br#"{"version":"1.10","orientation":"orthogonal","width":1,"height":1,"tilewidth":16,"tileheight":16,"layers":[]}"#,
                "tileset" => include_bytes!("../assets/tilesheet_wangsets.tsj"),
                _ => return Err(io::ErrorKind::NotFound.into()),
            })
        });
        let map = loader.load_json_map("map").unwrap();
        assert_eq!(map.tile_width, 16);
        let tileset = loader.load_json_tileset("tileset").unwrap();
        assert_eq!(tileset.name, "tilesheet_wangsets");
    }

    #[cfg(feature = "xml")]
    #[test]
    fn tiled_exports_match_xml() {
        let mut loader = Loader::new();
        let xml = loader.load_map("assets/tiled_oblique.tmx").unwrap();
        let mut json = loader.load_map("assets/tiled_oblique.tmj").unwrap();
        assert!(Arc::ptr_eq(&xml.tilesets()[0], &json.tilesets()[0]));
        json.source = xml.source.clone();
        assert_eq!(xml, json);

        let xml = loader
            .load_tileset("assets/tilesheet_wangsets.tsx")
            .unwrap();
        let mut json = loader
            .load_tileset("assets/tilesheet_wangsets.tsj")
            .unwrap();
        json.source = xml.source.clone();
        assert_eq!(xml, json);
    }

    #[test]
    fn virtual_resources_and_template_overrides() {
        let mut loader = Loader::with_reader(|path: &Path| -> io::Result<&[u8]> {
            Ok(match path.to_str().unwrap() {
                "maps/main.json" => br#"{
                  "version":1.4,"orientation":"orthogonal","width":1,"height":1,"tilewidth":8,"tileheight":8,
                  "layers":[{"type":"group","layers":[
                    {"type":"imagelayer","image":"bg.png","repeatx":true},
                    {"type":"objectgroup","objects":[{"template":"enemy.tj","x":4,"width":16}]}
                  ]}],"tilesets":[{"firstgid":1,"source":"art/sheet.json"}]
                }"#,
                "maps/art/sheet.json" => br#"{"type":"tileset","tilewidth":8,"tileheight":8,"tiles":[
                  {"id":5,"type":"gem","image":"gem.png","imagewidth":8,"imageheight":10,
                   "animation":[{"tileid":5,"duration":100}],
                   "objectgroup":{"objects":[{"polygon":[{"x":1,"y":2},{"x":3,"y":4}]}]}}
                ]}"#,
                "maps/enemy.tj" => br#"{"type":"template","tileset":{"firstgid":1,"source":"art/sheet.json"},
                  "object":{"name":"enemy","gid":6,"width":8,"height":10,"properties":[
                    {"name":"message","value":"hello"},
                    {"name":"stats","type":"class","propertytype":"Stats","value":{
                      "hp":3,"loot":[{"type":"file","value":"coin.png"}]}}
                  ]}}"#,
                _ => return Err(io::ErrorKind::NotFound.into()),
            })
        });
        let map = loader.load_map("maps/main.json").unwrap();
        assert_eq!(map.version(), "1.4");
        assert_eq!(loader.cache().tilesets.len(), 1);
        assert_eq!(loader.cache().templates.len(), 1);
        let group = map.get_layer(0).unwrap().as_group_layer().unwrap();
        let image = group.get_layer(0).unwrap().as_image_layer().unwrap();
        assert!(image.repeat_x);
        assert_eq!(
            image.image.as_ref().unwrap().source,
            Path::new("maps/bg.png")
        );
        let objects = group.get_layer(1).unwrap().as_object_layer().unwrap();
        let obj = objects.get_object(0).unwrap();
        assert_eq!(obj.name, "enemy");
        assert_eq!(obj.properties["message"], StringValue("hello".into()));
        assert_eq!(obj.x, 4.);
        assert_eq!(
            obj.shape,
            ObjectShape::Rect {
                width: 16.,
                height: 10.
            }
        );
        let ClassValue {
            property_type,
            properties,
        } = &obj.properties["stats"]
        else {
            panic!()
        };
        assert_eq!(property_type, "Stats");
        assert_eq!(properties["hp"], IntValue(3));
        assert_eq!(
            properties["loot"],
            ListValue(vec![FileValue("coin.png".into())])
        );
        let tile = obj.get_tile().unwrap();
        assert_eq!(tile.id(), 5);
        assert!(std::ptr::eq(tile.get_tileset(), &*map.tilesets()[0]));
        let tile = tile.get_tile().unwrap();
        assert_eq!(
            tile.image.as_ref().unwrap().source,
            Path::new("maps/art/gem.png")
        );
        assert_eq!(tile.animation.as_ref().unwrap()[0].duration, 100);
        assert!(tile.collision.is_some());
    }

    #[test]
    fn image_layer_without_image() {
        // Tiled writes "image":"" for an image layer without an image, where
        // TMX leaves out the <image> element.
        let map = br#"{"type":"map","version":"1.10","orientation":"orthogonal","width":1,"height":1,
          "tilewidth":8,"tileheight":8,"layers":[
            {"type":"imagelayer","id":1,"name":"Empty","image":"","x":0,"y":0,"opacity":1,"visible":true},
            {"type":"imagelayer","id":2,"name":"Set","image":"bg.png","imagewidth":4,"imageheight":2,
             "x":0,"y":0,"opacity":1,"visible":true}
          ]}"#;
        let map = Loader::with_reader(|_: &Path| Ok::<_, io::Error>(&map[..]))
            .load_map("maps/map.tmj")
            .unwrap();
        let image = |i| {
            map.get_layer(i)
                .unwrap()
                .as_image_layer()
                .unwrap()
                .image
                .clone()
        };
        assert_eq!(image(0), None);
        let set = image(1).unwrap();
        assert_eq!(set.source, Path::new("maps/bg.png"));
        assert_eq!((set.width, set.height), (4, 2));
    }

    #[test]
    fn compressed_chunks_and_embedded_tileset() {
        let map = br#"{"type":"map","version":"1.10","orientation":"orthogonal","infinite":true,
          "width":0,"height":0,"tilewidth":16,"tileheight":16,
          "layers":[{"type":"tilelayer","width":2,"height":1,"encoding":"base64","compression":"zlib",
            "chunks":[{"x":-1,"y":-2,"width":2,"height":1,"data":"eJxjYmBoYGBgYAAAApgAgw=="}]}],
          "tilesets":[{"firstgid":2,"tilewidth":16,"tileheight":16,"image":"a.png","imagewidth":16,"imageheight":16}]
        }"#;
        let map = Loader::with_reader(|_: &Path| Ok::<_, io::Error>(&map[..]))
            .load_map("chunk.tmj")
            .unwrap();
        let layer = map.get_layer(0).unwrap().as_tile_layer().unwrap();
        let tile = layer.get_tile(-1, -2).unwrap();
        assert_eq!(tile.id(), 0);
        assert!(tile.flip_h);
        assert!(layer.get_tile(0, -2).is_none());
        assert_eq!(map.tilesets()[0].tilecount, 1);
    }

    #[cfg(not(feature = "xml"))]
    #[test]
    fn json_map_rejects_xml_dependencies() {
        for field in [
            r#""layers":[],"tilesets":[{"firstgid":1,"source":"tiles.tsx"}]"#,
            r#""layers":[{"type":"objectgroup","objects":[{"template":"enemy.tx"}]}]"#,
        ] {
            let map = format!(
                r#"{{"version":"1.10","orientation":"orthogonal","width":1,"height":1,"tilewidth":16,"tileheight":16,{field}}}"#
            );
            let mut loader = Loader::with_reader(|path: &Path| {
                assert_eq!(path, Path::new("map.tmj"));
                Ok::<_, io::Error>(map.as_bytes())
            });
            assert!(matches!(
                loader.load_map("map.tmj"),
                Err(Error::XmlFeatureDisabled)
            ));
        }
    }

    #[cfg(feature = "xml")]
    #[test]
    fn xml_map_can_reference_json_tileset() {
        let mut loader = Loader::with_reader(|path: &Path| -> io::Result<&[u8]> {
            Ok(match path.to_str().unwrap() {
                "map.tmx" => br#"<map version="1.10" orientation="orthogonal" width="1" height="1" tilewidth="8" tileheight="8"><tileset firstgid="1" source="tiles.tsj"/></map>"#,
                "tiles.tsj" => br#"{"type":"tileset","name":"mixed","tilewidth":8,"tileheight":8}"#,
                _ => return Err(io::ErrorKind::NotFound.into()),
            })
        });
        assert_eq!(
            loader.load_tmx_map("map.tmx").unwrap().tilesets()[0].name,
            "mixed"
        );
    }

    #[test]
    fn malformed_layer_data_is_rejected() {
        for fields in [
            r#""data":[]"#,
            r#""data":[4294967296]"#,
            r#""encoding":"base64","data":"AAAAAAA=""#,
            r#""data":[0],"compression":"zlib""#,
        ] {
            let map = format!(
                r#"{{"version":"1.10","orientation":"orthogonal","width":1,"height":1,"tilewidth":1,"tileheight":1,"layers":[{{"type":"tilelayer","width":1,"height":1,{fields}}}]}}"#
            );
            let err = Loader::with_reader(|_: &Path| Ok::<_, io::Error>(map.as_bytes()))
                .load_map("map.tmj")
                .unwrap_err();
            assert!(matches!(
                err,
                Error::InvalidTileFound
                    | Error::InvalidEncodingFormat { .. }
                    | Error::JsonDecodingError(_)
            ));
        }
    }
}
