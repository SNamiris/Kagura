use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

/// Development commands share a workspace cache, independent of the desktop profile.
pub fn index_path(argument: Option<OsString>) -> PathBuf {
    if let Some(path) = argument {
        return path.into();
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("kagura-core is in the workspace's crates directory")
        .join(".local/index/index.sqlite")
}
