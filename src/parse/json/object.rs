use std::sync::Arc;

use serde::Deserialize;

use crate::{
    Color, HorizontalAlignment, MapTilesetGid, ObjectAttributes, ObjectData, ObjectShape,
    ObjectTileData, Properties, ResourceCache, ResourceReader, Result, Template, Tileset,
    VerticalAlignment,
};

use super::{Context, properties, yes};

#[derive(Deserialize)]
pub(super) struct Object {
    #[serde(flatten)]
    attrs: ObjectAttributes,
    gid: Option<u32>,
    template: Option<String>,
    #[serde(default)]
    point: bool,
    #[serde(default)]
    ellipse: bool,
    #[serde(default)]
    capsule: bool,
    polygon: Option<Vec<Point>>,
    polyline: Option<Vec<Point>>,
    text: Option<Text>,
    #[serde(default, deserialize_with = "properties")]
    properties: Properties,
}

#[derive(Deserialize)]
struct Point {
    x: f32,
    y: f32,
}

#[derive(Deserialize)]
struct Text {
    text: String,
    fontfamily: Option<String>,
    pixelsize: Option<usize>,
    color: Option<Color>,
    #[serde(default)]
    bold: bool,
    #[serde(default)]
    italic: bool,
    #[serde(default)]
    underline: bool,
    #[serde(default)]
    strikeout: bool,
    #[serde(default = "yes")]
    kerning: bool,
    #[serde(default)]
    wrap: bool,
    #[serde(default)]
    halign: HorizontalAlignment,
    #[serde(default)]
    valign: VerticalAlignment,
}

impl Object {
    pub(super) fn resolve(
        self,
        ctx: &mut Context<'_, impl ResourceReader, impl ResourceCache>,
        tilesets: &[MapTilesetGid],
        for_tileset: Option<Arc<Tileset>>,
    ) -> Result<ObjectData> {
        let tile = self
            .gid
            .and_then(|bits| ObjectTileData::from_bits(bits, tilesets, for_tileset));
        let template = self
            .template
            .map(|s| {
                let path = ctx.directory()?.join(s);
                Template::load(&path, ctx.reader, ctx.cache)
            })
            .transpose()?;
        let (x, y) = (self.attrs.x, self.attrs.y);
        self.attrs
            .finish(tile, template.as_deref(), |width, height| {
                let points = |v: Vec<Point>| v.into_iter().map(|p| (p.x, p.y)).collect();
                let shape = if self.point {
                    Some(ObjectShape::Point(x, y))
                } else if self.ellipse {
                    Some(ObjectShape::Ellipse { width, height })
                } else if self.capsule {
                    Some(ObjectShape::Capsule { width, height })
                } else if let Some(p) = self.polygon {
                    Some(ObjectShape::Polygon { points: points(p) })
                } else if let Some(p) = self.polyline {
                    Some(ObjectShape::Polyline { points: points(p) })
                } else {
                    self.text.map(|t| ObjectShape::Text {
                        font_family: t.fontfamily.unwrap_or_else(|| "sans-serif".into()),
                        pixel_size: t.pixelsize.unwrap_or(16),
                        color: t.color.unwrap_or(Color {
                            alpha: 255,
                            red: 0,
                            green: 0,
                            blue: 0,
                        }),
                        bold: t.bold,
                        italic: t.italic,
                        wrap: t.wrap,
                        underline: t.underline,
                        strikeout: t.strikeout,
                        kerning: t.kerning,
                        halign: t.halign,
                        valign: t.valign,
                        text: t.text,
                        width,
                        height,
                    })
                };
                Ok((shape, self.properties))
            })
    }
}
