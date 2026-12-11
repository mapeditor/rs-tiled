use std::path::PathBuf;

use tiled::{
    Color, FillMode, FiniteTileLayer, HorizontalAlignment, LayerType, Loader, Map, ObjectAlignment,
    ObjectShape, Properties, PropertyValue, ResourceCache, TileLayer, TileRenderSize,
    TilesetLocation, VerticalAlignment, WangId,
};

fn as_finite<'map>(data: TileLayer<'map>) -> FiniteTileLayer<'map> {
    match data {
        TileLayer::Finite(data) => data,
        TileLayer::Infinite(_) => panic!("Not a finite tile layer"),
    }
}

fn compare_everything_but_sources(r: &Map, e: &Map) {
    assert_eq!(r.version(), e.version());
    assert_eq!(r.orientation, e.orientation);
    assert_eq!(r.width, e.width);
    assert_eq!(r.height, e.height);
    assert_eq!(r.tile_width, e.tile_width);
    assert_eq!(r.tile_height, e.tile_height);
    assert_eq!(r.skew_x, e.skew_x);
    assert_eq!(r.skew_y, e.skew_y);
    assert_eq!(r.properties, e.properties);
    assert_eq!(r.background_color, e.background_color);
    assert_eq!(r.infinite(), e.infinite());
    // TODO: Also compare layers
    /*
    r.layers()
        .zip(e.layers())
        .for_each(|(r, e)| assert_eq!(r, e)); */
}

#[test]
fn test_gzip_and_zlib_encoded_and_raw_are_the_same() {
    let mut loader = Loader::new();
    let z = loader.load_tmx_map("assets/tiled_base64_zlib.tmx").unwrap();
    let g = loader.load_tmx_map("assets/tiled_base64_gzip.tmx").unwrap();
    let r = loader.load_tmx_map("assets/tiled_base64.tmx").unwrap();
    let c = Loader::new().load_tmx_map("assets/tiled_csv.tmx").unwrap();
    compare_everything_but_sources(&z, &g);
    compare_everything_but_sources(&z, &r);
    compare_everything_but_sources(&z, &c);
    #[cfg(feature = "zstd")]
    {
        let zstd = loader
            .load_tmx_map("assets/tiled_base64_zstandard.tmx")
            .unwrap();
        compare_everything_but_sources(&z, &zstd);
    }

    let layer = as_finite(c.get_layer(0).unwrap().as_tile_layer().unwrap());
    {
        assert_eq!(layer.width(), 100);
        assert_eq!(layer.height(), 100);
    }

    assert_eq!(layer.get_tile(0, 0).unwrap().id(), 34);
    assert_eq!(layer.get_tile(0, 1).unwrap().id(), 16);
    assert!(layer.get_tile(0, 2).is_none());
    assert_eq!(layer.get_tile(1, 2).unwrap().id(), 16);
    assert!((0..99).map(|x| layer.get_tile(x, 99)).all(|t| t.is_none()));
}

#[test]
fn test_external_tileset() {
    let mut loader = Loader::new();

    let r = loader.load_tmx_map("assets/tiled_base64.tmx").unwrap();
    let e = loader
        .load_tmx_map("assets/tiled_base64_external.tmx")
        .unwrap();
    compare_everything_but_sources(&r, &e);
}

#[cfg(feature = "world")]
#[test]
fn test_world() {
    let mut loader = Loader::new();

    let e = loader.load_world("assets/world/world_basic.world").unwrap();

    assert_eq!(e.maps[0].filename, "map01.tmx");
    assert_eq!(e.maps[1].x, 960);
    assert_eq!(e.maps[1].y, 0);
    assert_eq!(e.maps[1].width, Some(960));
    assert_eq!(e.maps[1].height, Some(640));
    assert_eq!(e.maps.len(), 2);
}

#[cfg(feature = "world")]
#[test]
fn test_world_pattern() {
    let mut loader = Loader::new();

    let e = loader
        .load_world("assets/world/world_pattern.world")
        .unwrap();

    assert_eq!(e.source, PathBuf::from("assets/world/world_pattern.world"));
    assert_eq!(e.maps.len(), 0);
    assert_eq!(e.patterns.len(), 3);

    let map1 = e.match_path("map-x04-y04-plains.tmx").unwrap();

    assert_eq!(map1.filename, "map-x04-y04-plains.tmx");
    assert_eq!(map1.x, 2800);
    assert_eq!(map1.y, 1680);

    let map2 = e
        .match_path(PathBuf::from("assets/overworld-x02-y02.tmx"))
        .unwrap();

    assert_eq!(map2.filename, "assets/overworld-x02-y02.tmx");
    // Test to determine if we correctly hit the second pattern
    assert_eq!(map2.x, 5472);

    let paths = vec!["bad_map.tmx", "OVERFLOW-x099-y099.tmx"];

    let errors = [
        "No match found for path: 'bad_map.tmx'",
        "Range error: Capture x * multiplierX causes overflow",
    ];

    let matches = e.match_paths(&paths);

    for (index, result) in matches.iter().enumerate() {
        assert!(result.is_err());
        assert_eq!(result.as_ref().err().unwrap().to_string(), errors[index]);
    }
}

