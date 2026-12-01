//! Kategorien und Tags (gemeinsam für Aufgaben, Termine und Notizen).

use super::models::{Category, CategoryInput, TaxonomyBundle};
use super::AppCore;
use crate::db::taxonomy_repo;
use crate::error::CoreResult;

impl AppCore {
    pub fn list_taxonomy(&self) -> CoreResult<TaxonomyBundle> {
        self.db.read(taxonomy_repo::list)
    }

    pub fn upsert_category(&self, input: &CategoryInput) -> CoreResult<Category> {
        self.db
            .write(|tx| taxonomy_repo::upsert_category(tx, input))
    }
}
