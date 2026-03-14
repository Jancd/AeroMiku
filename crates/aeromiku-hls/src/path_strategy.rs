//! HLS path / filename generation strategies.
//!
//! Determines how M3U8 playlist files and TS fragment files are named and
//! where they are stored on disk.

use std::path::{Path, PathBuf};

// PathStrategy

/// Strategy for generating HLS file paths.
#[derive(Debug, Clone)]
pub struct PathStrategy {
    /// Root output directory (e.g. `/tmp/aero/hls`).
    root_out_path: PathBuf,
}

impl PathStrategy {
    pub fn new(root_out_path: impl Into<PathBuf>) -> Self {
        Self {
            root_out_path: root_out_path.into(),
        }
    }

    /// Returns the directory that holds all HLS files for a given stream.
    ///
    /// Example: `<root>/live/test110`
    pub fn stream_dir(&self, app_name: &str, stream_name: &str) -> PathBuf {
        self.root_out_path.join(app_name).join(stream_name)
    }

    /// Returns the path to the live M3U8 playlist file.
    ///
    /// Example: `<root>/live/test110/playlist.m3u8`
    pub fn playlist_path(&self, app_name: &str, stream_name: &str) -> PathBuf {
        self.stream_dir(app_name, stream_name).join("playlist.m3u8")
    }

    /// Returns the path to the record M3U8 playlist file (VOD mode).
    ///
    /// Example: `<root>/live/test110/record.m3u8`
    pub fn record_playlist_path(&self, app_name: &str, stream_name: &str) -> PathBuf {
        self.stream_dir(app_name, stream_name).join("record.m3u8")
    }

    /// Returns the filename for a TS fragment given a sequence number.
    ///
    /// Example: `"test110-15.ts"`
    pub fn ts_filename(stream_name: &str, seq: u64) -> String {
        format!("{}-{}.ts", stream_name, seq)
    }

    /// Returns the full path to a TS fragment file.
    ///
    /// Example: `<root>/live/test110/test110-15.ts`
    pub fn ts_path(&self, app_name: &str, stream_name: &str, seq: u64) -> PathBuf {
        self.stream_dir(app_name, stream_name)
            .join(Self::ts_filename(stream_name, seq))
    }

    /// Returns the root output path.
    pub fn root_out_path(&self) -> &Path {
        &self.root_out_path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ts_filename_format() {
        assert_eq!(PathStrategy::ts_filename("test110", 0), "test110-0.ts");
        assert_eq!(PathStrategy::ts_filename("test110", 42), "test110-42.ts");
    }

    #[test]
    fn playlist_path_format() {
        let ps = PathStrategy::new("/tmp/aero/hls");
        let p = ps.playlist_path("live", "test110");
        assert_eq!(p, PathBuf::from("/tmp/aero/hls/live/test110/playlist.m3u8"));
    }

    #[test]
    fn ts_path_format() {
        let ps = PathStrategy::new("/tmp/aero/hls");
        let p = ps.ts_path("live", "test110", 7);
        assert_eq!(p, PathBuf::from("/tmp/aero/hls/live/test110/test110-7.ts"));
    }
}
