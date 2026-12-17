use serde::Deserialize;

use crate::{
    Color, DrawOrder, Error, FiniteTileLayerData, GroupLayerData, Image, ImageLayerData,
    InfiniteTileLayerData, InternalChunk, LayerData, LayerDataType, LayerTileData, MapTilesetGid,
    ObjectLayerData, Properties, ResourceCache, ResourceReader, Result, TileLayerData, decode_text,
};

use super::{Context, object::Object, one, properties, yes};

#[derive(Deserialize)]
pub(super) struct Layer {
    #[serde(default)]
    id: u32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    class: String,
    #[serde(default = "yes")]
    visible: bool,
    #[serde(default)]
    locked: bool,
    #[serde(default)]
    offsetx: f32,
    #[serde(default)]
    offsety: f32,
    #[serde(default = "one")]
    parallaxx: f32,
    #[serde(default = "one")]
    parallaxy: f32,
    #[serde(default = "one")]
    opacity: f32,
    mode: Option<String>,
    tintcolor: Option<Color>,
    #[serde(default, deserialize_with = "properties")]
    properties: Properties,
    #[serde(flatten)]
    kind: LayerKind,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum LayerKind {
    TileLayer {
        width: u32,
        height: u32,
        encoding: Option<String>,
        compression: Option<String>,
        data: Option<Data>,
        chunks: Option<Vec<Chunk>>,
    },
    ObjectGroup(Objects),
    ImageLayer {
        #[serde(flatten)]
        image: ImageFields,
        #[serde(default)]
        repeatx: bool,
        #[serde(default)]
        repeaty: bool,
    },
    Group {
        layers: Vec<Layer>,
    },
}

#[derive(Deserialize)]
pub(super) struct ImageFields {
    image: Option<String>,
    #[serde(default)]
    imagewidth: i32,
    #[serde(default)]
    imageheight: i32,
    transparentcolor: Option<Color>,
}

impl ImageFields {
    pub(super) fn resolve(self, dir: &std::path::Path) -> Option<Image> {
        // Tiled writes an empty path for an image layer without an image.
        self.image
            .filter(|path| !path.is_empty())
            .map(|path| Image {
                source: dir.join(path),
                width: self.imagewidth,
                height: self.imageheight,
                transparent_colour: self.transparentcolor,
            })
    }
}

#[derive(Deserialize)]
pub(super) struct Objects {
    objects: Vec<Object>,
    color: Option<Color>,
    #[serde(default)]
    draworder: DrawOrder,
}

impl Objects {
    pub(super) fn resolve(
        self,
        ctx: &mut Context<'_, impl ResourceReader, impl ResourceCache>,
        tilesets: &[MapTilesetGid],
    ) -> Result<ObjectLayerData> {
        let objects = self
            .objects
            .into_iter()
            .map(|o| o.resolve(ctx, tilesets, None))
            .collect::<Result<_>>()?;
        Ok(ObjectLayerData {
            objects,
            colour: self.color,
            draw_order: self.draworder,
        })
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Data {
    Gids(Vec<u32>),
    Base64(String),
}

#[derive(Deserialize)]
struct Chunk {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    data: Data,
}

impl Data {
    fn tiles(
        self,
        width: u32,
        height: u32,
        encoding: Option<&str>,
        compression: Option<&str>,
        tilesets: &[MapTilesetGid],
    ) -> Result<Vec<Option<LayerTileData>>> {
        let tiles = match (self, encoding, compression) {
            (Self::Gids(gids), None | Some("csv"), None) => gids
                .into_iter()
                .map(|gid| LayerTileData::from_bits(gid, tilesets))
                .collect(),
            (Self::Base64(s), Some("base64"), _) => {
                decode_text(&s, encoding, compression, tilesets)?
            }
            _ => {
                return Err(Error::InvalidEncodingFormat {
                    encoding: encoding.map(str::to_owned),
                    compression: compression.map(str::to_owned),
                });
            }
        };
        if tiles.len() as u64 != u64::from(width) * u64::from(height) {
            return Err(Error::InvalidTileFound);
        }
        Ok(tiles)
    }
}

impl Layer {
    pub(super) fn resolve(
        self,
        ctx: &mut Context<'_, impl ResourceReader, impl ResourceCache>,
        tilesets: &[MapTilesetGid],
        infinite: bool,
    ) -> Result<LayerData> {
        let layer_type = match self.kind {
            LayerKind::Group { layers } => LayerDataType::Group(GroupLayerData {
                layers: layers
                    .into_iter()
                    .map(|l| l.resolve(ctx, tilesets, infinite))
                    .collect::<Result<_>>()?,
            }),
            LayerKind::ObjectGroup(objects) => {
                LayerDataType::Objects(objects.resolve(ctx, tilesets)?)
            }
            LayerKind::ImageLayer {
                image,
                repeatx,
                repeaty,
            } => LayerDataType::Image(ImageLayerData {
                image: image.resolve(ctx.directory()?),
                repeat_x: repeatx,
                repeat_y: repeaty,
            }),
            LayerKind::TileLayer {
                width,
                height,
                encoding,
                compression,
                data,
                chunks,
            } => {
                let encoding = encoding.as_deref();
                let compression = compression.as_deref().filter(|c| !c.is_empty());
                let layer = match (infinite, data, chunks) {
                    (true, None, Some(chunks)) => {
                        let mut layer = InfiniteTileLayerData::default();
                        for Chunk {
                            x,
                            y,
                            width,
                            height,
                            data,
                        } in chunks
                        {
                            let tiles =
                                data.tiles(width, height, encoding, compression, tilesets)?;
                            layer.insert_chunk(InternalChunk::from_tiles(
                                x, y, width, height, tiles,
                            )?);
                        }
                        TileLayerData::Infinite(layer)
                    }
                    (false, Some(data), None) => TileLayerData::Finite(FiniteTileLayerData {
                        width,
                        height,
                        tiles: data.tiles(width, height, encoding, compression, tilesets)?,
                    }),
                    _ => {
                        return Err(Error::MalformedAttributes(
                            "Expected data for a finite layer or chunks for an infinite layer"
                                .into(),
                        ));
                    }
                };
                LayerDataType::Tiles(layer)
            }
        };
        Ok(LayerData {
            name: self.name,
            id: self.id,
            visible: self.visible,
            locked: self.locked,
            offset_x: self.offsetx,
            offset_y: self.offsety,
            parallax_x: self.parallaxx,
            parallax_y: self.parallaxy,
            opacity: self.opacity,
            blend_mode: self.mode.unwrap_or_else(|| "normal".into()),
            tint_color: self.tintcolor,
            user_type: self.class,
            properties: self.properties,
            layer_type,
        })
    }
}
