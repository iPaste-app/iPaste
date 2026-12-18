use crate::{
    clipboard::{
        capture::{
            captured_image_from_source, captured_item_from_encoded_image, captured_item_from_image,
            image_from_source, image_from_source_path,
        },
        marker::ClipboardMarker,
    },
    support::new_id,
    Store,
};
use base64::{engine::general_purpose, Engine as _};
use std::{
    fs,
    path::{Path, PathBuf},
};

struct Fixture {
    root: PathBuf,
    store: Store,
}

impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("ipaste-image-capture-{}", new_id()));
        fs::create_dir_all(&root).unwrap();
        let store = Store {
            db_path: root.join("history.sqlite"),
        };
        store.migrate(&store.connect().unwrap()).unwrap();
        Self { root, store }
    }

    fn source(&self, extension: &str, format: image::ImageFormat) -> PathBuf {
        let path = self.root.join(format!("source.{extension}"));
        image::RgbImage::from_pixel(960, 640, image::Rgb([25, 70, 130]))
            .save_with_format(&path, format)
            .unwrap();
        path
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn image_capture_preserves_bytes_and_recopy_reuses_the_same_record() {
    let fixture = Fixture::new();
    for (extension, format) in [
        ("png", image::ImageFormat::Png),
        ("jpg", image::ImageFormat::Jpeg),
    ] {
        let source = fixture.source(extension, format);
        let bytes = fs::read(&source).unwrap();
        let captured = captured_item_from_encoded_image(bytes.clone()).unwrap();
        assert_eq!(captured.image_bytes.as_ref().unwrap(), &bytes);
        let capture = fixture.store.insert_captured_item(captured).unwrap();
        assert!(capture.was_inserted);
        let first = capture.clip;
        assert_eq!(Path::new(&first.text).extension().unwrap(), extension);
        assert!(!fixture
            .store
            .image_dir()
            .unwrap()
            .join("thumbnails")
            .exists());

        let copied = captured_image_from_source(&first.text).unwrap();
        assert_eq!(copied.content_hash, first.content_hash);
        let second = fixture.store.insert_captured_item(copied).unwrap();
        assert!(!second.was_inserted);
        assert_eq!(first.id, second.clip.id);

        let data_url = format!(
            "data:{};base64,{}",
            format.to_mime_type(),
            general_purpose::STANDARD.encode(&bytes)
        );
        let from_data_url = captured_image_from_source(&data_url).unwrap();
        assert_eq!(from_data_url.content_hash, first.content_hash);
    }
}

#[test]
fn image_capture_thumbnail_is_lazy_and_cannot_read_outside_owned_images() {
    let fixture = Fixture::new();
    let source = fixture.source("jpg", image::ImageFormat::Jpeg);
    assert!(fixture
        .store
        .image_thumbnail(source.to_str().unwrap())
        .is_err());
    let captured = captured_item_from_encoded_image(fs::read(&source).unwrap()).unwrap();
    let clip = fixture.store.insert_captured_item(captured).unwrap().clip;
    let original = fs::read(&clip.text).unwrap();
    assert!(fixture
        .store
        .read_clip_image_data_url(source.to_string_lossy().into_owned())
        .is_err());
    let data_url = fixture
        .store
        .read_clip_image_data_url(clip.text.clone())
        .unwrap();
    assert_eq!(
        data_url,
        format!(
            "data:image/jpeg;base64,{}",
            general_purpose::STANDARD.encode(&original)
        )
    );
    assert_eq!(
        fixture
            .store
            .read_clip_image_data_url(data_url.clone())
            .unwrap(),
        data_url
    );
    let thumbnail = fixture.store.image_thumbnail(&clip.text).unwrap();
    assert_ne!(thumbnail, clip.text);
    let preview = image_from_source(&thumbnail).unwrap();
    assert_eq!((preview.width, preview.height), (480, 320));
    assert_eq!(fs::read(&clip.text).unwrap(), original);
    assert_eq!(
        fixture.store.image_thumbnail(&clip.text).unwrap(),
        thumbnail
    );
    assert!(fixture.store.image_thumbnail(&thumbnail).is_err());
}

#[test]
fn image_capture_change_gate_only_skips_successfully_recorded_changes() {
    let marker = ClipboardMarker::default();
    assert!(!marker.already_seen(Some(10)));
    // A decision to process is not an acknowledgement: failed capture can retry.
    for _ in 0..2 {
        assert!(marker.should_capture(Some(10), "png-a"));
        assert!(!marker.already_seen(Some(10)));
        assert!(marker.should_capture(None, "png-a"));
    }
    marker.remember(Some(10), Some("png-a".into()));
    assert!(marker.already_seen(Some(10)));
    assert!(!marker.should_capture(Some(10), "png-a"));
    // A deliberate second copy still refreshes the existing record.
    assert!(marker.should_capture(Some(11), "png-a"));
    assert!(!marker.already_seen(None));
    assert!(!marker.should_capture(None, "png-a"));
    assert!(marker.should_capture(None, "png-b"));
}

#[cfg(target_os = "linux")]
#[test]
fn x11_ignores_a_delayed_notification_for_an_ephemeral_write() {
    let marker = ClipboardMarker::default();
    marker.remember(Some(12), Some("old".into()));
    marker.remember_current(Some("otp".to_owned()));
    assert!(!marker.should_capture(Some(13), "otp"));
    marker.remember(Some(13), None);
    assert!(marker.should_capture(Some(14), "otp"));
}

#[test]
#[ignore = "manual timing comparison; does not access the system clipboard"]
fn image_capture_timing_comparison() {
    let fixture = Fixture::new();
    let source = fixture.root.join("timing.png");
    image::RgbImage::from_fn(1920, 1080, |x, y| {
        image::Rgb([
            (x.wrapping_mul(17) ^ y) as u8,
            (y.wrapping_mul(31) ^ x) as u8,
            (x + y) as u8,
        ])
    })
    .save(&source)
    .unwrap();
    let start = std::time::Instant::now();
    let old = captured_item_from_image(image_from_source_path(&source).unwrap()).unwrap();
    let previous = start.elapsed();
    let start = std::time::Instant::now();
    let captured = captured_item_from_encoded_image(fs::read(&source).unwrap()).unwrap();
    let optimized = start.elapsed();
    assert_eq!(old.preview_text, captured.preview_text);
    eprintln!("1920x1080 PNG capture: previous={previous:?}, optimized={optimized:?}");
}
