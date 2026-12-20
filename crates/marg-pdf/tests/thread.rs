//! Document thread: open, info, full-page and tile renders.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use marg_pdf::{
    DocInfo, DocThread, Edit, OpenError, Pixels, RenderKey, Request, Response, Scale, Tile,
};

const WAIT: Duration = Duration::from_secs(10);

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn open(t: &DocThread, path: PathBuf) -> (u64, Result<DocInfo, OpenError>) {
    t.send(Request::Open {
        path,
        password: None,
    });
    match t.recv_timeout(WAIT).expect("open response") {
        Response::Opened {
            generation, result, ..
        } => (generation, result),
        _ => panic!("expected Opened"),
    }
}

/// Render one key; all earlier responses have been received.
fn render(t: &DocThread, key: RenderKey) -> (u64, RenderKey, Result<Pixels, String>) {
    t.send(Request::Render {
        keys: vec![key],
        received: u64::MAX,
    });
    match t.recv_timeout(WAIT).expect("render response") {
        Response::Rendered {
            generation,
            key,
            result,
            ..
        } => (generation, key, result),
        _ => panic!("expected Rendered"),
    }
}

#[test]
fn open_reports_info() {
    let t = DocThread::spawn(|| ());
    let (generation, info) = open(&t, fixture("text.pdf"));
    let info = info.unwrap();
    assert_eq!(generation, 1);
    assert_eq!(info.page_sizes.len(), 2);
    assert_eq!(
        (info.page_sizes[0].width, info.page_sizes[0].height),
        (612.0, 792.0)
    );
    assert_eq!(info.labels.unwrap(), ["i", "1"]);
    assert_eq!(info.id.unwrap(), b"margtextfixture1");
    assert_eq!(info.title.as_deref(), Some("marg text fixture"));
    assert_eq!(info.author.as_deref(), Some("Ada Lovelace; Alan Turing"));
    assert_eq!(info.created.as_deref(), Some("D:20240315120000Z"));
}

#[test]
fn open_missing_file_is_an_error() {
    let t = DocThread::spawn(|| ());
    let (_, info) = open(&t, fixture("does-not-exist.pdf"));
    assert!(info.is_err());
    // Rendering without a document is an error, not a crash.
    let key = RenderKey {
        recolor: None,
        rev: 0,
        page: 0,
        scale: Scale::from_f32(1.0),
        tile: None,
    };
    assert!(render(&t, key).2.is_err());
}

#[test]
fn renders_whole_page_opaque() {
    let t = DocThread::spawn(|| ());
    open(&t, fixture("text.pdf")).1.unwrap();
    let key = RenderKey {
        recolor: None,
        rev: 0,
        page: 0,
        scale: Scale::from_f32(1.5),
        tile: None,
    };
    let (generation, got, px) = render(&t, key);
    let px = px.unwrap();
    assert_eq!((generation, got), (1, key));
    assert_eq!((px.width, px.height), (918, 1188));
    assert_eq!(px.rgba.len(), 918 * 1188 * 4);
    assert!(px.rgba.chunks(4).all(|p| p[3] == 255));
    assert!(px.rgba.chunks(4).any(|p| p[0] < 64));
}

#[test]
fn renders_edge_tile_clipped_to_page() {
    let t = DocThread::spawn(|| ());
    open(&t, fixture("text.pdf")).1.unwrap();
    // 612x792 at scale 1 with 512 px tiles: tile (1, 1) is 100x280.
    let key = RenderKey {
        recolor: None,
        rev: 0,
        page: 0,
        scale: Scale::from_f32(1.0),
        tile: Some(Tile {
            col: 1,
            row: 1,
            size: 512,
        }),
    };
    let px = render(&t, key).2.unwrap();
    assert_eq!((px.width, px.height), (100, 280));
    let outside = RenderKey {
        recolor: None,
        rev: 0,
        tile: Some(Tile {
            col: 2,
            row: 0,
            size: 512,
        }),
        ..key
    };
    assert!(render(&t, outside).2.is_err());
}

#[test]
fn reopen_bumps_generation() {
    let t = DocThread::spawn(|| ());
    assert_eq!(open(&t, fixture("text.pdf")).0, 1);
    assert_eq!(open(&t, fixture("text.pdf")).0, 2);
}

