//! Storage keys use forward slashes and are relative to the configured root.

use std::{
    env, fs,
    io::{self, Write},
    path::Path,
};

use cap_std::{ambient_authority, fs::Dir};
use cap_tempfile::TempFile;
use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};

use crate::domain::BranchKind;

pub enum PutSource<'a> {
    Bytes(&'a [u8]),
    Path(&'a Path),
}

pub trait Storage: Send + Sync {
    fn put(&self, key: &str, source: PutSource<'_>) -> io::Result<()>;
    fn get(&self, key: &str) -> io::Result<Vec<u8>>;
    fn url(&self, key: &str) -> io::Result<String>;
    /// Return sorted keys starting with the prefix. An empty prefix lists all objects.
    fn list(&self, prefix: &str) -> io::Result<Vec<String>>;
    fn delete(&self, key: &str) -> io::Result<()>;
}

fn invalid_key() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "invalid storage key")
}

fn valid_component(segment: &str) -> bool {
    !matches!(segment, "" | "." | "..")
        && !segment.contains(['/', '\\', ':'])
        && !segment.chars().any(char::is_control)
}

fn validate(key: &str) -> io::Result<()> {
    // The database (including SQLite sidecars) and scratch space share the data directory.
    let top = key
        .split('/')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if top == "work" || top.starts_with("school.db") || !key.split('/').all(valid_component) {
        return Err(invalid_key());
    }
    Ok(())
}

/// Stable coordinates within a class. Chapter, part and item numbers are one-based.
pub struct OutputKey<'a> {
    pub grade: u8,
    pub branch: BranchKind,
    pub class: &'a str,
    pub chapter: u32,
    pub part: u32,
    pub item: u32,
}

impl OutputKey<'_> {
    pub fn file(&self, name: &str) -> io::Result<String> {
        let branch = match (self.grade, self.branch) {
            (1..=3, BranchKind::General) => "general",
            (4..=6, BranchKind::Scientific) => "scientific",
            (4..=6, BranchKind::Literary) => "literary",
            _ => return Err(invalid_key()),
        };
        if !valid_component(self.class)
            || !valid_component(name)
            || [self.chapter, self.part, self.item].contains(&0)
        {
            return Err(invalid_key());
        }
        Ok(format!(
            "outputs/g{}/{branch}/{}/ch{:02}/p{:02}/item-{:04}/{name}",
            self.grade, self.class, self.chapter, self.part, self.item
        ))
    }
}

pub struct LocalStorage {
    root: Dir,
}

impl LocalStorage {
    pub fn from_env() -> io::Result<Self> {
        Self::new(env::var_os("STORAGE_ROOT").unwrap_or_else(|| "data".into()))
    }

    pub fn new(root: impl AsRef<Path>) -> io::Result<Self> {
        fs::create_dir_all(&root)?;
        Ok(Self {
            root: Dir::open_ambient_dir(root, ambient_authority())?,
        })
    }

    /// Open a validated object without loading the entire file into memory.
    pub fn open_file(&self, key: &str) -> io::Result<fs::File> {
        self.check_key(key)?;
        let file = self.root.open(key)?;
        if !file.metadata()?.is_file() {
            return Err(invalid_key());
        }
        Ok(file.into_std())
    }

    // Reject aliases to private files inside the root too. Dir confines filesystem access.
    fn check_key(&self, key: &str) -> io::Result<()> {
        validate(key)?;
        for path in Path::new(key)
            .ancestors()
            .take_while(|p| !p.as_os_str().is_empty())
        {
            match self.root.symlink_metadata(path) {
                Ok(meta) if meta.is_symlink() => return Err(invalid_key()),
                Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err),
                _ => {}
            }
        }
        Ok(())
    }

    fn collect(dir: &Dir, base: &str, prefix: &str, keys: &mut Vec<String>) -> io::Result<()> {
        for entry in dir.entries()? {
            let entry = entry?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let key = format!("{base}{name}");
            if validate(&key).is_err() {
                continue;
            }
            let kind = entry.file_type()?;
            if kind.is_file() && key.starts_with(prefix) {
                keys.push(key);
            } else if kind.is_dir() {
                let subdir = format!("{key}/");
                if prefix.starts_with(&subdir) || subdir.starts_with(prefix) {
                    Self::collect(&dir.open_dir(name)?, &subdir, prefix, keys)?;
                }
            }
        }
        Ok(())
    }
}

impl Storage for LocalStorage {
    fn put(&self, key: &str, source: PutSource<'_>) -> io::Result<()> {
        self.check_key(key)?;
        if let Some((parent, _)) = key.rsplit_once('/') {
            self.root.create_dir_all(parent)?;
        }
        // Publish with a rename only after the entire copy succeeds.
        let mut temp = TempFile::new(&self.root)?;
        match source {
            PutSource::Bytes(bytes) => temp.write_all(bytes)?,
            PutSource::Path(path) => {
                io::copy(&mut fs::File::open(path)?, &mut temp)?;
            }
        }
        temp.replace(key)
    }

    fn get(&self, key: &str) -> io::Result<Vec<u8>> {
        self.check_key(key)?;
        self.root.read(key)
    }

    fn url(&self, key: &str) -> io::Result<String> {
        self.check_key(key)?;
        const ESCAPE: &AsciiSet = &CONTROLS
            .add(b' ')
            .add(b'"')
            .add(b'#')
            .add(b'%')
            .add(b'<')
            .add(b'>')
            .add(b'?')
            .add(b'`')
            .add(b'{')
            .add(b'}');
        Ok(format!("/media/{}", utf8_percent_encode(key, ESCAPE)))
    }

    fn list(&self, prefix: &str) -> io::Result<Vec<String>> {
        if !prefix.is_empty() {
            validate(prefix.strip_suffix('/').unwrap_or(prefix))?;
        }
        let mut keys = vec![];
        Self::collect(&self.root, "", prefix, &mut keys)?;
        keys.sort_unstable();
        Ok(keys)
    }

    fn delete(&self, key: &str) -> io::Result<()> {
        self.check_key(key)?;
        self.root.remove_file(key)
    }
}

#[cfg(feature = "s3")]
pub struct S3Storage;

#[cfg(feature = "s3")]
impl Storage for S3Storage {
    fn put(&self, _: &str, _: PutSource<'_>) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
    fn get(&self, _: &str) -> io::Result<Vec<u8>> {
        Err(io::ErrorKind::Unsupported.into())
    }
    fn url(&self, _: &str) -> io::Result<String> {
        Err(io::ErrorKind::Unsupported.into())
    }
    fn list(&self, _: &str) -> io::Result<Vec<String>> {
        Err(io::ErrorKind::Unsupported.into())
    }
    fn delete(&self, _: &str) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
}
