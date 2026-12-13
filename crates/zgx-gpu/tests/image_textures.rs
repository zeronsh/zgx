//! Images' own textures past their budget (64 MiB): those not drawn this
//! frame go, least recently drawn first, and upload again when drawn. A long
//! page of photos scrolled through drew until its 54th, then every frame
//! failed.
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};
use zgx::{image::ImageData, scene::*};
use zgx_gpu::GpuRenderer;

fn photo(i: u32) -> NodeKind {
    let pixels: Vec<u8> = (0..640 * 480)
        .flat_map(|p| [(p % 251) as u8, (i * 2) as u8, 90, 255])
        .collect();
    NodeKind::Image(Arc::new(ImageData::new(640, 480, pixels).unwrap()))
}
fn photo_style() -> Style {
    Style {
        width: Some(640.),
        height: Some(480.),
        ..Default::default()
    }
}
fn page(height: f32, photos: u32) -> (Scene, NodeId) {
    let mut scene = Scene::new(800., height);
    let column = scene.append(
        scene.root(),
        NodeKind::Container(Layout::Column),
        Style::default(),
    );
    for i in 0..photos {
        scene.append(column, photo(i), photo_style());
    }
    (scene, column)
}
fn scroll(scene: &mut Scene, column: NodeId, to: f32) -> Vec<Rect> {
    scene.set_style(
        column,
        Style {
            margin: Insets {
                top: -to,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    scene.flush().damage
}

/// Held by each test: `zgx::image::release_decoded` gives back every kept
/// file's pixels in the process, so a test releasing them would take another's
/// from under it (a decoded copy it reads, or one its frames wait on). One that
/// releases runs alone; the rest together.
static KEPT_COPIES: RwLock<()> = RwLock::new(());
fn decoded_kept() -> RwLockReadGuard<'static, ()> {
    KEPT_COPIES
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
fn releases_decoded() -> RwLockWriteGuard<'static, ()> {
    KEPT_COPIES
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[test]
fn a_long_page_of_photos_scrolls_down_and_back() {
    let _decoded = decoded_kept();
    let (mut scene, column) = page(600., 100);
    let mut gpu = GpuRenderer::new(800, 600).unwrap();
    let damage = scene.flush().damage;
    gpu.render(&scene, &damage).unwrap();
    // 100 photos of 1.2 MB: the budget holds about 54.
    for step in 1..100 {
        let damage = scroll(&mut scene, column, step as f32 * 480.);
        gpu.render(&scene, &damage)
            .unwrap_or_else(|e| panic!("photo {step}: {e}"));
    }
    // Back to the top: the photos given back upload again as they show.
    let mut uploads = 0;
    for step in (0..99).rev() {
        let damage = scroll(&mut scene, column, step as f32 * 480.);
        uploads += gpu.render(&scene, &damage).unwrap().image_uploads;
    }
    assert!(
        uploads > 0 && uploads < 99,
        "{uploads} uploads scrolling back"
    );
}

/// With kept files' decoded copies bounded (as a desktop host bounds them),
/// textures may hold as much, those of rows scrolled past and taken out of
/// the scene too: scrolling back through 100 photos (123 MB), as a list
/// mounts only the rows in view, draws each from its texture, where 64 MiB
/// of them, and 32 MiB of those gone, uploaded again.
#[test]
fn textures_hold_as_much_as_decoded_copies_may() {
    let _alone = releases_decoded();
    let photos: Vec<NodeKind> = (0..100).map(photo).collect();
    let uploads_back = |decoded: Option<usize>| {
        let before = zgx::image::decoded_budget();
        if let Some(bytes) = decoded {
            zgx::image::set_decoded_budget(bytes);
        }
        let mut scene = Scene::new(800., 600.);
        let column = scene.append(
            scene.root(),
            NodeKind::Container(Layout::Column),
            Style::default(),
        );
        let mut gpu = GpuRenderer::new(800, 600).unwrap();
        // The rows in view, alone: the photo at the top and the next.
        let mut show = |scene: &mut Scene, top: usize| {
            for child in scene.children(column).to_vec() {
                scene.remove(child);
            }
            for photo in photos.iter().skip(top).take(2) {
                scene.append(column, photo.clone(), photo_style());
            }
            let damage = scene.flush().damage;
            gpu.render(scene, &damage).unwrap().image_uploads
        };
        for top in 0..100 {
            show(&mut scene, top);
        }
        let back: usize = (0..99).rev().map(|top| show(&mut scene, top)).sum();
        zgx::image::set_decoded_budget(before);
        back
    };
    assert!(
        uploads_back(None) > 0,
        "unbounded copies: textures within 64 MiB"
    );
    assert_eq!(
        uploads_back(Some(192 << 20)),
        0,
        "drawn again from their textures"
    );
}

/// More than the budget drawn in one frame: nothing drawn there can go, so
/// the last are drawn at a lower resolution, and none is left out, nor an
/// issue raised. (Stacked, half transparent: each one shows.)
#[test]
fn more_photos_than_the_budget_in_one_frame_draw_what_fits() {
    let _decoded = decoded_kept();
    let mut scene = Scene::new(800., 600.);
    let stack = scene.append(
        scene.root(),
        NodeKind::Container(Layout::Overlay),
        Style::default(),
    );
    for i in 0..60u32 {
        let pixels: Vec<u8> = (0..640 * 480)
            .flat_map(|p| [(p % 251) as u8, (i * 2) as u8, 90, 128])
            .collect();
        let image = Arc::new(ImageData::new(640, 480, pixels).unwrap());
        scene.append(stack, NodeKind::Image(image), photo_style());
    }
    let mut gpu = GpuRenderer::new(800, 600).unwrap();
    let damage = scene.flush().damage;
    gpu.render(&scene, &damage).unwrap();
    assert_eq!(gpu.take_issues(), Vec::<String>::new());
    let stats = gpu.debug_cache_stats();
    assert_eq!(stats.image_textures, 60, "every one drawn");
    // (With what the last, each cut to 64 pixels, may go over it.)
    assert!(
        stats.image_bytes <= 64 * 1024 * 1024 + 60 * 64 * 48 * 4,
        "{}",
        stats.image_bytes
    );
}

/// A script's picture keeps its file: nothing is decoded until it is
/// drawn, the first frame goes without it (and says it waited), and once
/// decoded off the main thread it draws at the size it is shown, its
/// decoded copy ready to go.
#[test]
fn a_kept_file_draws_once_decoded_at_the_size_it_shows() {
    let _decoded = decoded_kept();
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(400, 300, image::Rgba([230, 20, 20, 255]))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let picture = zgx_gpu::assets::decode_image_kept(Arc::from(png)).unwrap();
    assert!(picture.keeps_file());
    assert_eq!((picture.width(), picture.height()), (400, 300));
    let mut scene = Scene::new(200., 200.);
    scene.append(
        scene.root(),
        NodeKind::Image(picture.clone()),
        Style {
            width: Some(100.),
            height: Some(75.),
            ..Default::default()
        },
    );
    let mut gpu = GpuRenderer::new(200, 200).unwrap();
    let damage = scene.flush().damage;
    gpu.render(&scene, &damage).unwrap();
    // (`images_decoded` takes that the first frame waited for it.)
    assert_eq!(gpu.debug_cache_stats().image_textures, 0);
    let mut drawn = false;
    for _ in 0..500 {
        std::thread::sleep(std::time::Duration::from_millis(4));
        // As the host does once told they are decoded: not otherwise, so a
        // frame that patched only what changed would be caught.
        if gpu.images_decoded() {
            gpu.render(&scene, &[Rect::new(0., 0., 200., 200.)])
                .unwrap();
        }
        if gpu.debug_cache_stats().image_textures == 1 {
            drawn = true;
            break;
        }
    }
    assert!(drawn, "drawn once decoded");
    assert_eq!(
        gpu.debug_cache_stats().image_bytes,
        100 * 75 * 4,
        "at the size it shows"
    );
    assert!(gpu.take_images_uploaded(), "its decoded copy may go");
    assert!(gpu.readback().unwrap()[(30 * 200 + 30) * 4] > 200);
}

/// A picture's row scrolled out of a list and back: its node is new, its image
/// the same, its decoded pixels given up long since. Its texture waited, so it
/// draws in the frame it returns, not blank until it decodes again; once the
/// window has gone idle it has gone, and memory with it.
#[test]
fn a_kept_file_returning_to_the_scene_draws_at_once() {
    let _decoded = releases_decoded();
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(400, 300, image::Rgba([230, 20, 20, 255]))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let picture = zgx_gpu::assets::decode_image_kept(Arc::from(png)).unwrap();
    let style = || Style {
        width: Some(100.),
        height: Some(75.),
        ..Default::default()
    };
    let whole = [Rect::new(0., 0., 200., 200.)];
    let mut scene = Scene::new(200., 200.);
    let mut gpu = GpuRenderer::new(200, 200).unwrap();
    let node = scene.append(scene.root(), NodeKind::Image(picture.clone()), style());
    scene.flush();
    gpu.render(&scene, &whole).unwrap();
    for _ in 0..500 {
        std::thread::sleep(std::time::Duration::from_millis(4));
        if gpu.images_decoded() {
            gpu.render(&scene, &whole).unwrap();
        }
        if gpu.debug_cache_stats().image_textures == 1 {
            break;
        }
    }
    assert_eq!(gpu.debug_cache_stats().image_textures, 1, "decoded");
    assert!(gpu.take_images_uploaded());
    // Its pixels given up, as the host does after uploads.
    zgx::image::release_decoded();

    let red = |gpu: &GpuRenderer| gpu.readback().unwrap()[(30 * 200 + 30) * 4];
    scene.remove(node);
    scene.flush();
    gpu.render(&scene, &whole).unwrap();
    assert!(red(&gpu) < 100, "gone with its row");
    let node = scene.append(scene.root(), NodeKind::Image(picture.clone()), style());
    scene.flush();
    gpu.render(&scene, &whole).unwrap();
    assert!(!gpu.images_decoded(), "nothing to wait for");
    assert!(red(&gpu) > 200, "drawn in the frame it returns");

    // Gone again, and the window idle: its texture goes too.
    scene.remove(node);
    scene.flush();
    gpu.render(&scene, &whole).unwrap();
    assert_eq!(gpu.debug_cache_stats().image_textures, 1, "kept");
    gpu.trim();
    assert_eq!(gpu.debug_cache_stats().image_textures, 0, "given back");
}

/// What textures of pictures no node shows may hold is bounded, the least
/// recently drawn going first. (Held by the app, as a cache holds them: one
/// nothing holds goes with its node, below.)
#[test]
fn textures_of_images_gone_are_bounded() {
    let _decoded = decoded_kept();
    let whole = [Rect::new(0., 0., 800., 600.)];
    let mut scene = Scene::new(800., 600.);
    let mut gpu = GpuRenderer::new(800, 600).unwrap();
    // 40 photos of 1.2 MB, each in the scene a frame: 48 MB seen, 32 MB kept.
    let mut held = Vec::new();
    for i in 0..40 {
        let photo = photo(i);
        held.push(photo.clone());
        let node = scene.append(scene.root(), photo, photo_style());
        scene.flush();
        gpu.render(&scene, &whole).unwrap();
        scene.remove(node);
        scene.flush();
        gpu.render(&scene, &whole).unwrap();
    }
    let stats = gpu.debug_cache_stats();
    assert!(
        stats.image_bytes <= 32 * 1024 * 1024,
        "{}",
        stats.image_bytes
    );
    assert!(
        stats.image_bytes >= 24 * 1024 * 1024,
        "{}",
        stats.image_bytes
    );
    gpu.trim();
    assert_eq!(gpu.debug_cache_stats().image_bytes, 0);
    drop(held);
}

/// A picture replaced by another, frame after frame, as a video's frames
/// are: one nothing holds any more can't be shown again, so its texture goes
/// with it, not kept for its node's return. A player kept nine of them
/// (32 MB of 1280 by 720 frames) as it played and for as long as it paused.
#[test]
fn a_picture_nothing_holds_gives_its_texture_back_once_replaced() {
    let _decoded = decoded_kept();
    let whole = [Rect::new(0., 0., 800., 600.)];
    let mut scene = Scene::new(800., 600.);
    let mut gpu = GpuRenderer::new(800, 600).unwrap();
    let node = scene.append(scene.root(), photo(0), photo_style());
    for i in 1..40 {
        scene.set_kind(node, photo(i));
        scene.flush();
        gpu.render(&scene, &whole).unwrap();
    }
    let stats = gpu.debug_cache_stats();
    assert_eq!(stats.image_textures, 1, "{} bytes held", stats.image_bytes);
    // One still held (an app's cache), shown again, draws without uploading.
    let kept = photo(40);
    scene.set_kind(node, kept.clone());
    scene.flush();
    gpu.render(&scene, &whole).unwrap();
    scene.set_kind(node, photo(41));
    scene.flush();
    gpu.render(&scene, &whole).unwrap();
    assert_eq!(gpu.debug_cache_stats().image_textures, 2, "a held one kept");
    scene.set_kind(node, kept);
    scene.flush();
    assert_eq!(gpu.render(&scene, &whole).unwrap().image_uploads, 0);
}

/// A 2 by 2 checker, black and white, drawn at 100 by 100: smooth, its
/// middle blends them; pixelated (`Scene::set_image_rendering`), each point
/// is the nearest of the four, black or white, as an image and as a
/// background image alike.
#[test]
fn pixelated_images_take_the_nearest_pixel() {
    let _decoded = decoded_kept();
    use zgx::decoration::{Background, Decoration};
    use zgx::image::ImageRendering;
    let checker = Arc::new(
        ImageData::new(
            2,
            2,
            vec![
                0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0, 0, 0, 255,
            ],
        )
        .unwrap(),
    );
    // Grey values (neither black nor white) along a row through the middle.
    let greys = |background: bool, rendering: ImageRendering| {
        let mut scene = Scene::new(100., 100.);
        scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
        let kind = match background {
            false => NodeKind::Image(checker.clone()),
            true => NodeKind::Quad(QuadStyle {
                decoration: Some(Arc::new(Decoration {
                    background: Some(Background::Image {
                        image: checker.clone(),
                        fit: Default::default(),
                    }),
                    ..Default::default()
                })),
                ..Default::default()
            }),
        };
        let node = scene.append(
            scene.root(),
            kind,
            Style {
                width: Some(100.),
                height: Some(100.),
                ..Default::default()
            },
        );
        scene.set_image_rendering(node, rendering);
        let mut gpu = GpuRenderer::new(100, 100).unwrap();
        let damage = scene.flush().damage;
        gpu.render(&scene, &damage).unwrap();
        let pixels = gpu.readback().unwrap();
        (0..100)
            .map(|x| pixels[(25 * 100 + x) * 4])
            .filter(|v| (8..248).contains(v))
            .count()
    };
    for background in [false, true] {
        let smooth = greys(background, ImageRendering::Auto);
        assert!(
            smooth > 20,
            "background {background}: smooth blends ({smooth} greys)"
        );
        let pixelated = greys(background, ImageRendering::Pixelated);
        assert_eq!(
            pixelated, 0,
            "background {background}: pixelated is black or white"
        );
    }
}

/// Pixelated and drawn smaller than it is, an image takes the nearest of
/// its own pixels, as Chrome's does: one-pixel black and white columns drawn
/// at 0.6 of their size show black and white alone, never the grey of
/// columns averaged down to the size drawn (which smooth takes), as an
/// image and as a background image alike.
#[test]
fn pixelated_images_drawn_smaller_take_the_nearest_pixel() {
    let _decoded = decoded_kept();
    use zgx::decoration::{Background, Decoration};
    use zgx::image::ImageRendering;
    let columns = Arc::new(
        ImageData::new(
            40,
            40,
            (0..40 * 40)
                .flat_map(|at| match at % 2 {
                    0 => [0, 0, 0, 255],
                    _ => [255, 255, 255, 255],
                })
                .collect::<Vec<u8>>(),
        )
        .unwrap(),
    );
    let greys = |background: bool, rendering: ImageRendering| {
        let mut scene = Scene::new(24., 24.);
        scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
        let kind = match background {
            false => NodeKind::Image(columns.clone()),
            true => NodeKind::Quad(QuadStyle {
                decoration: Some(Arc::new(Decoration {
                    background: Some(Background::Image {
                        image: columns.clone(),
                        fit: Default::default(),
                    }),
                    ..Default::default()
                })),
                ..Default::default()
            }),
        };
        let node = scene.append(
            scene.root(),
            kind,
            Style {
                width: Some(24.),
                height: Some(24.),
                ..Default::default()
            },
        );
        scene.set_image_rendering(node, rendering);
        let mut gpu = GpuRenderer::new(24, 24).unwrap();
        let damage = scene.flush().damage;
        gpu.render(&scene, &damage).unwrap();
        let pixels = gpu.readback().unwrap();
        (0..24)
            .map(|x| pixels[(12 * 24 + x) * 4])
            .filter(|v| (8..248).contains(v))
            .count()
    };
    for background in [false, true] {
        let smooth = greys(background, ImageRendering::Auto);
        assert!(
            smooth > 12,
            "background {background}: smooth averages ({smooth} greys)"
        );
        let pixelated = greys(background, ImageRendering::Pixelated);
        assert_eq!(
            pixelated, 0,
            "background {background}: pixelated is black or white"
        );
    }
}

/// An image drawn at its size and at under a third of it in one frame (a
/// photo and its thumbnail) is held once, at the larger size, and the smaller
/// draw samples a mip level averaged down to near its size, as Chrome's
/// draws take the level at least their size: one-pixel columns at 20 of 64
/// are an even grey, not columns skipped and blended unevenly. Either way
/// round, the smaller drawn first too. A pixelated draw of it beside them
/// still takes the nearest of its own pixels.
#[test]
fn an_image_drawn_smaller_too_samples_a_mip_level() {
    let _decoded = decoded_kept();
    use zgx::image::ImageRendering;
    let columns = Arc::new(
        ImageData::new(
            64,
            64,
            (0..64 * 64)
                .flat_map(|at| match at % 2 {
                    0 => [0, 0, 0, 255],
                    _ => [255, 255, 255, 255],
                })
                .collect::<Vec<u8>>(),
        )
        .unwrap(),
    );
    for smaller_first in [false, true] {
        let mut scene = Scene::new(104., 64.);
        scene.set_kind(scene.root(), NodeKind::Container(Layout::Row));
        let sides = match smaller_first {
            false => [64., 20., 20.],
            true => [20., 20., 64.],
        };
        let nodes = sides.map(|side| {
            scene.append(
                scene.root(),
                NodeKind::Image(columns.clone()),
                Style {
                    width: Some(side),
                    height: Some(side),
                    ..Default::default()
                },
            )
        });
        let (smooth, pixelated) = match smaller_first {
            false => (64, 84),
            true => (0, 20),
        };
        scene.set_image_rendering(
            nodes[if smaller_first { 1 } else { 2 }],
            ImageRendering::Pixelated,
        );
        let mut gpu = GpuRenderer::new(104, 64).unwrap();
        let damage = scene.flush().damage;
        gpu.render(&scene, &damage).unwrap();
        let pixels = gpu.readback().unwrap();
        let row = |from: usize| {
            (from + 2..from + 18)
                .map(|x| pixels[(10 * 104 + x) * 4])
                .collect::<Vec<u8>>()
        };
        let small = row(smooth);
        assert!(
            small.iter().all(|v| (112..=144).contains(v)),
            "smaller first {smaller_first}: an even grey ({small:?})"
        );
        let hard = row(pixelated);
        assert!(
            hard.iter().all(|v| *v <= 8 || *v >= 247),
            "smaller first {smaller_first}: pixelated is black or white ({hard:?})"
        );
    }
}

/// An image drawn at its size and smaller in one frame samples its levels
/// as Chrome's GPU does: cc's level, its largest halving still covering the
/// draw, sampled half a level down, so a draw past 1/sqrt(2) of that level
/// blends part of the next. One-pixel columns 64 wide drawn 38 wide (1.68
/// texels a pixel) take a quarter of the next level's even grey: no pixel
/// black or white, as Chrome draws them (one level alone, 0 and 255). Drawn
/// 30 wide (2.13) they take level 1 alone, an even grey, not part of the
/// columns above it.
#[test]
fn an_image_drawn_smaller_blends_its_mip_levels_as_chromes_gpu_does() {
    let _decoded = decoded_kept();
    let columns = Arc::new(
        ImageData::new(
            64,
            64,
            (0..64 * 64)
                .flat_map(|at| match at % 2 {
                    0 => [0, 0, 0, 255],
                    _ => [255, 255, 255, 255],
                })
                .collect::<Vec<u8>>(),
        )
        .unwrap(),
    );
    let mut scene = Scene::new(132., 64.);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Row));
    for side in [64., 38., 30.] {
        scene.append(
            scene.root(),
            NodeKind::Image(columns.clone()),
            Style {
                width: Some(side),
                height: Some(side),
                ..Default::default()
            },
        );
    }
    let mut gpu = GpuRenderer::new(132, 64).unwrap();
    let damage = scene.flush().damage;
    gpu.render(&scene, &damage).unwrap();
    let pixels = gpu.readback().unwrap();
    let row = |from: usize, to: usize| {
        (from + 2..to - 2)
            .map(|x| pixels[(10 * 132 + x) * 4])
            .collect::<Vec<u8>>()
    };
    let blended = row(64, 102);
    assert!(
        blended.iter().all(|v| (20..=235).contains(v))
            && blended.iter().max().unwrap() - blended.iter().min().unwrap() > 100,
        "38 wide: a quarter of the next level's grey ({blended:?})"
    );
    let level = row(102, 132);
    assert!(
        level.iter().all(|v| (112..=144).contains(v)),
        "30 wide: level 1 alone, an even grey ({level:?})"
    );
}

/// An image drawn pixelated and smaller, then smooth at the same size beside
/// it, in that order: the pixelated draw takes the nearest of its own
/// pixels and the smooth one an even grey, not the nearest texels the first
/// draw held it at, this frame or the next.
#[test]
fn an_image_drawn_pixelated_then_smooth_samples_each_its_own_way() {
    let _decoded = decoded_kept();
    use zgx::image::ImageRendering;
    let columns = Arc::new(
        ImageData::new(
            64,
            64,
            (0..64 * 64)
                .flat_map(|at| match at % 2 {
                    0 => [0, 0, 0, 255],
                    _ => [255, 255, 255, 255],
                })
                .collect::<Vec<u8>>(),
        )
        .unwrap(),
    );
    let mut scene = Scene::new(40., 20.);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Row));
    let nodes = [20., 20.].map(|side| {
        scene.append(
            scene.root(),
            NodeKind::Image(columns.clone()),
            Style {
                width: Some(side),
                height: Some(side),
                ..Default::default()
            },
        )
    });
    scene.set_image_rendering(nodes[0], ImageRendering::Pixelated);
    let mut gpu = GpuRenderer::new(40, 20).unwrap();
    for frame in 0..2 {
        let damage = match frame {
            0 => scene.flush().damage,
            // All of it again: drawn from the textures held.
            _ => vec![zgx::scene::Rect::new(0., 0., 40., 20.)],
        };
        gpu.render(&scene, &damage).unwrap();
        let pixels = gpu.readback().unwrap();
        let row = |from: usize| {
            (from + 2..from + 18)
                .map(|x| pixels[(10 * 40 + x) * 4])
                .collect::<Vec<u8>>()
        };
        let hard = row(0);
        assert!(
            hard.iter().all(|v| *v <= 8 || *v >= 247),
            "frame {frame}: pixelated is black or white ({hard:?})"
        );
        let small = row(20);
        assert!(
            small.iter().all(|v| (112..=144).contains(v)),
            "frame {frame}: an even grey ({small:?})"
        );
    }
}

