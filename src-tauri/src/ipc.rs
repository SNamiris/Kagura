use std::{fmt::Display, path::Path};

use kagura_core::index::{IndexError, Missing, SearchFilters, Sort};
use serde::{Deserialize, Serialize};
use tauri::{
    ipc::{CommandArg, CommandItem, InvokeError},
    Runtime,
};

pub(crate) type Reply<T> = Result<T, ApiError>;

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub(crate) struct ApiError {
    pub code: String,
    pub message: String,
}

impl ApiError {
    pub fn new(code: &str, message: impl Display) -> Self {
        Self {
            code: code.to_owned(),
            message: message.to_string(),
        }
    }

    pub fn missing() -> Self {
        Self::new("asset_not_found", "当前库中没有此资产")
    }
}

impl From<IndexError> for ApiError {
    fn from(error: IndexError) -> Self {
        Self::new("index_error", error)
    }
}

impl From<kagura_core::txn::TxnError> for ApiError {
    fn from(error: kagura_core::txn::TxnError) -> Self {
        Self::new(error.code(), error)
    }
}

/// Keep IPC deserialization failures in the same error format as command failures.
pub(crate) struct Input<T>(pub(crate) T);

impl<'de, R: Runtime, T: Deserialize<'de>> CommandArg<'de, R> for Input<T> {
    fn from_command(command: CommandItem<'de, R>) -> Result<Self, InvokeError> {
        let key = command.key;
        T::deserialize(command)
            .map(Self)
            .map_err(|error| ApiError::new("invalid_argument", format!("参数 {key} 无效：{error}")).into())
    }
}

#[derive(Debug, Default, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default)]
pub(crate) struct UiFilters {
    pub types: Vec<String>,
    pub kinds: Vec<String>,
    pub author: Option<String>,
    pub tag: Option<String>,
    pub missing: Vec<Missing>,
    pub missing_textures: bool,
    pub nonstandard_bones: bool,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub(crate) struct SortSpec {
    pub field: Sort,
    pub descending: bool,
}

impl UiFilters {
    pub fn into_core(self, sort: SortSpec) -> SearchFilters {
        SearchFilters {
            types: self.types,
            kinds: self.kinds,
            author_contains: self.author.filter(|s| !s.is_empty()),
            tag: self.tag.filter(|s| !s.is_empty()),
            missing_any: self.missing,
            missing_textures: self.missing_textures,
            nonstandard_bones: self.nonstandard_bones,
            sort: sort.field,
            descending: Some(sort.descending),
            ..Default::default()
        }
    }
}

pub(crate) fn display(path: &Path) -> String {
    dunce::simplified(path).to_string_lossy().into_owned()
}
