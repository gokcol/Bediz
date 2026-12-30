use crate::document::Annotation;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, BufReader, BufWriter, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

const MAX_FILE_BYTES: u64 = 128 * 1024 * 1024;
const MAX_CLIPS: usize = 4096;
const MAX_LAYERS: usize = 512;
pub(super) const MAX_DURATION_MS: i64 = 100 * 3_600_000;
pub(super) const QUICK_PREVIEW_MS: i64 = 10_000;

// Use the exact save serializer without holding a second copy of the project.
#[derive(Default)]
struct ByteCount(u64);

impl Write for ByteCount {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0 += buf.len() as u64;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Clip {
    pub start: i64,
    pub end: i64,
}

impl Clip {
    pub(super) fn duration(self) -> i64 {
        self.end - self.start
    }

    #[cfg(target_os = "windows")]
    pub(super) fn contains(self, time: i64) -> bool {
        self.start <= time && time < self.end
    }
}

// Only the encoder and validated file input can create references. Base64
// never needs JSON escaping, so edit checks can count its bytes in O(1).
#[derive(Clone, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub(super) struct FrameReference(Arc<str>);

impl FrameReference {
    pub(super) fn from_png(png: &[u8]) -> Self {
        Self(STANDARD.encode(png).into())
    }
}

impl TryFrom<String> for FrameReference {
    type Error = &'static str;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        if value.is_empty() || value.len() > 45 * 1024 * 1024 {
            return Err("Invalid video frame size.");
        }
        let mut decoded = base64::read::DecoderReader::new(value.as_bytes(), &STANDARD);
        io::copy(&mut decoded, &mut io::sink()).map_err(|_| "Invalid video frame encoding.")?;
        Ok(Self(value.into()))
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Layer {
    pub start: i64,
    pub duration: i64,
    // Frame PNGs are immutable and shared with preview workers and pending edits.
    pub reference: FrameReference,
    pub annotations: Vec<Annotation>,
}

impl Layer {
    pub(super) fn contains(&self, time: i64) -> bool {
        self.start <= time && time - self.start < self.duration
    }

