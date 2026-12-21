//! Session-only cache for derived, visible content. No user data goes to disk.
use crate::image_loading::FileVersion;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

/// Return unused allocator pages on the worker after large temporary decodes.
pub(crate) fn release_unused() {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
        }
        // SAFETY: Darwin malloc.h specifies null for all zones and zero for
        // best-effort pressure relief. No application pointers are passed.
        unsafe {
            malloc_zone_pressure_relief(std::ptr::null_mut(), 0);
        }
    }
}

type Key = (PathBuf, Option<u64>);
struct Entry<T> {
    version: FileVersion,
    value: Arc<T>,
    cost: usize,
    used: u64,
}

/// Tiny, independent budgets for previews and search. Keys include album entry IDs.
pub(crate) struct Cache<T, const COUNT: usize, const BYTES: usize> {
    entries: HashMap<Key, Entry<T>>,
    bytes: usize,
    clock: u64,
}
impl<T, const COUNT: usize, const BYTES: usize> Default for Cache<T, COUNT, BYTES> {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            bytes: 0,
            clock: 0,
        }
    }
}
impl<T, const COUNT: usize, const BYTES: usize> Cache<T, COUNT, BYTES> {
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    fn remove(&mut self, key: &Key) {
        if let Some(old) = self.entries.remove(key) {
            self.bytes -= old.cost;
        }
    }
    pub fn get_or_build(
        cache: &Mutex<Self>,
        path: &Path,
        id: Option<u64>,
        build: impl FnOnce() -> Result<(T, usize), String>,
    ) -> Result<Arc<T>, String> {
        let key = (path.to_owned(), id);
        let version = FileVersion::read(path);
        {
            let mut c = cache.lock().unwrap_or_else(|e| e.into_inner());
            c.clock = c.clock.wrapping_add(1);
            let now = c.clock;
            if let Some(hit) = c.entries.get_mut(&key) {
                if Some(&hit.version) == version.as_ref() {
                    hit.used = now;
                    return Ok(hit.value.clone());
                }
                c.remove(&key);
            }
        }
        // OCR, project decoding, compression and disk I/O never hold the lock.
        let (value, size) = build()?;
        let value = Arc::new(value);
        let cost = size.saturating_add(path.as_os_str().len());
        if let Some(version) = version {
            if FileVersion::read(path).as_ref() != Some(&version) {
                return Err("The file changed while it was being read. Please try again.".into());
            }
            if cost <= BYTES && COUNT != 0 {
                let mut c = cache.lock().unwrap_or_else(|e| e.into_inner());
                c.remove(&key);
                while c.entries.len() >= COUNT || c.bytes > BYTES - cost {
                    let Some(old) = c
                        .entries
                        .iter()
                        .min_by_key(|(_, v)| v.used)
                        .map(|(k, _)| k.clone())
                    else {
                        break;
                    };
                    c.remove(&old);
                }
                c.bytes += cost;
                let used = c.clock;
                c.entries.insert(
                    key,
                    Entry {
                        version,
                        value: value.clone(),
                        cost,
                        used,
                    },
                );
            }
        }
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_by_count_bytes_and_file_version() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("album");
        std::fs::write(&path, "a").unwrap();
        type C = Cache<u32, 2, 1024>;
        let cache = Mutex::new(C::default());
        let read =
            |id, v, bytes| *C::get_or_build(&cache, &path, Some(id), || Ok((v, bytes))).unwrap();
        assert_eq!(read(1, 1, 3), 1);
        assert_eq!(read(2, 2, 3), 2);
        assert_eq!(read(1, 3, 3), 1);
        read(3, 4, 3);
        assert_eq!(read(2, 5, 3), 5);
        std::fs::write(&path, "changed").unwrap();
        assert_eq!(read(2, 6, 3), 6);
        read(1, 7, 600);
        read(3, 8, 600);
        assert_eq!(cache.lock().unwrap().len(), 1);
        read(4, 9, 2048);
        assert_eq!(read(4, 10, 3), 10);
        let stale = C::get_or_build(&cache, &path, None, || {
            std::fs::write(&path, "newer changes").unwrap();
            Ok((11, 3))
        });
        assert!(stale.is_err());
        std::fs::remove_file(&path).unwrap();
        assert!(C::get_or_build(&cache, &path, Some(4), || Err("missing".into())).is_err());
    }
}