/// A script's picture (a kept file, decoded as drawn) drawn pixelated takes
/// the nearest pixel too, once its pixels are decoded: a 4 by 4 checker at
/// 64 by 64 is 16 hard squares (Zeron's lightbox at 300%). Said of the box
/// around it, as an image view's style is (its picture a node inside):
/// inherited, as CSS's `image-rendering` is.
#[test]
fn a_kept_file_drawn_pixelated_takes_the_nearest_pixel() {
    let _decoded = decoded_kept();
    use zgx::image::ImageRendering;
    let mut png = Vec::new();
    image::RgbaImage::from_fn(4, 4, |x, y| match (x + y) % 2 {
        0 => image::Rgba([0, 0, 0, 255]),
        _ => image::Rgba([255, 255, 255, 255]),
    })
    .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
    .unwrap();
    let greys = |rendering: ImageRendering| {
        let picture = zgx_gpu::assets::decode_image_kept(Arc::from(png.clone())).unwrap();
        let mut scene = Scene::new(64., 64.);
        let sized = Style {
            width: Some(64.),
            height: Some(64.),
            ..Default::default()
        };
        let around = scene.append(
            scene.root(),
            NodeKind::Container(Layout::Overlay),
            sized.clone(),
        );
        scene.append(around, NodeKind::Image(picture), sized);
        scene.set_image_rendering(around, rendering);
        let mut gpu = GpuRenderer::new(64, 64).unwrap();
        let damage = scene.flush().damage;
        gpu.render(&scene, &damage).unwrap();
        for _ in 0..500 {
            if gpu.debug_cache_stats().image_textures == 1 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(4));
            if gpu.images_decoded() {
                gpu.render(&scene, &[Rect::new(0., 0., 64., 64.)]).unwrap();
            }
        }
        let pixels = gpu.readback().unwrap();
        (0..64)
            .map(|x| pixels[(8 * 64 + x) * 4])
            .filter(|v| (8..248).contains(v))
            .count()
    };
    let smooth = greys(ImageRendering::Auto);
    assert!(smooth > 8, "smooth blends ({smooth} greys)");
    let pixelated = greys(ImageRendering::Pixelated);
    assert_eq!(pixelated, 0, "pixelated is black or white");
}