#[test]
fn failed_open_keeps_current_document() {
    let t = DocThread::spawn(|| ());
    open(&t, fixture("text.pdf")).1.unwrap();
    let (generation, result) = open(&t, fixture("does-not-exist.pdf"));
    assert!(result.is_err());
    assert_eq!(generation, 1);
    let key = RenderKey {
        recolor: None,
        rev: 0,
        page: 1,
        scale: Scale::from_f32(0.5),
        tile: None,
    };
    let (generation, _, px) = render(&t, key);
    assert_eq!(generation, 1);
    assert!(px.is_ok());
}

#[test]
fn page_sizes_follow_boxes_rotation_and_user_unit() {
    let path = fixture("boxes.pdf");
    let (doc, info) = marg_pdf::document::Doc::open(&path).unwrap();
    let sizes: Vec<_> = info
        .page_sizes
        .iter()
        .map(|s| (s.width, s.height))
        .collect();
    assert_eq!(
        sizes,
        [
            (792.0, 612.0),
            (500.0, 600.0),
            (300.0, 400.0),
            (595.0, 842.0),
            (600.0, 800.0)
        ]
    );
    for (i, fast) in info.page_sizes.iter().enumerate() {
        assert_eq!(doc.loaded_page_size(i).unwrap(), *fast, "page {i}");
    }
}

#[test]
fn offset_page_renders_from_its_top_left() {
    let t = DocThread::spawn(|| ());
    open(&t, fixture("boxes.pdf")).1.unwrap();
    let key = RenderKey {
        recolor: None,
        rev: 0,
        page: 2,
        scale: Scale::from_f32(1.0),
        tile: None,
    };
    let px = render(&t, key).2.unwrap();
    assert_eq!((px.width, px.height), (300, 400));
    // The text sits ~15 pt below the top edge, near the left edge.
    let w = px.width as usize;
    let dark_in_top_band = (0..40)
        .flat_map(|y| (0..150).map(move |x| (y * w + x) * 4))
        .any(|i| px.rgba[i] < 64);
    assert!(dark_in_top_band);
}