#[test]
fn test_cache() {
    let mut loader = Loader::new();
    let e = loader
        .load_tmx_map("assets/tiled_base64_external.tmx")
        .unwrap();
    assert_eq!(
        e.tilesets()[0],
        loader.cache().get_tileset("assets/tilesheet.tsx").unwrap()
    );
    assert_eq!(
        e.tilesets()[0].image.as_ref().unwrap().source,
        PathBuf::from("assets/tilesheet.png")
    );
}

#[test]
fn test_external_sources() {
    let mut loader = Loader::new();
    let e = loader
        .load_tmx_map("assets/tiled_base64_external.tmx")
        .unwrap();
    assert_eq!(e.source, PathBuf::from("assets/tiled_base64_external.tmx"));
    assert_eq!(
        e.tilesets()[0].source,
        PathBuf::from("assets/tilesheet.tsx")
    );

    let e = loader
        .load_tmx_map("assets/tiled_object_template.tmx")
        .unwrap();
    assert_eq!(e.source, PathBuf::from("assets/tiled_object_template.tmx"));
    assert_eq!(
        loader.cache().templates.values().next().unwrap().source,
        PathBuf::from("assets/tiled_object_template.tx")
    );
}

#[test]
fn test_embedded_sources() {
    let mut loader = Loader::new();
    let e = loader.load_tmx_map("assets/tiled_base64_gzip.tmx").unwrap();

    assert_eq!(e.source, PathBuf::from("assets/tiled_base64_gzip.tmx"));
    assert_eq!(
        e.tilesets()[0].source,
        PathBuf::from("assets/tiled_base64_gzip.tmx")
    );
}

#[test]
fn test_just_tileset() {
    let mut loader = Loader::new();
    let r = loader
        .load_tmx_map("assets/tiled_base64_external.tmx")
        .unwrap();
    assert_eq!(
        r.tilesets()[0],
        loader.cache().get_tileset("assets/tilesheet.tsx").unwrap()
    );
}

#[test]
fn test_tileset_render_options() {
    let mut loader = Loader::new();

    let t = loader
        .load_tsx_tileset("assets/tilesheet_render_options.tsx")
        .unwrap();
    assert_eq!(t.tile_render_size, TileRenderSize::Grid);
    assert_eq!(t.fill_mode, FillMode::PreserveAspectFit);
    assert_eq!(t.object_alignment, ObjectAlignment::TopLeft);

    // A tileset without these attributes gets the default values.
    let t = loader.load_tsx_tileset("assets/tilesheet.tsx").unwrap();
    assert_eq!(t.tile_render_size, TileRenderSize::Tile);
    assert_eq!(t.fill_mode, FillMode::Stretch);
    assert_eq!(t.object_alignment, ObjectAlignment::Unspecified);
}

#[test]
fn test_oblique_map() {
    let r = Loader::new()
        .load_tmx_map("assets/tiled_oblique.tmx")
        .unwrap();

    assert_eq!(r.orientation, tiled::Orientation::Oblique);
    assert_eq!(r.skew_x, 16);
    assert_eq!(r.skew_y, 8);
}

#[test]
fn test_infinite_map() {
    let r = Loader::new()
        .load_tmx_map("assets/tiled_base64_zlib_infinite.tmx")
        .unwrap();

    if let TileLayer::Infinite(inf) = &r.get_layer(1).unwrap().as_tile_layer().unwrap() {
        assert_eq!(inf.get_tile(2, 10).unwrap().id(), 5);
        assert_eq!(inf.get_tile(5, 36).unwrap().id(), 73);
        assert_eq!(inf.get_tile(15, 15).unwrap().id(), 22);
    } else {
        panic!("It is wrongly recognised as a finite map");
    }
    if let TileLayer::Infinite(inf) = &r.get_layer(0).unwrap().as_tile_layer().unwrap() {
        // NW corner
        assert_eq!(inf.get_tile(-16, 0).unwrap().id(), 17);
        assert!(inf.get_tile(-17, 0).is_none());
        assert!(inf.get_tile(-16, -1).is_none());

        // SW corner
        assert_eq!(inf.get_tile(-16, 47).unwrap().id(), 17);
        assert!(inf.get_tile(-17, 47).is_none());
        assert!(inf.get_tile(-16, 48).is_none());

        // NE corner
        assert_eq!(inf.get_tile(31, 0).unwrap().id(), 17);
        assert!(inf.get_tile(31, -1).is_none());
        assert!(inf.get_tile(32, 0).is_none());

        // SE corner
        assert_eq!(inf.get_tile(31, 47).unwrap().id(), 17);
        assert!(inf.get_tile(32, 47).is_none());
        assert!(inf.get_tile(31, 48).is_none());
    } else {
        panic!("It is wrongly recognised as a finite map");
    }
}

#[test]
fn test_image_layers() {
    let r = Loader::new()
        .load_tmx_map("assets/tiled_image_layers.tmx")
        .unwrap();
    assert_eq!(r.layers().len(), 2);
    let mut image_layers = r.layers().map(|layer| {
        if let LayerType::Image(img) = layer.layer_type() {
            (img, layer)
        } else {
            panic!("Found layer that isn't an image layer")
        }
    });
    {
        let first = image_layers.next().unwrap();
        assert_eq!(first.1.name, "Image Layer 1");
        assert!(
            first.0.image.is_none(),
            "{}'s image should be None",
            first.1.name
        );
    }
    {
        let second = image_layers.next().unwrap();
        assert_eq!(second.1.name, "Image Layer 2");
        let image = second
            .0
            .image
            .as_ref()
            .unwrap_or_else(|| panic!("{}'s image shouldn't be None", second.1.name));
        assert_eq!(image.source, PathBuf::from("assets/tilesheet.png"));
        assert_eq!(image.width, 448);
        assert_eq!(image.height, 192);
    }
}

