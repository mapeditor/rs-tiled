use std::collections::HashMap;

use serde::{Deserialize, Deserializer, de::Error};

use crate::{
    Frame, ImageRect, Properties, ResourceCache, ResourceReader, Result, TileData, TileId, Tileset,
    TilesetProperties, Transformations, WangColor, WangId, WangSet, WangTile,
};

use super::{
    Context,
    layer::{ImageFields, Objects},
    one, properties,
};

#[derive(Deserialize, Default)]
struct Offset {
    x: i32,
    y: i32,
}

#[derive(Deserialize)]
enum TilesetKind {
    #[serde(rename = "tileset")]
    Tileset,
}

#[derive(Deserialize)]
pub(super) struct TilesetFile {
    #[serde(rename = "type")]
    _kind: Option<TilesetKind>,
    #[serde(flatten)]
    attributes: TilesetProperties,
    #[serde(default)]
    tileoffset: Offset,
    #[serde(default)]
    transformations: Transformations,
    #[serde(flatten)]
    image: ImageFields,
    #[serde(default)]
    tiles: Vec<Tile>,
    #[serde(default)]
    wangsets: Vec<WangSetFile>,
    #[serde(default, deserialize_with = "properties")]
    properties: Properties,
}

#[derive(Deserialize)]
struct Tile {
    id: u32,
    #[serde(default, rename = "type", alias = "class")]
    class: String,
    #[serde(default = "one")]
    probability: f32,
    #[serde(flatten)]
    image: ImageFields,
    #[serde(default)]
    x: i32,
    #[serde(default)]
    y: i32,
    width: Option<i32>,
    height: Option<i32>,
    animation: Option<Vec<Frame>>,
    objectgroup: Option<Objects>,
    #[serde(default, deserialize_with = "properties")]
    properties: Properties,
}

#[derive(Deserialize)]
struct WangSetFile {
    #[serde(flatten)]
    wang_set: WangSet,
    // Combined into a single list of colors since Tiled 1.5
    #[serde(default)]
    edgecolors: Vec<WangColor>,
    #[serde(default)]
    cornercolors: Vec<WangColor>,
}

impl WangSetFile {
    fn resolve(mut self) -> WangSet {
        self.wang_set
            .add_legacy_colors(self.edgecolors, self.cornercolors);
        self.wang_set
    }
}

impl TilesetFile {
    pub(super) fn resolve(
        self,
        ctx: &mut Context<'_, impl ResourceReader, impl ResourceCache>,
    ) -> Result<Tileset> {
        let image = self.image.resolve(ctx.directory()?);
        let mut tiles = HashMap::new();
        for t in self.tiles {
            let image = t.image.resolve(ctx.directory()?);
            let image_rect = image.as_ref().map(|i| ImageRect {
                x: t.x,
                y: t.y,
                width: t.width.unwrap_or(i.width),
                height: t.height.unwrap_or(i.height),
            });
            let collision = t.objectgroup.map(|o| o.resolve(ctx, &[])).transpose()?;
            tiles.insert(
                t.id,
                TileData {
                    image,
                    image_rect,
                    properties: t.properties,
                    animation: t.animation,
                    probability: t.probability,
                    user_type: t.class,
                    collision,
                },
            );
        }
        Tileset::from_parts(
            ctx.path.to_owned(),
            self.attributes,
            image,
            tiles,
            self.wangsets
                .into_iter()
                .map(WangSetFile::resolve)
                .collect(),
            self.properties,
            (self.tileoffset.x, self.tileoffset.y),
            self.transformations,
        )
    }
}

pub(crate) fn representative_tile<'de, D: Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<u32>, D::Error> {
    match i64::deserialize(d)? {
        -1 => Ok(None),
        n => u32::try_from(n).map(Some).map_err(D::Error::custom),
    }
}

pub(crate) fn wang_tiles<'de, D: Deserializer<'de>>(
    d: D,
) -> std::result::Result<HashMap<TileId, WangTile>, D::Error> {
    #[derive(Deserialize)]
    struct JsonWangTile {
        tileid: TileId,
        wangid: WangId,
    }

    Ok(Vec::<JsonWangTile>::deserialize(d)?
        .into_iter()
        .map(|t| (t.tileid, WangTile { wang_id: t.wangid }))
        .collect())
}
