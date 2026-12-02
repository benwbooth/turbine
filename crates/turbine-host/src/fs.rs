//! `std::fs`'s calls, on the window's host (see `current()`): the project's
//! files, wherever they are. A Turbine window's own files (settings,
//! caches, sessions) stay with `std::fs`.

use crate::{Entry, Meta, current};
use std::io;
use std::path::{Path, PathBuf};

pub fn read(p: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    current().read(p.as_ref())
}

pub fn read_head(p: impl AsRef<Path>, n: usize) -> io::Result<Vec<u8>> {
    current().read_head(p.as_ref(), n)
}

pub fn read_to_string(p: impl AsRef<Path>) -> io::Result<String> {
    current().read_to_string(p.as_ref())
}

pub fn write(p: impl AsRef<Path>, data: impl AsRef<[u8]>) -> io::Result<()> {
    current().write(p.as_ref(), data.as_ref())
}

pub fn create_new(p: impl AsRef<Path>, data: impl AsRef<[u8]>) -> io::Result<()> {
    current().create_new(p.as_ref(), data.as_ref())
}

pub fn read_dir(p: impl AsRef<Path>) -> io::Result<Vec<Entry>> {
    current().read_dir(p.as_ref())
}

pub fn metadata(p: impl AsRef<Path>) -> io::Result<Meta> {
    current().metadata(p.as_ref())
}

pub fn symlink_metadata(p: impl AsRef<Path>) -> io::Result<Meta> {
    current().symlink_metadata(p.as_ref())
}

pub fn exists(p: impl AsRef<Path>) -> bool {
    current().exists(p.as_ref())
}

pub fn is_dir(p: impl AsRef<Path>) -> bool {
    current().is_dir(p.as_ref())
}

pub fn is_file(p: impl AsRef<Path>) -> bool {
    current().is_file(p.as_ref())
}

pub fn create_dir(p: impl AsRef<Path>) -> io::Result<()> {
    current().create_dir(p.as_ref())
}

pub fn create_dir_all(p: impl AsRef<Path>) -> io::Result<()> {
    current().create_dir_all(p.as_ref())
}

pub fn remove_file(p: impl AsRef<Path>) -> io::Result<()> {
    current().remove_file(p.as_ref())
}

pub fn remove_dir_all(p: impl AsRef<Path>) -> io::Result<()> {
    current().remove_dir_all(p.as_ref())
}

pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
    current().rename(from.as_ref(), to.as_ref())
}

pub fn copy(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
    current().copy(from.as_ref(), to.as_ref())
}

pub fn canonicalize(p: impl AsRef<Path>) -> io::Result<PathBuf> {
    current().canonicalize(p.as_ref())
}

/// Whether the window's project files are this machine's (here, or a
/// dev container's: the same files). Its programs may still run elsewhere:
/// `current().is_local()` says.
pub fn local() -> bool {
    current().files_local()
}