/// A page of images, every other one pixelated, draws in as many draws as
/// the same page all smooth: each image samples its own texture in a draw
/// of its own either way, the pixelated ones with a sampler of their own.
#[test]
fn pixelated_images_draw_in_as_many_draws() {
    let _decoded = decoded_kept();
    use zgx::image::ImageRendering;
    let images: Vec<_> = (0..20u8)
        .map(|i| Arc::new(ImageData::new(4, 4, [i * 12, 90, 200 - i * 9, 255].repeat(16)).unwrap()))
        .collect();
    let draws = |mixed: bool| {
        let mut scene = Scene::new(500., 200.);
        scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
        for (i, image) in images.iter().enumerate() {
            let node = scene.append(
                scene.root(),
                NodeKind::Image(image.clone()),
                Style {
                    width: Some(40.),
                    height: Some(40.),
                    ..Default::default()
                },
            );
            scene.set_transform(
                node,
                Transform {
                    x: (i % 10) as f32 * 48.,
                    y: (i / 10) as f32 * 48.,
                },
            );
            if mixed && i % 2 == 0 {
                scene.set_image_rendering(node, ImageRendering::Pixelated);
            }
        }
        let mut gpu = GpuRenderer::new(500, 200).unwrap();
        let damage = scene.flush().damage;
        gpu.render(&scene, &damage).unwrap().draw_calls
    };
    let (smooth, mixed) = (draws(false), draws(true));
    assert_eq!(mixed, smooth, "draws: {smooth} smooth, {mixed} mixed");
}

