//! Optional end-to-end extraction check against the generated fixture folder.
//! Run `python3 scripts/make_fixtures.py` first; the test skips cleanly when the
//! folder is absent so `cargo test` still works in a fresh checkout.

use std::path::PathBuf;

use sift_lib::model::FileKind;
use sift_lib::scan::scan_folder;

fn fixture_root() -> Option<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()?
        .join("fixtures")
        .join("messy_downloads");
    root.is_dir().then_some(root)
}

#[test]
fn reads_real_content_from_fixtures() {
    let Some(root) = fixture_root() else {
        eprintln!("fixtures missing; run scripts/make_fixtures.py");
        return;
    };
    let result = scan_folder(&root, true).unwrap();
    let find = |name: &str| {
        result
            .items
            .iter()
            .find(|item| item.name == name)
            .unwrap_or_else(|| panic!("missing fixture {name}"))
    };

    assert!(
        result.items.len() >= 14,
        "expected a full folder, got {}",
        result.items.len()
    );

    let photo = find("IMG_2048.jpg");
    assert_eq!(photo.kind, FileKind::Image);
    assert_eq!(photo.metadata.width, Some(1600));
    assert!(photo.metadata.palette.is_some());
    assert_eq!(
        photo.metadata.camera.as_deref(),
        Some("Apple iPhone 13 Pro")
    );
    assert_eq!(photo.metadata.taken_at.as_deref(), Some("2023-07-14 19:42"));

    let invoice = find("scan_0043.pdf");
    assert_eq!(invoice.kind, FileKind::Pdf);
    let text = invoice
        .metadata
        .excerpt
        .clone()
        .unwrap_or_default()
        .to_uppercase();
    assert!(text.contains("INVOICE"), "PDF text was: {text:?}");
    assert!(text.contains("ACME"), "PDF text was: {text:?}");

    let contract = find("contract_draft_final_v3.pdf");
    assert!(contract
        .metadata
        .excerpt
        .as_deref()
        .unwrap_or("")
        .to_uppercase()
        .contains("AGREEMENT"));

    let notes = find("notes_meeting.txt");
    assert_eq!(notes.kind, FileKind::Text);
    assert!(notes.metadata.word_count.unwrap_or(0) > 20);
    assert!(notes
        .metadata
        .excerpt
        .as_deref()
        .unwrap_or("")
        .contains("Launch date"));

    let docx = find("document(1).docx");
    assert_eq!(docx.kind, FileKind::Document);
    assert!(docx
        .metadata
        .excerpt
        .as_deref()
        .unwrap_or("")
        .contains("Q3 Product Roadmap"));

    let song = find("track01.mp3");
    assert_eq!(song.kind, FileKind::Audio);
    assert_eq!(song.metadata.artist.as_deref(), Some("Neon Harbor"));
    assert_eq!(song.metadata.album.as_deref(), Some("City Lights"));
    assert_eq!(song.metadata.year, Some(2024));

    let video = find("VID_20240102_113355.mp4");
    assert_eq!(video.kind, FileKind::Video);
    assert_eq!(
        video.metadata.title.as_deref(),
        Some("Sunrise over the harbor")
    );
    assert!(video.metadata.duration_secs.unwrap_or(0.0) > 1.0);
    assert_eq!(video.metadata.width, Some(1280));

    let archive = find("archive (1).zip");
    assert_eq!(archive.kind, FileKind::Other);

    let nested = find("IMG_1001.jpg");
    assert_eq!(nested.rel_path.replace('\\', "/"), "old_stuff/IMG_1001.jpg");
}
