use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::{ObjectData, ResourceCache, ResourceReader, Result, Tileset};

/// A template, consisting of an object and a tileset
///
/// Templates define a tileset and object data to use for an object that can be shared between multiple objects and
/// maps.
#[derive(Clone, Debug)]
pub struct Template {
    /// The path first used in a [`ResourceReader`] to load this template.
    pub source: PathBuf,
    /// The tileset this template contains a reference to
    pub tileset: Option<Arc<Tileset>>,
    /// The object data for this template
    pub object: ObjectData,
}

impl Template {
    pub(crate) fn load(
        path: &Path,
        reader: &mut impl ResourceReader,
        cache: &mut impl ResourceCache,
    ) -> Result<Arc<Self>> {
        if let Some(template) = cache.get_template(path) {
            return Ok(template);
        }
        let template = crate::parse::parse_template(path, reader, cache)?;
        cache.insert_template(path, template.clone());
        Ok(template)
    }
}