    #[cfg(target_os = "windows")]
    pub(super) fn frame_document(self) -> Result<crate::document::Document, String> {
        let png = STANDARD
            .decode(self.reference.0.as_bytes())
            .map_err(|error| error.to_string())?;
        let mut reader =
            image::ImageReader::with_format(std::io::Cursor::new(png), image::ImageFormat::Png);
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(4096);
        limits.max_image_height = Some(4096);
        reader.limits(limits);
        let image = reader
            .decode()
            .map_err(|error| error.to_string())?
            .into_rgba8();
        let document = crate::document::Document {
            image: std::sync::Arc::new(image),
            annotations: self.annotations,
            geometry: Default::default(),
        };
        crate::document::validate_document(&document)?;
        Ok(document)
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Project {
    windows_version: u32,
    pub source: PathBuf,
    pub duration: i64,
    pub clips: Vec<Clip>,
    pub layers: Vec<Layer>,
}

impl Project {
    pub(super) fn new(source: PathBuf, duration: i64) -> Self {
        Self {
            windows_version: 1,
            source,
            duration,
            clips: vec![Clip {
                start: 0,
                end: duration,
            }],
            layers: Vec::new(),
        }
    }

    pub(super) fn length(&self) -> i64 {
        self.clips.iter().map(|clip| clip.duration()).sum()
    }

    pub(super) fn source_time(&self, position: i64) -> i64 {
        let mut position = position.clamp(0, self.length() - 1);
        for clip in &self.clips {
            if position < clip.duration() {
                return clip.start + position;
            }
            position -= clip.duration();
        }
        unreachable!("validated clip spans cover the timeline")
    }

    pub(super) fn output_time(&self, source: i64) -> i64 {
        let mut offset = 0;
        for clip in &self.clips {
            if source < clip.end {
                return offset + (source - clip.start).max(0);
            }
            offset += clip.duration();
        }
        self.length().saturating_sub(1)
    }

    // Render only a short slice of edited time. Layer times remain in the original
    // source coordinates, including when the preview straddles a cut.
    pub(super) fn quick_preview(&mut self, source: i64) -> std::ops::Range<i64> {
        let length = self.length();
        let start = (self.output_time(source) - 2_000).clamp(0, (length - QUICK_PREVIEW_MS).max(0));
        let end = (start + QUICK_PREVIEW_MS).min(length);
        self.keep_range(start..end);
        start..end
    }

    // Span endpoints are edited time, while layers stay anchored in source time.
    pub(super) fn keep_range(&mut self, span: std::ops::Range<i64>) -> bool {
        let (start, end) = (span.start, span.end);
        if start < 0 || end > self.length() || start >= end {
            return false;
        }
        let mut offset = 0;
        self.clips.retain_mut(|clip| {
            let from = (start - offset).max(0);
            let to = (end - offset).min(clip.duration());
            offset += clip.duration();
            if from >= to {
                return false;
            }
            clip.end = clip.start + to;
            clip.start += from;
            true
        });
        true
    }

    pub(super) fn try_edit(
        &mut self,
        file: Option<&Path>,
        apply: impl FnOnce(&mut Self) -> bool,
    ) -> Result<bool, String> {
        self.try_edit_with_limit(file, MAX_FILE_BYTES, apply)
    }

    fn try_edit_with_limit(
        &mut self,
        file: Option<&Path>,
        limit: u64,
        apply: impl FnOnce(&mut Self) -> bool,
    ) -> Result<bool, String> {
        let mut edited = self.clone();
        if !apply(&mut edited) {
            return Ok(false);
        }
        edited.validate()?;
        // Leave the JSON string delimiters in place and measure only metadata.
        // Unsaved projects must fit even when saved away from the source video.
        let mut count = ByteCount::default();
        let references = edited
            .layers
            .iter_mut()
            .map(|layer| {
                count.0 += layer.reference.0.len() as u64;
                std::mem::take(&mut layer.reference.0)
            })
            .collect::<Vec<_>>();
        edited.write_project(&mut count, file.and_then(Path::parent))?;
        if count.0 > limit {
            return Err(super::frame_annotation::PROJECT_TOO_LARGE.into());
        }
        for (layer, reference) in edited.layers.iter_mut().zip(references) {
            layer.reference.0 = reference;
        }
        *self = edited;
        Ok(true)
    }

    pub(super) fn split(&mut self, index: usize, time: i64) -> bool {
        let Some(clip) = self.clips.get(index).copied() else {
            return false;
        };
        if time <= clip.start || time >= clip.end || self.clips.len() >= MAX_CLIPS {
            return false;
        }
        self.clips[index].end = time;
        self.clips.insert(
            index + 1,
            Clip {
                start: time,
                ..clip
            },
        );
        true
    }

    pub(super) fn trim(&mut self, index: usize, range: Clip) -> bool {
        let Some(clip) = self.clips.get_mut(index) else {
            return false;
        };
        if range.start < clip.start
            || range.end > clip.end
            || range.start >= range.end
            || range == *clip
        {
            return false;
        }
        *clip = range;
        true
    }

    pub(super) fn remove(&mut self, index: usize) -> bool {
        if self.clips.len() < 2 || index >= self.clips.len() {
            return false;
        }
        self.clips.remove(index);
        true
    }

    pub(super) fn add_layer(&mut self, layer: Layer) -> bool {
        if self.layers.len() >= MAX_LAYERS {
            return false;
        }
        self.layers.push(layer);
        true
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        let invalid = self.windows_version != 1
            || !(1..=MAX_DURATION_MS).contains(&self.duration)
            || self.clips.is_empty()
            || self.clips.len() > MAX_CLIPS
            || self.layers.len() > MAX_LAYERS
            || !self
                .clips
                .iter()
                .all(|clip| clip.start >= 0 && clip.start < clip.end && clip.end <= self.duration)
            || self
                .clips
                .windows(2)
                .any(|pair| pair[0].end > pair[1].start)
            || self.layers.iter().any(|layer| {
                layer.start < 0
                    || layer.start >= self.duration
                    || !(1..=self.duration - layer.start).contains(&layer.duration)
                    || layer.reference.0.is_empty()
                    || layer.reference.0.len() > 45 * 1024 * 1024
            });
        if invalid {
            return Err("This Bediz video project has an invalid timeline.".into());
        }
        Ok(())
    }

    pub(super) fn load(path: &Path) -> Result<Self, String> {
        let metadata = fs::metadata(path).map_err(|e| e.to_string())?;
        if !metadata.is_file() || metadata.len() > MAX_FILE_BYTES {
            return Err("The video project exceeds the 128 MB limit.".into());
        }
        let file = fs::File::open(path).map_err(|e| e.to_string())?;
        let mut project: Self = serde_json::from_reader(BufReader::new(file)).map_err(|_| {
            "This file is not a supported Bediz for Windows video project.".to_string()
        })?;
        project.validate()?;
        if project.source.is_relative() {
            let parent = path
                .parent()
                .ok_or("The video project folder is unavailable.")?;
            project.source = parent.join(&project.source);
        }
        if !project.source.is_file() {
            return Err(format!(
                "Could not find the source video at {}.",
                project.source.display()
            ));
        }
        Ok(project)
    }

    fn write_project(&self, writer: impl Write, parent: Option<&Path>) -> Result<(), String> {
        if let Some(parent) = parent
            && let Ok(relative) = self.source.strip_prefix(parent)
        {
            let mut stored = self.clone();
            stored.source = relative.to_owned();
            serde_json::to_writer(writer, &stored)
        } else {
            serde_json::to_writer(writer, self)
        }
        .map_err(|e| e.to_string())
    }

    pub(super) fn save(&self, path: &Path) -> Result<(), String> {
        self.validate()?;
        let parent = path
            .parent()
            .ok_or("Choose a folder for this video project.")?;
        let mut file = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
        let mut writer = BufWriter::new(file.as_file_mut());
        self.write_project(&mut writer, Some(parent))?;
        writer.flush().map_err(|e| e.to_string())?;
        drop(writer);
        if file.as_file().metadata().map_err(|e| e.to_string())?.len() > MAX_FILE_BYTES {
            return Err("The video project exceeds the 128 MB limit.".into());
        }
        file.as_file().sync_all().map_err(|e| e.to_string())?;
        file.persist(path).map_err(|e| e.error.to_string())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edited_frames_share_payloads_and_reject_malformed_file_references() {
        for value in ["", "AQ=", "AA\\A", "A\"AA", "A\nAA", "AA@A"] {
            assert!(serde_json::from_value::<FrameReference>(serde_json::json!(value)).is_err());
        }
        let reference = FrameReference::from_png(&vec![255; 768 * 1024]);
        let layer = Layer {
            start: 0,
            duration: 1,
            reference,
            annotations: vec![],
        };
        let mut project = Project::new("movie.mp4".into(), 5000);
        assert!(
            project
                .try_edit(None, |p| {
                    p.layers = vec![layer.clone(); 127];
                    true
                })
                .unwrap()
        );
        assert!(Arc::ptr_eq(
            &project.layers[0].reference.0,
            &layer.reference.0
        ));
        assert!(project.try_edit(None, |p| p.add_layer(layer)).is_err());
        assert_eq!(project.layers.len(), 127);
    }

    #[test]
    fn edit_limit_matches_saved_bytes_and_refuses_an_oversize_replacement_or_split() {
        let folder = tempfile::tempdir().unwrap();
        let source = folder.path().join("original.mp4");
        fs::write(&source, b"fixture").unwrap();
        let file = folder.path().join("project.bedizvideo");
        let mut project = Project::new(source, 12_000);
        let layer = Layer {
            start: 1000,
            duration: 2000,
            reference: FrameReference::from_png(&[255; 3]),
            annotations: vec![],
        };
        let mut expected = project.clone();
        assert!(expected.add_layer(layer.clone()));
        expected.save(&file).unwrap();
        let limit = fs::metadata(&file).unwrap().len();
        let file = Some(file.as_path());
        let add = |p: &mut Project| p.add_layer(layer.clone());
        assert!(project.try_edit_with_limit(file, limit - 1, add).is_err());
        assert!(project.layers.is_empty());
        assert!(project.try_edit_with_limit(file, limit, add).unwrap());
        assert!(
            project
                .try_edit_with_limit(file, limit, |p| {
                    p.layers[0].reference = FrameReference::from_png(&[255; 6]);
                    true
                })
                .is_err()
        );
        assert_eq!(project.layers[0].reference.0.as_ref(), "////");
        assert!(
            project
                .try_edit_with_limit(file, limit, |p| p.split(0, 700))
                .is_err()
        );
        assert_eq!(project.clips.len(), 1);
        assert!(project.try_edit(file, |p| p.split(0, 700)).unwrap());
    }

    #[test]
    fn preview_work_stays_bounded_across_thirty_minutes_of_edits() {
        let mut project = Project::new("long.mp4".into(), 30 * 60 * 1000);
        for i in 1..180 {
            assert!(project.split(i - 1, i as i64 * 10_000));
        }
        let full = project.length();
        for playhead in (0..full).step_by(10231) {
            let mut preview = project.clone();
            let span = preview.quick_preview(playhead);
            assert!(span.contains(&playhead));
            assert_eq!(preview.length(), QUICK_PREVIEW_MS);
            assert_eq!(preview.source_time(playhead - span.start), playhead);
            assert!(preview.clips.len() <= 2);
        }
        assert_eq!(project.length(), full);
        assert_eq!(project.clips.len(), 180);
    }

    #[test]
    fn quick_preview_spans_cuts_preserves_source_times_and_leaves_export_intact() {
        let mut project = Project::new("source.mp4".into(), 50_000);
        assert!(project.split(0, 12_000));
        assert!(project.trim(
            1,
            Clip {
                start: 30_000,
                end: 50_000
            }
        ));
        assert!(project.add_layer(Layer {
            start: 30_000,
            duration: 100,
            reference: FrameReference::from_png(&[1]),
            annotations: vec![],
        }));
        for (playhead, expected) in [
            (0, 0..10_000),
            (11_999, 9_999..19_999),
            (20_000, 10_000..20_000),
            (30_000, 10_000..20_000),
            (49_999, 22_000..32_000),
        ] {
            let mut preview = project.clone();
            let span = preview.quick_preview(playhead);
            assert_eq!(span, expected);
            assert_eq!(preview.length(), QUICK_PREVIEW_MS);
            assert_eq!(
                preview.output_time(playhead) + span.start,
                project.output_time(playhead)
            );
            for offset in [0, 1999, 2000, 9999] {
                let source = project.source_time(offset + span.start);
                assert_eq!(preview.source_time(offset), source);
                assert_eq!(
                    preview.layers[0].contains(source),
                    (30_000..30_100).contains(&source)
                );
            }
            preview.validate().unwrap();
        }
        assert_eq!(project.length(), 32_000);
        let mut short = Project::new("source.mp4".into(), 4000);
        assert_eq!(short.quick_preview(1_000), 0..4000);
    }

    #[test]
    fn excerpt_spans_cuts_without_changing_the_source_timeline() {
        let mut project = Project::new("test.mp4".into(), 12000);
        project.clips = vec![
            Clip {
                start: 500,
                end: 4000,
            },
            Clip {
                start: 7000,
                end: 12000,
            },
        ];
        let mut part = project.clone();
        assert!(!part.keep_range(2000..9000));
        assert_eq!(part.clips, project.clips);
        assert!(part.keep_range(3000..5000));
        assert_eq!(part.length(), 2000);
        assert_eq!(part.source_time(499), 3999);
        assert_eq!(part.source_time(500), 7000);
        assert_eq!(part.source_time(1999), 8499);
        assert_eq!(project.length(), 8500);
    }
    #[test]
    fn trim_and_split_keep_source_times_and_round_trip_the_editable_project() {
        let folder = tempfile::tempdir().unwrap();
        let source = folder.path().join("original.mp4");
        fs::write(&source, b"fixture").unwrap();
        let file = folder.path().join("project.bedizvideo");
        let mut project = Project::new(source.clone(), 10_000);
        assert!(project.split(0, 4_000));
        assert!(project.trim(
            0,
            Clip {
                start: 1_000,
                end: 3_000
            }
        ));
        assert!(project.trim(
            1,
            Clip {
                start: 5_000,
                end: 8_000
            }
        ));
        assert!(!project.trim(
            0,
            Clip {
                start: 0,
                end: 5_000
            }
        ));
        assert!(project.add_layer(Layer {
            start: 2_500,
            duration: 3_000,
            reference: FrameReference::from_png(&[1]),
            annotations: vec![],
        }));
        project.save(&file).unwrap();
        let restored = Project::load(&file).unwrap();
        assert_eq!(restored.source, source);
        assert_eq!(restored.length(), 5_000);
        assert_eq!(restored.source_time(1999), 2999);
        assert_eq!(restored.source_time(2000), 5000);
        assert_eq!(restored.output_time(4000), 2000);
        assert!(restored.layers[0].contains(restored.source_time(2400)));
        assert!(!restored.layers[0].contains(restored.source_time(2500)));
        assert!(project.remove(0));
        assert!(!project.remove(0));
    }
}