#[test]
fn keys_in_transit_are_not_rendered_twice() {
    // Count responses sent, so we can wait for one without consuming it.
    let sent = Arc::new(AtomicUsize::new(0));
    let counter = sent.clone();
    let t = DocThread::spawn(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    });
    open(&t, fixture("text.pdf")).1.unwrap();
    let key = |page| RenderKey {
        recolor: None,
        rev: 0,
        page,
        scale: Scale::from_f32(0.5),
        tile: None,
    };
    t.send(Request::Render {
        keys: vec![key(0)],
        received: 0,
    });
    // Wait until page 0 has been rendered, without consuming the response.
    let start = std::time::Instant::now();
    while sent.load(Ordering::SeqCst) < 2 {
        assert!(start.elapsed() < WAIT, "render timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
    // The caller has received nothing yet and asks again for page 0 and 1.
    t.send(Request::Render {
        keys: vec![key(0), key(1)],
        received: 0,
    });
    let pages: Vec<usize> = std::iter::from_fn(|| t.recv_timeout(Duration::from_secs(2)))
        .map(|r| match r {
            Response::Rendered { key, .. } => key.page,
            _ => panic!("expected Rendered"),
        })
        .collect();
    assert_eq!(pages, [0, 1]);
}

#[test]
fn text_requests_are_served_before_renders() {
    let t = DocThread::spawn(|| ());
    let (generation, _) = open(&t, fixture("columns.pdf"));
    let keys = (0..2)
        .map(|page| RenderKey {
            recolor: None,
            rev: 0,
            page,
            scale: Scale::from_f32(1.0),
            tile: None,
        })
        .collect();
    t.send(Request::Render { keys, received: 0 });
    t.send(Request::Text(1));
    let mut first_text = None;
    for i in 0..3 {
        if let Response::Text {
            generation: g,
            page,
            result,
        } = t.recv_timeout(WAIT).expect("response")
        {
            assert_eq!((g, page), (generation, 1));
            assert_eq!(result.unwrap().lines.len(), 1);
            first_text = Some(i);
        }
    }
    // At most the render already started comes first.
    assert!(first_text.is_some_and(|i| i <= 1), "{first_text:?}");
}

fn edit(t: &DocThread, tag: u64, e: Edit) -> (u64, usize, u32, Result<i32, String>) {
    t.send(Request::Edit { tag, edit: e });
    match t.recv_timeout(WAIT).expect("edit response") {
        Response::Edited {
            tag: got,
            page,
            rev,
            result,
            ..
        } => (got, page, rev, result),
        _ => panic!("expected Edited"),
    }
}

/// RGB of the pixel at (x, y) points on page 0 rendered at scale 1.
fn pixel(t: &DocThread, rev: u32, x: u32, y: u32) -> [u8; 3] {
    let key = RenderKey {
        recolor: None,
        page: 0,
        rev,
        scale: Scale::from_f32(1.0),
        tile: None,
    };
    let (_, _, px) = render(t, key);
    let px = px.unwrap();
    let i = ((y * px.width + x) * 4) as usize;
    [px.rgba[i], px.rgba[i + 1], px.rgba[i + 2]]
}

#[test]
fn highlight_create_and_delete_render() {
    use marg_core::annot::{AnnotKind, AnnotSpec};
    use marg_core::text::BBox;
    let t = DocThread::spawn(|| ());
    open(&t, fixture("columns.pdf")).1.unwrap();
    // An empty area of the page, so the highlight colour shows unmixed.
    let spec = AnnotSpec {
        page: 0,
        kind: AnnotKind::Highlight,
        rects: vec![BBox::new(100.0, 400.0, 200.0, 420.0)],
        color: [0xFF, 0xD4, 0x00],
        opacity: 1.0,
        stroke_pt: 0.0,
        subject: "Key point".into(),
        author: "test".into(),
        contents: None,
    };
    assert_eq!(pixel(&t, 0, 150, 410), [255, 255, 255]);
    let (tag, page, rev, xref) = edit(&t, 7, Edit::Create(spec));
    assert_eq!((tag, page, rev), (7, 0, 1));
    let xref = xref.unwrap();
    let [r, g, b] = pixel(&t, 1, 150, 410);
    assert!(r > 240 && (200..230).contains(&g) && b < 30, "{r} {g} {b}");
    let (_, _, rev, deleted) = edit(&t, 8, Edit::Delete { page: 0, xref });
    assert_eq!((rev, deleted), (2, Ok(xref)));
    assert_eq!(pixel(&t, 2, 150, 410), [255, 255, 255]);
    // Deleting again fails and leaves the revision alone.
    let (_, _, rev, again) = edit(&t, 9, Edit::Delete { page: 0, xref });
    assert!(again.is_err());
    assert_eq!(rev, 2);
}

#[test]
fn search_streams_hits_from_the_start_page_and_wraps() {
    let t = DocThread::spawn(|| ());
    let (generation, _) = open(&t, fixture("text.pdf"));
    t.send(Request::Search {
        id: 7,
        query: "page".into(),
        from: 1,
    });
    let mut pages = Vec::new();
    loop {
        match t.recv_timeout(WAIT).expect("search response") {
            Response::Searched {
                generation: g,
                id,
                page,
                hits,
            } => {
                assert_eq!((g, id), (generation, 7));
                assert!(hits.iter().all(|h| h.page == page && !h.rects.is_empty()));
                pages.push(page);
            }
            Response::SearchDone { id, .. } => {
                assert_eq!(id, 7);
                break;
            }
            _ => panic!("unexpected response"),
        }
    }
    assert_eq!(pages, [1, 0]);
}

#[test]
fn checks_the_disk_on_its_own_and_reports_a_change_once() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("thread-disk");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("text.pdf");
    std::fs::copy(fixture("text.pdf"), &path).unwrap();
    let wakes = Arc::new(AtomicUsize::new(0));
    let w = wakes.clone();
    let t = DocThread::spawn(move || {
        w.fetch_add(1, Ordering::SeqCst);
    });
    let (generation, info) = open(&t, path.clone());
    info.unwrap();
    t.send(Request::CheckDiskEvery(Some(Duration::from_millis(20))));
    // Unchanged: the thread checks but sends nothing.
    assert!(t.recv_timeout(Duration::from_millis(200)).is_none());
    let woken = wakes.load(Ordering::SeqCst);
    // Another program rewrites the file (a different size, so the change
    // shows even with coarse modification times).
    let mut bytes = std::fs::read(&path).unwrap();
    bytes.extend_from_slice(b"\n% changed\n");
    std::fs::write(&path, bytes).unwrap();
    match t.recv_timeout(Duration::from_secs(2)) {
        Some(Response::DiskChanged { generation: g }) => assert_eq!(g, generation),
        _ => panic!("expected DiskChanged"),
    }
    assert!(wakes.load(Ordering::SeqCst) > woken);
    // Once per change.
    assert!(t.recv_timeout(Duration::from_millis(200)).is_none());
    // Off: no more checks.
    t.send(Request::CheckDiskEvery(None));
    std::fs::write(&path, b"%PDF-broken").unwrap();
    assert!(t.recv_timeout(Duration::from_millis(200)).is_none());
    drop(t);
    std::fs::remove_dir_all(&dir).unwrap();
}
