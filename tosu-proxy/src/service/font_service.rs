use crate::error::{Error, Result};
use serde::Serialize;
use std::collections::HashMap;
use std::fs::{self, File, Metadata};
use std::io::{self, Write};
use std::path::Path;
use std::time::{Duration, Instant};
use tokio::io::AsyncReadExt;
use tokio::sync::Mutex;

pub const FONT_DIR: &str = "font";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FontEntry {
    pub name: String,
    pub file_name: String,
    pub size: u64,
    pub version: String,
    pub url: String,
}

const FONT_NAME_ENCODE_SET: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

fn version_of(meta: &Metadata) -> String {
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{mtime}-{}", meta.len())
}

impl FontEntry {
    fn new(name: String, file_name: String, meta: &Metadata) -> Self {
        let version = version_of(meta);
        let encoded = percent_encoding::utf8_percent_encode(&name, FONT_NAME_ENCODE_SET);
        let url = format!("/api/font/{encoded}?v={version}");
        Self {
            name,
            file_name,
            size: meta.len(),
            version,
            url,
        }
    }
}

struct FontIndex {
    refreshed: Option<Instant>,
    entries: Vec<FontEntry>,
}

static INDEX: Mutex<FontIndex> = Mutex::const_new(FontIndex {
    refreshed: None,
    entries: Vec::new(),
});

fn scan(previous: Vec<FontEntry>) -> Result<Vec<FontEntry>> {
    let read_dir = match fs::read_dir(FONT_DIR) {
        Ok(dir) => dir,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err.into()),
    };
    let mut cached: HashMap<_, _> = previous
        .into_iter()
        .map(|entry| (entry.file_name.clone(), entry))
        .collect();
    let mut entries = Vec::new();
    for entry in read_dir {
        let entry = entry?;
        let path = entry.path();
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        if !matches!(
            ext.to_lowercase().as_str(),
            "otf" | "ttf" | "woff" | "woff2"
        ) {
            continue;
        }
        let Ok(file_name) = entry.file_name().into_string() else {
            continue;
        };
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        if let Some(item) = cached.remove(&file_name)
            && item.version == version_of(&meta)
        {
            entries.push(item);
            continue;
        }
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        let name = font_display_name(&bytes).unwrap_or_else(|| {
            path.file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        });
        entries.push(FontEntry::new(name, file_name, &meta));
    }
    entries.sort_by(|a, b| a.name.cmp(&b.name).then(a.file_name.cmp(&b.file_name)));
    Ok(entries)
}

async fn index() -> Result<tokio::sync::MutexGuard<'static, FontIndex>> {
    let mut index = INDEX.lock().await;
    if index
        .refreshed
        .is_none_or(|at| at.elapsed() >= Duration::from_secs(2))
    {
        let previous = std::mem::take(&mut index.entries);
        index.entries = tokio::task::spawn_blocking(move || scan(previous))
            .await
            .map_err(io::Error::other)??;
        index.refreshed = Some(Instant::now());
    }
    Ok(index)
}

pub async fn list_fonts() -> Result<Vec<FontEntry>> {
    Ok(index().await?.entries.clone())
}

pub async fn load(name: &str) -> Result<Option<(Vec<u8>, String)>> {
    let path = index()
        .await?
        .entries
        .iter()
        .find(|entry| entry.name == name)
        .map(|entry| Path::new(FONT_DIR).join(&entry.file_name));
    let Some(path) = path else {
        return Ok(None);
    };
    if !tokio::fs::symlink_metadata(&path)
        .await
        .is_ok_and(|meta| meta.is_file())
    {
        return Ok(None);
    }
    let mut file = tokio::fs::File::open(path).await?;
    let meta = file.metadata().await?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).await?;
    Ok(Some((bytes, version_of(&meta))))
}

pub async fn save(bytes: Vec<u8>) -> Result<FontEntry> {
    let mut index = INDEX.lock().await;
    tokio::task::spawn_blocking(move || {
        let entry = save_font(&bytes)?;
        index.refreshed = None;
        Ok(entry)
    })
    .await
    .map_err(io::Error::other)?
}

fn save_font(bytes: &[u8]) -> Result<FontEntry> {
    if bytes.is_empty() {
        return Err(Error::InvalidParam("字体文件为空".into()));
    }
    if !looks_like_font(bytes) {
        return Err(Error::InvalidParam(
            "不是可识别的字体文件 (支持 ttf / otf)".into(),
        ));
    }

    let name = font_display_name(bytes)
        .ok_or_else(|| Error::InvalidParam("无法解析字体名称 (上传暂支持 ttf / otf)".into()))?;

    let ext = match bytes.get(..4) {
        Some(b"wOFF") => "woff",
        Some(b"wOF2") => "woff2",
        Some(b"OTTO") => "otf",
        _ => "ttf",
    };

    let dir = Path::new(FONT_DIR);
    fs::create_dir_all(dir)?;

    let safe_name: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let file_name = format!("{safe_name}.{ext}");
    let path = dir.join(&file_name);

    if path.try_exists()?
        && (!path.symlink_metadata()?.is_file()
            || font_display_name(&fs::read(&path)?).as_deref() != Some(name.as_str()))
    {
        return Err(Error::InvalidParam("文件名与已有字体冲突".into()));
    }
    let temp = dir.join(format!(".{}.tmp", crate::util::generate_random_string()));
    let mut file = File::create_new(&temp)?;
    let result = (|| -> io::Result<_> {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        let meta = fs::metadata(&temp)?;
        fs::rename(&temp, &path)?;
        Ok(meta)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    Ok(FontEntry::new(name, file_name, &result?))
}

fn looks_like_font(bytes: &[u8]) -> bool {
    if bytes.len() < 4 {
        return false;
    }
    let tag = &bytes[..4];
    matches!(
        tag,
        [0x00, 0x01, 0x00, 0x00]       // TrueType
            | [0x4F, 0x54, 0x54, 0x4F] // 'OTTO' PostScript
            | [0x74, 0x72, 0x75, 0x65] // 'true'
            | [0x77, 0x4F, 0x46, 0x46] // 'wOFF'
            | [0x77, 0x4F, 0x46, 0x32] // 'wOF2'
    )
}

pub fn font_display_name(bytes: &[u8]) -> Option<String> {
    let face = ttf_parser::RawFace::parse(bytes, 0).ok()?;
    let table = ttf_parser::name::Table::parse(face.table(ttf_parser::Tag::from_bytes(b"name"))?)?;
    for want_id in [ttf_parser::name_id::FULL_NAME, ttf_parser::name_id::FAMILY] {
        for name in table.names {
            if name.name_id != want_id {
                continue;
            }
            let text = name.to_string().or_else(|| {
                if name.platform_id == ttf_parser::PlatformId::Macintosh
                    && name.encoding_id == 0
                    && name.name.is_ascii()
                {
                    std::str::from_utf8(name.name).ok().map(str::to_owned)
                } else {
                    None
                }
            });
            let Some(text) = text else { continue };
            let text = text.replace('\0', "");
            let text = text.trim();
            if !text.is_empty() {
                return Some(text.to_owned());
            }
        }
    }
    None
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn font_magic_detection() {
        assert!(looks_like_font(&[0x00, 0x01, 0x00, 0x00, 0xAA]));
        assert!(looks_like_font(b"OTTO____"));
        assert!(looks_like_font(b"wOFF____"));
        assert!(looks_like_font(b"wOF2____"));
        assert!(!looks_like_font(b"PK\x03\x04"), "zip 不是字体");
        assert!(!looks_like_font(&[0x00, 0x01]), "太短");
        assert!(!looks_like_font(b""), "空");
    }
}
