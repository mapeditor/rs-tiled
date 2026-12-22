#[cfg(feature = "xml")]
use std::collections::HashMap;

#[cfg(feature = "json")]
use crate::parse::json::{properties, representative_tile};
use crate::{Color, Properties, TileId};
#[cfg(feature = "xml")]
use crate::{
    Result,
    parse::xml::util::{XmlElement, get_attrs, parse_tag},
    parse_properties,
};

/// Stores the data of the Wang color.
#[derive(Debug, PartialEq, Clone)]
#[cfg_attr(feature = "json", derive(serde::Deserialize))]
pub struct WangColor {
    /// The name of this color.
    pub name: String,
    /// The custom type of this color, arbitrarily set by the user.
    #[cfg_attr(feature = "json", serde(default, rename = "class"))]
    pub user_type: String,
    #[allow(missing_docs)]
    pub color: Color,
    /// The tile ID of the tile representing this color.
    #[cfg_attr(
        feature = "json",
        serde(default, deserialize_with = "representative_tile")
    )]
    pub tile: Option<TileId>,
    /// The relative probability that this color is chosen over others in case of multiple options. (defaults to 0)
    #[cfg_attr(feature = "json", serde(default))]
    pub probability: f32,
    /// The custom properties of this color.
    #[cfg_attr(feature = "json", serde(default, deserialize_with = "properties"))]
    pub properties: Properties,
}

#[cfg(feature = "xml")]
impl WangColor {
    /// Reads data from XML parser to create a WangColor.
    pub(crate) fn new<R: std::io::BufRead>(elem: XmlElement<'_, R>) -> Result<WangColor> {
        // Get common data
        let ((user_type,), (name, color, tile, probability)) = get_attrs!(
            for v in (elem.attrs) {
                Some("class") => user_type ?= v.parse::<String>(),
                "name" => name ?= v.parse::<String>(),
                "color" => color ?= v.parse(),
                "tile" => tile ?= v.parse::<i64>(),
                "probability" => probability ?= v.parse::<f32>(),
            }
            ((user_type,), (name, color, tile, probability))
        );

        let tile = if tile >= 0 { Some(tile as u32) } else { None };

        // Gather variable data
        let mut properties = HashMap::new();
        parse_tag!(elem, {
            "properties" => |elem| {
                properties = parse_properties(elem)?;
                Ok(())
            },
        });

        Ok(WangColor {
            name,
            user_type: user_type.unwrap_or_default(),
            color,
            tile,
            probability,
            properties,
        })
    }
}