/// The textures nodes show are counted as nodes go or change what they
/// show (`Scene::resource_changes`), and as they are drawn, not found by
/// walking the scene each frame something changed: one shared by two nodes
/// stays while either shows it; one replaced, taken off a box or off a node
/// made a box goes; one appended, or given to a box that showed none,
/// stays while shown and goes with its node, as before.
#[test]
fn textures_follow_the_nodes_showing_them() {
    let _decoded = decoded_kept();
    let whole = [Rect::new(0., 0., 200., 200.)];
    let small = |n: u8| Arc::new(ImageData::new(4, 4, vec![n; 64]).unwrap());
    let style = || Style {
        width: Some(20.),
        height: Some(20.),
        ..Default::default()
    };
    let backed = |image| {
        NodeKind::Quad(QuadStyle {
            decoration: Some(Arc::new(zgx::decoration::Decoration {
                background: Some(zgx::decoration::Background::Image {
                    image,
                    fit: Default::default(),
                }),
                ..Default::default()
            })),
            ..Default::default()
        })
    };
    let mut scene = Scene::new(200., 200.);
    let root = scene.root();
    let mut gpu = GpuRenderer::new(200, 200).unwrap();
    let shared = small(1);
    let a = scene.append(root, NodeKind::Image(small(2)), style());
    let b = scene.append(root, NodeKind::Image(shared.clone()), style());
    scene.append(root, NodeKind::Image(shared), style());
    let c = scene.append(root, NodeKind::Image(small(3)), style());
    let boxed = scene.append(root, backed(small(4)), style());
    let mut textures = |scene: &mut Scene| {
        scene.flush();
        gpu.render(scene, &whole).unwrap();
        // What no node shows goes (`trim`); the rest stay.
        gpu.trim();
        gpu.debug_cache_stats().image_textures
    };
    assert_eq!(textures(&mut scene), 4);
    scene.remove(b);
    assert_eq!(textures(&mut scene), 4, "a shared one shown still");
    scene.set_kind(a, NodeKind::Image(small(5)));
    assert_eq!(textures(&mut scene), 4, "one replaced");
    scene.set_kind(boxed, NodeKind::Quad(QuadStyle::default()));
    assert_eq!(textures(&mut scene), 3, "a background image taken");
    let column = scene.append(root, NodeKind::Container(Layout::Column), Style::default());
    scene.append(column, NodeKind::Image(small(6)), style());
    assert_eq!(textures(&mut scene), 4, "one appended");
    scene.remove(column);
    assert_eq!(textures(&mut scene), 3, "a subtree removed");
    // Frames the renderer never draws: what changed then is kept for it.
    scene.remove(c);
    for _ in 0..8 {
        scene.flush();
    }
    assert_eq!(textures(&mut scene), 2, "after frames undrawn");
    // A node showing an image made a box: its texture goes.
    scene.set_kind(a, NodeKind::Quad(QuadStyle::default()));
    assert_eq!(textures(&mut scene), 1, "an image node made a box");
    // A box that showed none given one: counted once drawn, it stays, and
    // goes with the box.
    scene.set_kind(boxed, backed(small(7)));
    assert_eq!(textures(&mut scene), 2, "a background image given");
    assert_eq!(textures(&mut scene), 2, "and kept");
    scene.remove(boxed);
    assert_eq!(textures(&mut scene), 1, "and gone with its box");
    // Appended, then shown another, a frame later: the first goes.
    let late = scene.append(root, NodeKind::Image(small(8)), style());
    assert_eq!(textures(&mut scene), 2, "one appended alone");
    scene.set_kind(late, NodeKind::Image(small(9)));
    assert_eq!(textures(&mut scene), 2, "then replaced");
}

