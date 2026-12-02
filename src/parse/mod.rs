use std::{path::Path, sync::Arc};

use crate::{ResourceCache, ResourceReader, Result, Tileset};

pub mod xml;

pub(crate) fn external_tileset(
    path: &Path,
    reader: &mut impl ResourceReader,
    cache: &mut impl ResourceCache,
) -> Result<Arc<Tileset>> {
    if let Some(tileset) = cache.get_tileset(path) {
        return Ok(tileset);
    }
    let tileset = Arc::new(xml::parse_tileset(path, reader, cache)?);
    cache.insert_tileset(path, tileset.clone());
    Ok(tileset)
}