#[test]
fn test_tile_property() {
    let r = Loader::new()
        .load_tmx_map("assets/tiled_base64.tmx")
        .unwrap();
    let prop_value: String = if let Some(PropertyValue::StringValue(v)) = r.tilesets()[0]
        .get_tile(1)
        .unwrap()
        .properties
        .get("a tile property")
    {
        v.clone()
    } else {
        String::new()
    };
    assert_eq!("123", prop_value);
}

#[test]
fn test_layer_property() {
    let r = Loader::new()
        .load_tmx_map("assets/tiled_base64.tmx")
        .unwrap();
    let prop_value: String = if let Some(PropertyValue::StringValue(v)) =
        r.get_layer(0).unwrap().properties.get("prop3")
    {
        v.clone()
    } else {
        String::new()
    };
    assert_eq!("Line 1\r\nLine 2\r\nLine 3,\r\n  etc\r\n   ", prop_value);
}

#[test]
fn test_object_group_property() {
    let r = Loader::new()
        .load_tmx_map("assets/tiled_object_groups.tmx")
        .unwrap();
    let group_layer = r.get_layer(1).unwrap();
    let group_layer = group_layer.as_group_layer().unwrap();
    let sub_layer = group_layer.get_layer(0).unwrap();
    let prop_value: bool = if let Some(PropertyValue::BoolValue(v)) =
        sub_layer.properties.get("an object group property")
    {
        *v
    } else {
        false
    };
    assert!(prop_value);
}

#[test]
fn test_tileset_property() {
    let r = Loader::new()
        .load_tmx_map("assets/tiled_base64.tmx")
        .unwrap();
    let prop_value: String = if let Some(PropertyValue::StringValue(v)) =
        r.tilesets()[0].properties.get("tileset property")
    {
        v.clone()
    } else {
        String::new()
    };
    assert_eq!("tsp", prop_value);
}

#[test]
fn test_flipped() {
    let r = Loader::new()
        .load_tmx_map("assets/tiled_flipped.tmx")
        .unwrap();
    let layer = r.get_layer(0).unwrap().as_tile_layer().unwrap();

    let t1 = layer.get_tile(0, 0).unwrap();
    let t2 = layer.get_tile(1, 0).unwrap();
    let t3 = layer.get_tile(0, 1).unwrap();
    let t4 = layer.get_tile(1, 1).unwrap();
    assert_eq!(t1.id(), t2.id());
    assert_eq!(t2.id(), t3.id());
    assert_eq!(t3.id(), t4.id());
    assert!(t1.flip_d);
    assert!(t1.flip_h);
    assert!(t1.flip_v);
    assert!(!t2.flip_d);
    assert!(!t2.flip_h);
    assert!(t2.flip_v);
    assert!(!t3.flip_d);
    assert!(t3.flip_h);
    assert!(!t3.flip_v);
    assert!(t4.flip_d);
    assert!(!t4.flip_h);
    assert!(!t4.flip_v);
}

#[test]
fn test_ldk_export() {
    let r = Loader::new()
        .load_tmx_map("assets/ldk_tiled_export.tmx")
        .unwrap();
    let layer = as_finite(r.get_layer(0).unwrap().as_tile_layer().unwrap());
    {
        assert_eq!(layer.width(), 8);
        assert_eq!(layer.height(), 8);
    }
    assert!(layer.get_tile(0, 0).is_none());
    assert_eq!(layer.get_tile(0, 1).unwrap().id(), 0);
}

#[test]
fn test_parallax_layers() {
    let r = Loader::new()
        .load_tmx_map("assets/tiled_parallax.tmx")
        .unwrap();
    assert_eq!(r.render_order, tiled::RenderOrder::RightUp);
    assert_eq!(r.parallax_origin_x, 120.0);
    assert_eq!(r.parallax_origin_y, -40.5);
    for (i, layer) in r.layers().enumerate() {
        match i {
            0 => {
                assert_eq!(layer.name, "Background");
                assert_eq!(layer.parallax_x, 0.5);
                assert_eq!(layer.parallax_y, 0.75);
            }
            1 => {
                assert_eq!(layer.name, "Middle");
                assert_eq!(layer.parallax_x, 1.0);
                assert_eq!(layer.parallax_y, 1.0);
            }
            2 => {
                assert_eq!(layer.name, "Foreground");
                assert_eq!(layer.parallax_x, 2.0);
                assert_eq!(layer.parallax_y, 2.0);
            }
            _ => panic!("unexpected layer"),
        }
    }
}

#[test]
fn test_repeat() {
    let r = Loader::new()
        .load_tmx_map("assets/tiled_repeat.tmx")
        .unwrap();
    for (i, layer) in r.layers().enumerate() {
        match i {
            0 => {
                assert_eq!(layer.name, "Background");
                // Tile layers don't have repeat properties
            }
            1 => {
                assert_eq!(layer.name, "Middle");
                // Tile layers don't have repeat properties
            }
            2 => {
                assert_eq!(layer.name, "Foreground");
                // Tile layers don't have repeat properties
            }
            3 => {
                assert_eq!(layer.name, "ImageLayer");
                let image_layer = layer.as_image_layer().unwrap();
                assert!(image_layer.repeat_x);
                assert!(image_layer.repeat_y);
            }
            _ => panic!("unexpected layer"),
        }
    }
}

