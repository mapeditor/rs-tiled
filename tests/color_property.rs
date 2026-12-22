#![cfg(any(feature = "xml", feature = "json"))]

#[cfg(feature = "xml")]
use std::io::Cursor;
use std::path::Path;

use tiled::{Color, Loader, PropertyValue};

const UNSET: PropertyValue = PropertyValue::ColorValue(Color {
    alpha: 0xff,
    red: 0,
    green: 0,
    blue: 0,
});

// Tiled saves a color property that has not been given a color yet as an
// empty string.
#[cfg(feature = "xml")]
#[test]
fn unset_color_property_in_tmx() {
    let xml = r##"<map version="1.10" orientation="orthogonal" width="1" height="1" tilewidth="8" tileheight="8">
 <properties>
  <property name="unset" type="color" value=""/>
  <property name="set" type="color" value="#ff102030"/>
  <property name="list" type="list">
   <item type="color" value=""/>
  </property>
 </properties>
</map>"##;
    let map = Loader::with_reader(|_: &Path| Ok::<_, std::io::Error>(Cursor::new(xml)))
        .load_tmx_map("map.tmx")
        .unwrap();
    assert_eq!(map.properties["unset"], UNSET);
    assert_eq!(
        map.properties["set"],
        PropertyValue::ColorValue(Color {
            alpha: 0xff,
            red: 0x10,
            green: 0x20,
            blue: 0x30,
        })
    );
    assert_eq!(
        map.properties["list"],
        PropertyValue::ListValue(vec![UNSET])
    );
}

#[cfg(feature = "xml")]
#[test]
fn malformed_color_property_in_tmx() {
    for value in ["#", "x", "#12345", "#zz102030"] {
        let xml = format!(
            r#"<map version="1.10" orientation="orthogonal" width="1" height="1" tilewidth="8" tileheight="8"><properties><property name="c" type="color" value="{value}"/></properties></map>"#
        );
        let result =
            Loader::with_reader(|_: &Path| Ok::<_, std::io::Error>(Cursor::new(xml.as_bytes())))
                .load_tmx_map("map.tmx");
        assert!(
            matches!(result, Err(tiled::Error::InvalidPropertyValue { .. })),
            "{value:?}: {result:?}"
        );
    }
}

#[cfg(feature = "json")]
#[test]
fn unset_color_property_in_json() {
    let json = br##"{"type":"map","version":"1.10","orientation":"orthogonal","width":1,"height":1,
      "tilewidth":8,"tileheight":8,"layers":[],"properties":[
        {"name":"unset","type":"color","value":""},
        {"name":"set","type":"color","value":"#ff102030"},
        {"name":"list","type":"list","value":[{"type":"color","value":""}]}
      ]}"##;
    let map = Loader::with_reader(|_: &Path| Ok::<_, std::io::Error>(&json[..]))
        .load_map("map.tmj")
        .unwrap();
    assert_eq!(map.properties["unset"], UNSET);
    assert_eq!(
        map.properties["set"],
        PropertyValue::ColorValue(Color {
            alpha: 0xff,
            red: 0x10,
            green: 0x20,
            blue: 0x30,
        })
    );
    assert_eq!(
        map.properties["list"],
        PropertyValue::ListValue(vec![UNSET])
    );
}