/// A window at rest keeps the textures of pictures within a screen of it,
/// and gives back the rest (`GpuRenderer::trim_images`): a page of photos
/// scrolled through held a budget of them after it stopped. Those it keeps
/// draw with no upload; one scrolled back to uploads again and draws.
#[test]
fn at_rest_only_pictures_within_a_screen_keep_their_textures() {
    let _decoded = decoded_kept();
    fn small(i: u32) -> NodeKind {
        let pixels: Vec<u8> = (0..200 * 150)
            .flat_map(|p| [(p % 251) as u8, (i * 2) as u8, 90, 255])
            .collect();
        NodeKind::Image(Arc::new(ImageData::new(200, 150, pixels).unwrap()))
    }
    let mut scene = Scene::new(800., 600.);
    let column = scene.append(
        scene.root(),
        NodeKind::Container(Layout::Column),
        Style::default(),
    );
    for i in 0..60 {
        let style = Style {
            width: Some(200.),
            height: Some(150.),
            ..Default::default()
        };
        scene.append(column, small(i), style);
    }
    let mut gpu = GpuRenderer::new(800, 600).unwrap();
    let damage = scene.flush().damage;
    gpu.render(&scene, &damage).unwrap();
    // Down the page, a photo a frame: the 54 shown held, within the budget.
    for step in 1..=50 {
        let damage = scroll(&mut scene, column, step as f32 * 150.);
        gpu.render(&scene, &damage).unwrap();
    }
    assert_eq!(gpu.debug_cache_stats().image_textures, 54);
    // At rest, at photos 50 to 53: those within a screen (600 points) of
    // the window stay, 46 to 53 of those uploaded.
    let freed = gpu.trim_images(&scene, 600.);
    assert_eq!(gpu.debug_cache_stats().image_textures, 8);
    assert_eq!(freed, 46 * 200 * 150 * 4);
    // Those shown draw as they were.
    let whole = [Rect::new(0., 0., 800., 600.)];
    assert_eq!(gpu.render(&scene, &whole).unwrap().image_uploads, 0);
    // Within the margin: no upload either.
    let damage = scroll(&mut scene, column, 46. * 150.);
    assert_eq!(gpu.render(&scene, &damage).unwrap().image_uploads, 0);
    // Far back up: uploaded again, and drawn.
    let damage = scroll(&mut scene, column, 0.);
    assert!(gpu.render(&scene, &damage).unwrap().image_uploads >= 4);
    assert!(gpu.readback().unwrap()[(10 * 800 + 10) * 4 + 2] > 80);
    assert_eq!(gpu.take_issues(), Vec::<String>::new());
}