#[test]
fn test_capsule_object_and_blend_modes() {
    let r = Loader::new()
        .load_tmx_map("assets/tiled_object_capsule.tmx")
        .unwrap();

    assert_eq!(r.get_layer(0).unwrap().blend_mode, "multiply");

    let layer = r.get_layer(1).unwrap();
    assert_eq!(layer.blend_mode, "add");

    let objects = layer.as_object_layer().unwrap();
    assert_eq!(objects.draw_order, tiled::DrawOrder::Index);

    let capsule = objects.get_object(0).unwrap();
    assert_eq!(
        capsule.shape,
        ObjectShape::Capsule {
            width: 16.0,
            height: 48.0
        }
    );
    assert_eq!(capsule.opacity, 0.5);

    // An object without an opacity attribute gets the default value.
    assert_eq!(objects.get_object(1).unwrap().opacity, 1.0);
}

#[test]
fn test_object_property() {
    let r = Loader::new()
        .load_tmx_map("assets/tiled_object_property.tmx")
        .unwrap();
    // An object layer without a draworder attribute gets the default value.
    assert_eq!(
        r.get_layer(1)
            .unwrap()
            .as_object_layer()
            .unwrap()
            .draw_order,
        tiled::DrawOrder::TopDown
    );
    let layer = r.get_layer(1).unwrap();
    let prop_value = if let Some(PropertyValue::ObjectValue(v)) = layer
        .as_object_layer()
        .unwrap()
        .get_object(0)
        .unwrap()
        .properties
        .get("object property")
    {
        *v
    } else {
        0
    };
    assert_eq!(3, prop_value);
}

#[test]
fn test_object_list_property() {
    let r = Loader::new()
        .load_tmx_map("assets/tiled_object_list_property.tmx")
        .unwrap();
    let layer = r.get_layer(1).unwrap();
    let prop_value = if let Some(PropertyValue::ListValue(v)) = layer
        .as_object_layer()
        .unwrap()
        .get_object(0)
        .unwrap()
        .properties
        .get("list property")
    {
        v.clone()
    } else {
        vec![]
    };
    assert_eq!(
        vec![
            PropertyValue::ObjectValue(4),
            PropertyValue::ObjectValue(3),
            PropertyValue::BoolValue(true),
        ],
        prop_value
    );
}

#[test]
fn test_object_nested_list_property() {
    let r = Loader::new()
        .load_tmx_map("assets/tiled_object_nested_list_property.tmx")
        .unwrap();
    let layer = r.get_layer(1).unwrap();
    let objects = layer.as_object_layer().unwrap();
    let prop_value = if let Some(PropertyValue::ListValue(v)) = objects
        .get_object(0)
        .unwrap()
        .properties
        .get("list property")
    {
        v.clone()
    } else {
        vec![]
    };
    assert_eq!(
        vec![
            PropertyValue::ObjectValue(4),
            PropertyValue::ObjectValue(3),
            PropertyValue::BoolValue(true),
            PropertyValue::ListValue(vec![
                PropertyValue::BoolValue(false),
                PropertyValue::BoolValue(true),
                PropertyValue::ListValue(vec![
                    PropertyValue::BoolValue(false),
                    PropertyValue::BoolValue(true),
                ])
            ]),
            PropertyValue::ListValue(vec![PropertyValue::ClassValue {
                property_type: "ListClass".to_string(),
                properties: Properties::from([(
                    "list".to_string(),
                    PropertyValue::ListValue(vec![PropertyValue::ClassValue {
                        property_type: "Class".to_string(),
                        properties: Properties::from([
                            (
                                "member_1".to_string(),
                                PropertyValue::StringValue("test".to_string())
                            ),
                            ("member_2".to_string(), PropertyValue::IntValue(10))
                        ])
                    }])
                ),])
            }]),
            PropertyValue::IntValue(7),
        ],
        prop_value
    );

    // The properties of the objects following the nested list must be unaffected by its parsing.
    for index in 1..=2 {
        assert_eq!(
            objects
                .get_object(index)
                .unwrap()
                .properties
                .get("object property"),
            Some(&PropertyValue::ObjectValue(0)),
            "property of object {} was corrupted by list parsing",
            index
        );
    }
}

#[test]
fn test_class_property() {
    let r = Loader::new()
        .load_tmx_map("assets/tiled_class_property.tmx")
        .unwrap();
    let layer = r.get_layer(1).unwrap();
    if let Some(PropertyValue::ClassValue {
        property_type,
        properties,
    }) = layer
        .as_object_layer()
        .unwrap()
        .get_object(0)
        .unwrap()
        .properties
        .get("class property")
    {
        assert_eq!(property_type, "test_type");
        assert_eq!(
            properties.get("test_property_1").unwrap(),
            &PropertyValue::IntValue(3)
        );
    } else {
        panic!("Expected class property");
    };
}

#[test]
fn test_tint_color() {
    let r = Loader::new()
        .load_tmx_map("assets/tiled_image_layers.tmx")
        .unwrap();
    assert_eq!(
        r.get_layer(0).unwrap().tint_color,
        Some(Color {
            alpha: 0x12,
            red: 0x34,
            green: 0x56,
            blue: 0x78,
        })
    );
    assert_eq!(
        r.get_layer(1).unwrap().tint_color,
        Some(Color {
            alpha: 0xFF,
            red: 0x12,
            green: 0x34,
            blue: 0x56,
        })
    );
}

#[test]
fn test_group_layers() {
    let r = Loader::new()
        .load_tmx_map("assets/tiled_group_layers.tmx")
        .unwrap();

    // Depth = 0
    let layer_tile_1 = r.get_layer(0).unwrap();
    let layer_group_1 = r.get_layer(1).unwrap();
    let layer_group_2 = r.get_layer(2).unwrap();
    assert!(layer_group_1.locked);
    assert!(!layer_group_2.locked);

    assert_eq!(
        Some(&PropertyValue::StringValue("value1".to_string())),
        layer_tile_1.properties.get("key")
    );
    assert_eq!(
        Some(&PropertyValue::ColorValue(Color {
            alpha: 0x12,
            red: 0x34,
            green: 0x56,
            blue: 0x78,
        })),
        layer_group_1.properties.get("key")
    );
    assert_eq!(
        Some(&PropertyValue::StringValue("value5".to_string())),
        layer_group_2.properties.get("key")
    );

    // Depth = 1
    let layer_group_1 = layer_group_1.as_group_layer().unwrap();
    let layer_tile_2 = layer_group_1.get_layer(0).unwrap();
    assert!(!layer_tile_2.locked);
    let layer_group_2 = layer_group_2.as_group_layer().unwrap();
    let layer_group_3 = layer_group_2.get_layer(0).unwrap();
    assert_eq!(
        Some(&PropertyValue::StringValue("value2".to_string())),
        layer_tile_2.properties.get("key")
    );
    assert_eq!(
        Some(&PropertyValue::StringValue("value6".to_string())),
        layer_group_3.properties.get("key")
    );

    // Depth = 2
    let layer_group_3 = layer_group_3.as_group_layer().unwrap();
    let layer_tile_3 = layer_group_3.get_layer(0).unwrap();
    assert_eq!(
        Some(&PropertyValue::StringValue("value3".to_string())),
        layer_tile_3.properties.get("key")
    );
}

#[test]
fn test_object_template_property() {
    let r = Loader::new()
        .load_tmx_map("assets/tiled_object_template.tmx")
        .unwrap();

    let object_layer = r.get_layer(1).unwrap().as_object_layer().unwrap();
    let object = object_layer.get_object(0).unwrap(); // The templated object
    let object_nt = object_layer.get_object(1).unwrap(); // The non-templated object
    let object_resized = object_layer.get_object(2).unwrap(); // The resized templated object

    // Test core properties
    assert_eq!(
        object.shape,
        ObjectShape::Rect {
            width: 32.0,
            height: 32.0,
        }
    );
    assert_eq!(object.x, 32.0);
    assert_eq!(object.y, 32.0);
    assert_eq!(
        object_resized.shape,
        ObjectShape::Rect {
            width: 64.0,
            height: 32.0,
        }
    );

    // Test properties are copied over
    assert_eq!(
        Some(&PropertyValue::IntValue(1)),
        object.properties.get("property")
    );

    // Test tileset handling
    assert_eq!(
        object.get_tile().unwrap().get_tileset().name,
        "tilesheet_template"
    );
    assert_eq!(
        object_nt.get_tile().unwrap().get_tileset().name,
        "tilesheet"
    );
    assert!(matches!(
        object.get_tile().unwrap().tileset_location(),
        TilesetLocation::Template(..)
    ));
    assert_eq!(
        object_nt.get_tile().unwrap().tileset_location(),
        &TilesetLocation::Map(0)
    );
    assert_eq!(object.get_tile().unwrap().id(), 44);
    assert_eq!(object_nt.get_tile().unwrap().id(), 44);
}

#[test]
fn test_flipped_tile_objects() {
    let r = Loader::new()
        .load_tmx_map("assets/tiled_object_template.tmx")
        .unwrap();
    let object_layer = r.get_layer(1).unwrap().as_object_layer().unwrap();

    // Unflipped tile object
    let tile = object_layer.get_object(1).unwrap().get_tile().unwrap();
    assert_eq!(tile.id(), 44);
    assert!(!tile.flip_h);
    assert!(!tile.flip_v);
    assert!(!tile.flip_d);

    // Tile object flipped both horizontally and vertically
    let tile = object_layer.get_object(3).unwrap().get_tile().unwrap();
    assert_eq!(tile.id(), 44);
    assert!(tile.flip_h);
    assert!(tile.flip_v);
    assert!(!tile.flip_d);

    // Tile object flipped diagonally
    let tile = object_layer.get_object(4).unwrap().get_tile().unwrap();
    assert_eq!(tile.id(), 44);
    assert!(!tile.flip_h);
    assert!(!tile.flip_v);
    assert!(tile.flip_d);
}

#[test]
fn test_templates() {
    let mut loader = Loader::new();
    let map = loader.load_tmx_map("assets/templates/example.tmx").unwrap();

    assert_eq!(loader.cache().templates.len(), 3);
    assert_eq!(
        if let LayerType::Tiles(x) = map.get_layer(0).unwrap().layer_type() {
            x
        } else {
            panic!()
        }
        .get_tile(0, 0)
        .unwrap()
        .get_tileset()
        .image
        .as_ref()
        .unwrap()
        .source
        .canonicalize()
        .unwrap(),
        PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/tilesheet.png"))
            .canonicalize()
            .unwrap()
    );
}

#[test]
fn test_reading_wang_sets() {
    let mut loader = Loader::new();
    let map = loader
        .load_tmx_map("assets/tiled_csv_wangsets.tmx")
        .unwrap();

    // We will pick some random data from the wangsets for tessting
    let tileset = map.tilesets().first().unwrap();
    assert_eq!(
        tileset.transformations,
        tiled::Transformations {
            hflip: true,
            vflip: true,
            rotate: false,
            prefer_untransformed: true,
        }
    );
    assert_eq!(tileset.wang_sets.len(), 3);
    let wangset_1 = tileset.wang_sets.first().unwrap();
    assert_eq!(wangset_1.user_type, "VoidSet");
    assert_eq!(wangset_1.wang_colors[0].user_type, "VoidColor");
    let wangset_2 = tileset.wang_sets.get(1).unwrap();
    let tile_10 = wangset_2.wang_tiles.get(&10).unwrap();
    assert_eq!(tile_10.wang_id, WangId([2u8, 2, 0, 2, 0, 2, 2, 2]));
    let wangset_3 = tileset.wang_sets.get(2).unwrap();
    let color_2 = wangset_3.wang_colors.get(1).unwrap();
    let readed_damage = color_2.properties.get("Damage").unwrap();
    let damage_value = &PropertyValue::FloatValue(32.1);
    assert_eq!(readed_damage, damage_value);
}

#[test]
fn test_text_object() {
    let mut loader = Loader::new();
    let map = loader.load_tmx_map("assets/tiled_text_object.tmx").unwrap();

    let group = map.get_layer(0).unwrap().as_object_layer().unwrap();
    match &group.objects().next().unwrap().shape {
        ObjectShape::Text {
            font_family,
            pixel_size,
            wrap,
            color,
            bold,
            italic,
            underline,
            strikeout,
            kerning,
            halign,
            valign,
            text,
            width,
            height,
        } => {
            assert_eq!(font_family.as_str(), "sans-serif");
            assert_eq!(*pixel_size, 16);
            assert!(!(*wrap));
            assert_eq!(
                *color,
                Color {
                    red: 85,
                    green: 255,
                    blue: 127,
                    alpha: 100
                }
            );
            assert!(*bold);
            assert!(*italic);
            assert!(*underline);
            assert!(*strikeout);
            assert!(*kerning);
            assert_eq!(*halign, HorizontalAlignment::Center);
            assert_eq!(*valign, VerticalAlignment::Bottom);
            assert_eq!(text.as_str(), "Test");
            assert_eq!(*width, 87.7188);
            assert_eq!(*height, 21.7969);
        }
        _ => panic!(),
    };
}

#[test]
fn tilesets_without_tilecount_or_columns() {
    let map = Loader::new()
        .load_tmx_map("assets/legacy_tilesets.tmx")
        .unwrap();
    let sheet = &map.tilesets()[0];
    assert_eq!((sheet.columns, sheet.tilecount), (3, 6));
    assert!(sheet.get_tile(5).is_some());
    assert!(sheet.get_tile(6).is_none());

    let collection = &map.tilesets()[1];
    assert_eq!((collection.columns, collection.tilecount), (0, 2));
    assert!(collection.get_tile(1).is_none());
    assert!(collection.get_tile(7).is_some());
    let mut ids: Vec<_> = collection.tiles().map(|(id, _)| id).collect();
    ids.sort_unstable();
    assert_eq!(ids, [0, 7]);

    let layer = as_finite(map.get_layer(0).unwrap().as_tile_layer().unwrap());
    assert_eq!(layer.get_tile(0, 0).unwrap().id(), 5);
    assert_eq!(layer.get_tile(1, 0).unwrap().id(), 7);
}

#[cfg(feature = "json")]
#[test]
fn tile_image_rect_with_optional_json_image_dimensions() {
    for (dimensions, expected_uvs) in [
        ("", false),
        (r#", "imagewidth": 16"#, false),
        (r#", "imageheight": 8"#, false),
        (r#", "imagewidth": -1, "imageheight": 8"#, false),
        (r#", "imagewidth": 16, "imageheight": -1"#, false),
        (r#", "imagewidth": 16, "imageheight": 8"#, true),
    ] {
        let json = format!(
            r#"{{"name":"sheet","tilewidth":8,"tileheight":8,"tilecount":2,
                 "columns":2,"image":"sheet.png"{dimensions}}}"#
        );
        let mut loader =
            Loader::with_reader(|_: &std::path::Path| std::io::Result::Ok(json.as_bytes()));
        let sheet = loader.load_json_tileset("sheet.tsj").unwrap();

        assert_eq!(
            sheet
                .tile_image_rect(1)
                .map(|(_, rect)| (rect.x, rect.y, rect.width, rect.height)),
            Some((8, 0, 8, 8)),
            "dimensions: {dimensions:?}"
        );
        assert_eq!(
            sheet.tile_uvs(1, false).map(|(_, uvs)| uvs),
            expected_uvs.then_some([[0.5, 0.0], [1.0, 1.0]]),
            "dimensions: {dimensions:?}"
        );
        assert_eq!(
            sheet.tile_uvs(1, true).map(|(_, uvs)| uvs),
            expected_uvs.then_some([[0.5, 1.0], [1.0, 0.0]]),
            "dimensions: {dimensions:?}"
        );
    }
}

#[test]
fn tile_uvs_for_spritesheet_with_margin_and_spacing() {
    let xml = br#"<tileset name="sheet" tilewidth="8" tileheight="4"
                           tilecount="4" columns="2" spacing="2" margin="2">
        <image source="sheet.png" width="32" height="16"/>
        <tile id="9" class="metadata-only"/>
    </tileset>"#;
    let mut loader = Loader::with_reader(|_: &std::path::Path| std::io::Result::Ok(&xml[..]));
    let mut sheet = loader.load_tsx_tileset("sheet.tsx").unwrap();

    let (image, rect) = sheet.tile_image_rect(3).unwrap();
    assert!(std::ptr::eq(image, sheet.image.as_ref().unwrap()));
    assert_eq!((rect.x, rect.y, rect.width, rect.height), (12, 8, 8, 4));
    assert!(sheet.tile_image_rect(4).is_none());
    assert!(sheet.tile_image_rect(9).is_none());

    assert_eq!(
        sheet.tile_uvs(3, false),
        Some((image, [[0.375, 0.5], [0.625, 0.75]]))
    );
    assert_eq!(
        sheet.tile_uvs(3, true),
        Some((image, [[0.375, 0.5], [0.625, 0.25]]))
    );
    assert_eq!(sheet.tile_uvs(4, false), None);
    assert_eq!(sheet.tile_uvs(9, false), None);
    sheet.columns = 0;
    assert_eq!(sheet.tile_uvs(0, false), None);
}

#[test]
fn tile_uvs_for_sparse_image_collection() {
    let xml = br#"<tileset name="collection" tilewidth="16" tileheight="16" columns="0">
        <tile id="2" x="4" y="2" width="8" height="4">
            <image source="tile.png" width="16" height="8"/>
        </tile>
        <tile id="7">
            <image source="whole.png" width="8" height="8"/>
        </tile>
        <tile id="11" x="6" width="4">
            <image source="too-small.png" width="8" height="8"/>
        </tile>
        <tile id="12" y="7" height="2">
            <image source="too-short.png" width="8" height="8"/>
        </tile>
        <tile id="13" width="0">
            <image source="empty-rect.png" width="8" height="8"/>
        </tile>
    </tileset>"#;
    let mut loader = Loader::with_reader(|_: &std::path::Path| std::io::Result::Ok(&xml[..]));
    let collection = loader.load_tsx_tileset("collection.tsx").unwrap();

    let (image, rect) = collection.tile_image_rect(2).unwrap();
    assert!(image.source.ends_with("tile.png"));
    assert_eq!((rect.x, rect.y, rect.width, rect.height), (4, 2, 8, 4));
    for (id, expected) in [(11, (6, 0, 4, 8)), (12, (0, 7, 8, 2))] {
        let (_, rect) = collection.tile_image_rect(id).unwrap();
        assert_eq!((rect.x, rect.y, rect.width, rect.height), expected);
    }
    for invalid in [1, 13] {
        assert!(collection.tile_image_rect(invalid).is_none());
    }

    assert_eq!(
        collection.tile_uvs(2, false),
        Some((image, [[0.25, 0.25], [0.75, 0.75]]))
    );
    assert_eq!(
        collection.tile_uvs(2, true),
        Some((image, [[0.25, 0.75], [0.75, 0.25]]))
    );
    assert_eq!(
        collection.tile_uvs(7, false).map(|(_, uvs)| uvs),
        Some([[0.0, 0.0], [1.0, 1.0]])
    );
    assert_eq!(collection.tile_uvs(1, false), None);
    assert_eq!(
        collection.tile_uvs(11, false).unwrap().1,
        [[0.75, 0.0], [1.25, 1.0]]
    );
    assert_eq!(
        collection.tile_uvs(12, false).unwrap().1,
        [[0.0, 0.875], [1.0, 1.125]]
    );
    assert_eq!(
        collection.tile_uvs(12, true).unwrap().1,
        [[0.0, 0.125], [1.0, -0.125]]
    );
    assert_eq!(collection.tile_uvs(13, false), None);
}

#[test]
fn tile_image_rects_distinguish_images_with_identical_uvs() {
    let xml = br#"<tileset name="collection" tilewidth="16" tileheight="16" columns="0">
        <tile id="2"><image source="first.png" width="8" height="16"/></tile>
        <tile id="7"><image source="second.png" width="16" height="8"/></tile>
    </tileset>"#;
    let mut loader = Loader::with_reader(|_: &std::path::Path| std::io::Result::Ok(&xml[..]));
    let collection = loader.load_tsx_tileset("collection.tsx").unwrap();

    let (first_image, first_rect) = collection.tile_image_rect(2).unwrap();
    let (second_image, second_rect) = collection.tile_image_rect(7).unwrap();
    assert!(first_image.source.ends_with("first.png"));
    assert!(second_image.source.ends_with("second.png"));
    assert_eq!((first_rect.width, first_rect.height), (8, 16));
    assert_eq!((second_rect.width, second_rect.height), (16, 8));
    let (first_source, first_uvs) = collection.tile_uvs(2, false).unwrap();
    let (second_source, second_uvs) = collection.tile_uvs(7, false).unwrap();
    assert!(std::ptr::eq(first_source, first_image));
    assert!(std::ptr::eq(second_source, second_image));
    assert_eq!(first_uvs, second_uvs);
}

#[test]
fn sheet_tiles_share_default_metadata() {
    let xml = br#"<tileset name="sheet" tilewidth="8" tileheight="8" tilecount="4">
        <image source="sheet.png" width="16" height="16"/>
        <tile id="1" class="override"/>
        <tile id="9" class="extra"/>
    </tileset>"#;
    let mut loader = Loader::with_reader(|_: &std::path::Path| std::io::Result::Ok(&xml[..]));
    let mut sheet = loader.load_tsx_tileset("sheet.tsx").unwrap();

    assert!(std::ptr::eq(
        &*sheet.get_tile(0).unwrap(),
        &*sheet.get_tile(2).unwrap()
    ));
    assert_eq!(*sheet.get_tile(0).unwrap(), tiled::TileData::default());
    assert_eq!(sheet.get_tile(1).unwrap().user_type, "override");
    assert_eq!(sheet.get_tile(9).unwrap().user_type, "extra");
    assert!(sheet.get_tile(4).is_none());

    // Public metadata edits did not affect which tile IDs existed before.
    sheet.tilecount = 0;
    sheet.image = None;
    let mut tiles = sheet.tiles();
    assert_eq!(tiles.len(), 5);
    let mut ids = Vec::new();
    while let Some((id, tile)) = tiles.next() {
        ids.push(id);
        assert_eq!(tiles.len(), 5 - ids.len());
        assert!(std::ptr::eq(&*tile, &*sheet.get_tile(id).unwrap()));
    }
    ids.sort_unstable();
    assert_eq!(ids, [0, 1, 2, 3, 9]);
}

#[test]
fn sheet_equality_compares_logical_tiles() {
    fn sheet(count: u32, extra: &str) -> tiled::Tileset {
        let xml = format!(
            r#"<tileset name="sheet" tilewidth="8" tileheight="8" tilecount="{count}">
                <image source="sheet.png" width="16" height="16"/>
                {extra}
            </tileset>"#
        );
        Loader::with_reader(|_: &std::path::Path| std::io::Result::Ok(xml.as_bytes()))
            .load_tsx_tileset("sheet.tsx")
            .unwrap()
    }

    let implicit = sheet(4, "");
    let explicit = sheet(4, r#"<tile id="0" probability="0"/>"#);
    assert_eq!(implicit, explicit);
    assert_eq!(explicit, implicit);
    assert_ne!(implicit, sheet(4, r#"<tile id="0" probability="1"/>"#));

    let mut shorter = sheet(3, r#"<tile id="3" probability="0"/>"#);
    shorter.tilecount = 4;
    assert_eq!(implicit, shorter);
    let mut different_ids = sheet(3, r#"<tile id="4" probability="0"/>"#);
    different_ids.tilecount = 4;
    assert_ne!(implicit, different_ids);
}

#[test]
fn embedded_tileset_reports_tilecount_overflow() {
    let map = br#"<map version="1.0" orientation="orthogonal" width="1" height="1" tilewidth="1" tileheight="1">
        <tileset firstgid="1" tilewidth="1" tileheight="1">
            <image source="sheet.png" width="65536" height="65536"/>
        </tileset>
    </map>"#;
    let mut loader = Loader::with_reader(|_: &std::path::Path| std::io::Result::Ok(&map[..]));
    let error = loader.load_tmx_map("overflow.tmx").unwrap_err();
    assert!(
        matches!(error, tiled::Error::MalformedAttributes(ref message) if message == "Tile count exceeds u32"),
        "{error}"
    );
}

#[test]
fn embedded_tileset_preserves_image_attribute_errors() {
    let map = br#"<map version="1.0" orientation="orthogonal" width="1" height="1" tilewidth="32" tileheight="32">
        <tileset firstgid="1" tilewidth="32" tileheight="32" tilecount="1">
            <image source="sheet.png"/>
        </tileset>
    </map>"#;
    let mut loader = Loader::with_reader(|_: &std::path::Path| std::io::Result::Ok(&map[..]));
    let error = loader.load_tmx_map("missing-size.tmx").unwrap_err();
    assert!(
        matches!(error, tiled::Error::MalformedAttributes(ref message) if message == "Missing attribute: width"),
        "{error}"
    );
}

#[test]
fn tile_uvs_bottom_origin_preserves_a_one_pixel_crop() {
    let xml = br#"<tileset name="tall" tilewidth="1" tileheight="1" columns="0">
        <tile id="0" x="0" y="33554431" width="1" height="1">
            <image source="tile.png" width="1" height="33554432"/>
        </tile>
    </tileset>"#;
    let mut loader = Loader::with_reader(|_: &std::path::Path| std::io::Result::Ok(&xml[..]));
    let tileset = loader.load_tsx_tileset("tall.tsx").unwrap();

    // A one-pixel UV distance from the bottom is exactly representable here.
    let one_pixel = 1.0 / 33_554_432.0;
    assert_eq!(
        tileset.tile_uvs(0, true).map(|(_, uvs)| uvs),
        Some([[0.0, one_pixel], [1.0, 0.0]])
    );
}
