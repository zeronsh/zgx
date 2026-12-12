//! 3D scenes (zgx-3d): a world of meshes, groups, lights, glTF models and
//! an environment, shown by a node of kind `ZGX_KIND_SCENE3D` (its
//! `ZGX_EXTRA_SCENE` the scene). As a Rust app's `zgx_3d::World`: objects
//! added and changed by id, each change drawn at the next frame, a still
//! scene drawing nothing. Models and environments are read off the main
//! thread and placed once read; a model's clip plays a pose a frame in Rust.
//!
//! Colours are sRGB, 0 to 1, as written (made linear here, as Luau's are);
//! rotations are degrees about X, then Y, then Z. Ids are numbers, 0 none.
use crate::{bytes, platform::TextFn};
use std::{
    any::Any,
    cell::{Cell, RefCell},
    collections::HashMap,
    ffi::c_void,
    rc::Rc,
    sync::{Mutex, PoisonError},
    thread::ThreadId,
};
use zgx_3d::{
    Camera, Clearcoat, Environment, Light, LightId, Map, MapPlacement, Material, Model, Object,
    ObjectId, Quat, Specular, Spot, Texture, ToneMapping, Transform, Transmission, Vec3, World,
    Wrap, srgb_to_linear,
};

/// A scene: its world, and the models placed in it. `ZGX_EXTRA_SCENE`
/// takes it: its first field is the world the view shows.
#[repr(C)]
pub struct Scene {
    world: World,
    /// Models placed, by the group holding each.
    models: RefCell<HashMap<u64, Rc<Placing>>>,
}

/// A model placed in a scene's group: placed once read, posed or played.
struct Placing {
    world: World,
    group: ObjectId,
    model: Rc<ModelCell>,
    fit: f32,
    placed: RefCell<Option<zgx_3d::Placed>>,
    /// The clip asked for (by name, or else its index), and when: playing
    /// round and round (`None`) or posed at seconds.
    clip: RefCell<Option<(Clip, Option<f32>)>>,
    /// One more each time what it plays changes: a play older than it stops.
    playing: Cell<u64>,
}

/// Its world as an object id.
fn id(bits: u64) -> Option<ObjectId> {
    ObjectId::from_bits(bits)
}
fn light_id(bits: u64) -> Option<LightId> {
    LightId::from_bits(bits)
}
/// An sRGB colour, 0 to 1, made linear.
fn linear([r, g, b]: [f32; 3]) -> [f32; 3] {
    [r, g, b].map(|c| srgb_to_linear(c.clamp(0., 1.)))
}
/// As [`linear`], or `default` (linear) for a colour unsaid (NaN).
fn linear_or(rgb: [f32; 3], default: [f32; 3]) -> [f32; 3] {
    if rgb[0].is_nan() {
        default
    } else {
        linear(rgb)
    }
}
/// `len` floats at `at` (none if null).
///
/// # Safety
/// `at` is null or holds `len`.
unsafe fn floats<'a>(at: *const f32, len: usize) -> &'a [f32] {
    if at.is_null() || len == 0 {
        &[]
    } else {
        // SAFETY: the caller's.
        unsafe { std::slice::from_raw_parts(at, len) }
    }
}
/// A linear colour back in sRGB, 0 to 1.
fn srgb(rgb: [f32; 3]) -> [f32; 3] {
    rgb.map(|c| {
        let c = c.clamp(0., 1.);
        if c <= 0.003_130_8 {
            c * 12.92
        } else {
            1.055 * c.powf(1. / 2.4) - 0.055
        }
    })
}

/// A new, empty scene: nothing in it, the camera at (0, 1.5, 5) looking at
/// the origin, 45° top to bottom.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_scene_new() -> *mut Scene {
    Box::into_raw(Box::new(Scene {
        world: World::new(),
        models: RefCell::default(),
    }))
}
/// Lets go of a scene: a view showing it keeps its world until it goes.
///
/// # Safety
/// `scene` came from [`zgx_scene_new`], released once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_release(scene: *mut Scene) {
    // SAFETY: the caller's.
    let scene = unsafe { Box::from_raw(scene) };
    for placing in scene.models.borrow().values() {
        placing.playing.set(placing.playing.get() + 1);
    }
}

/// The background behind it, `rgba` (`0xRRGGBBAA`, sRGB); `on` false: none,
/// the box's own showing through.
///
/// # Safety
/// `scene` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_background(scene: *const Scene, rgba: u32, on: bool) {
    // SAFETY: the caller's.
    let world = &unsafe { &*scene }.world;
    if !on {
        world.set_background_linear(None);
        return;
    }
    let channel = |shift: u32| ((rgba >> shift) & 0xff) as f32 / 255.;
    let [r, g, b] = linear([channel(24), channel(16), channel(8)]);
    world.set_background_linear(Some([r, g, b, 1.]));
}
/// Settings: the sun casts shadows; how light maps to the display (0
/// neutral, 1 ACES, 2 linear); exposure in stops; samples a pixel (4
/// smooths edges, 1 draws them hard).
///
/// # Safety
/// `scene` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_look(
    scene: *const Scene,
    shadows: bool,
    tone_mapping: u32,
    exposure: f32,
    samples: u32,
) {
    // SAFETY: the caller's.
    let world = &unsafe { &*scene }.world;
    world.set_shadows(shadows);
    world.set_tone_mapping(match tone_mapping {
        1 => ToneMapping::Aces,
        2 => ToneMapping::Linear,
        _ => ToneMapping::Neutral,
    });
    world.set_exposure(if exposure.is_finite() { exposure } else { 0. });
    world.set_samples(samples.max(1));
}
/// Exposure alone, in stops (a state's, followed).
///
/// # Safety
/// `scene` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_exposure(scene: *const Scene, stops: f32) {
    // SAFETY: the caller's.
    unsafe { &*scene }
        .world
        .set_exposure(if stops.is_finite() { stops } else { 0. });
}

/// A camera: where it is, what it looks at, its field of view (degrees top
/// to bottom; an orthographic one's: units), near and far.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawCamera {
    pub position: [f32; 3],
    pub target: [f32; 3],
    pub fov: f32,
    pub near: f32,
    pub far: f32,
    pub orthographic: bool,
}
/// Sets its camera (an orbiting view's takes over as it's dragged).
///
/// # Safety
/// `scene` is live; `camera` points to one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_set_camera(scene: *const Scene, camera: *const RawCamera) {
    // SAFETY: the caller's.
    let (world, c) = (&unsafe { &*scene }.world, unsafe { &*camera });
    world.set_camera(camera_of(c));
}
/// Its camera now, into `out`.
///
/// # Safety
/// `scene` is live; `out` points to room for one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_camera(scene: *const Scene, out: *mut RawCamera) {
    // SAFETY: the caller's.
    let c = unsafe { &*scene }.world.camera();
    // SAFETY: the caller's.
    unsafe { *out = raw_camera(&c) };
}
fn raw_camera(c: &Camera) -> RawCamera {
    RawCamera {
        position: c.position.to_array(),
        target: c.target.to_array(),
        fov: if c.orthographic {
            c.fov
        } else {
            c.fov.to_degrees()
        },
        near: c.near,
        far: c.far,
        orthographic: c.orthographic,
    }
}
fn camera_of(c: &RawCamera) -> Camera {
    Camera {
        position: c.position.into(),
        target: c.target.into(),
        fov: if c.orthographic {
            c.fov
        } else {
            c.fov.clamp(1., 170.).to_radians()
        },
        near: c.near,
        far: c.far,
        orthographic: c.orthographic,
    }
}
/// Camera `camera`'s view (the scene to its frame) and its projection for a
/// box `aspect` wide for 1 high, each 16 numbers column by column, as a
/// scene draws it (depth 0 near to 1 far).
///
/// # Safety
/// `camera` points to one; `view` and `projection` hold 16.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_camera_matrices(
    camera: *const RawCamera,
    aspect: f32,
    view: *mut [f32; 16],
    projection: *mut [f32; 16],
) {
    // SAFETY: the caller's.
    let camera = camera_of(unsafe { &*camera });
    let numbers = |m: zgx_3d::Mat4| std::array::from_fn(|i| m.columns[i / 4][i % 4]);
    // SAFETY: the caller's.
    unsafe {
        *view = numbers(camera.view());
        *projection = numbers(camera.projection(aspect));
    }
}

/// Where an object is in its parent's frame: its position, its rotation
/// (degrees about X, then Y, then Z; or, `use_quaternion`, `quaternion`: x,
/// y, z and w) and its scale.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawTransform {
    pub position: [f32; 3],
    pub rotation: [f32; 3],
    pub scale: [f32; 3],
    pub quaternion: [f32; 4],
    pub use_quaternion: bool,
}
fn transform_of(t: Option<&RawTransform>) -> Transform {
    let Some(t) = t else {
        return Transform::default();
    };
    let rotation = if t.use_quaternion {
        let [x, y, z, w] = t.quaternion;
        let length = (x * x + y * y + z * z + w * w).sqrt();
        if length.is_finite() && length > 1e-6 {
            Quat {
                x: x / length,
                y: y / length,
                z: z / length,
                w: w / length,
            }
        } else {
            Quat::IDENTITY
        }
    } else {
        let [x, y, z] = t.rotation.map(f32::to_radians);
        Quat::from_euler(x, y, z)
    };
    Transform {
        position: t.position.into(),
        rotation,
        scale: t.scale.into(),
    }
}
/// How a mesh takes light: its colour (NaN: a light grey) and opacity (sRGB,
/// 0 to 1), how
/// metallic and rough (0 to 1), the light it gives (sRGB), whether lit at
/// all, and whether its back faces draw.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawMaterial {
    pub color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    pub emissive: [f32; 3],
    pub unlit: bool,
    pub double_sided: bool,
}
fn material_of(m: Option<&RawMaterial>) -> Material {
    let Some(m) = m else {
        return Material::default();
    };
    let [r, g, b] = linear_or([m.color[0], m.color[1], m.color[2]], [0.8; 3]);
    Material {
        color: [r, g, b, m.color[3].clamp(0., 1.)],
        metallic: m.metallic.clamp(0., 1.),
        roughness: m.roughness.clamp(0., 1.),
        emissive: linear(m.emissive),
        unlit: m.unlit,
    }
}
/// A named shape: 0 a box (`size`), 1 a sphere (`radius`), 2 a plane
/// (`size` x and z), 3 a cylinder and 4 a cone (`radius`, `height`), 5 a
/// torus (`radius`, `tube`), each round one of `segments` (3 to 256).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawShape {
    pub kind: u32,
    pub size: [f32; 3],
    pub radius: f32,
    pub height: f32,
    pub tube: f32,
    pub segments: u32,
}

/// Adds a mesh of shape `shape` (or, null, a group: nothing drawn, placing
/// its children) to the scene, a child of `parent` (0: the world's), placed
/// by `transform` (null: at the origin); its id.
///
/// # Safety
/// `scene` is live; `shape`, `material` and `transform` are null or point
/// to one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_add(
    scene: *const Scene,
    shape: *const RawShape,
    material: *const RawMaterial,
    parent: u64,
    transform: *const RawTransform,
) -> u64 {
    // SAFETY: the caller's.
    let (scene, shape, material, transform) = unsafe {
        (
            &*scene,
            shape.as_ref(),
            material.as_ref(),
            transform.as_ref(),
        )
    };
    let geometry = shape.map(|s| {
        let segments = s.segments.clamp(3, 256);
        match s.kind {
            1 => zgx_3d::Geometry::sphere(s.radius, segments),
            2 => zgx_3d::Geometry::plane(s.size[0], s.size[2]),
            3 => zgx_3d::Geometry::cylinder(s.radius, s.height, segments),
            4 => zgx_3d::Geometry::cone(s.radius, s.height, segments),
            5 => zgx_3d::Geometry::torus(s.radius, s.tube, segments),
            _ => zgx_3d::Geometry::cuboid(s.size[0], s.size[1], s.size[2]),
        }
    });
    add(scene, geometry, material, parent, transform)
}
fn add(
    scene: &Scene,
    geometry: Option<zgx_3d::Geometry>,
    material: Option<&RawMaterial>,
    parent: u64,
    transform: Option<&RawTransform>,
) -> u64 {
    let object = Object {
        geometry,
        material: material_of(material),
        transform: transform_of(transform),
        visible: true,
        parent: id(parent),
    };
    let added = scene.world.add(object);
    if material.is_some_and(|m| m.double_sided) {
        scene.world.set_double_sided(added, true);
    }
    added.to_bits()
}

/// A mesh's own triangles, as flat lists: `positions` three a vertex;
/// `indices` three a triangle, counter-clockwise from its front, from 0
/// (none: each three vertices are one); `normals` three a vertex (none:
/// smoothed); `colors` three or four a vertex, sRGB 0 to 1 (its length
/// saying which); `face_normals` three and `face_colors` three or four a
/// triangle, each drawn flat; `uvs` two a vertex; `flat` each triangle drawn
/// flat on vertices of its own. Lent for the call. Of a mesh not drawn
/// flat: `second_uvs` two a vertex (a map's `uv_set` 1); a skin's `joints`
/// (places in its skin, `zgx_scene_set_skin`) and `weights`, four a vertex
/// each; `morph_targets` shapes to blend toward
/// (`zgx_scene_set_morph_weights`), `morph_positions` (and any
/// `morph_normals`) three a vertex a target, target by target.
#[repr(C)]
pub struct RawTriangles {
    pub positions: *const f32,
    pub positions_len: usize,
    pub indices: *const u32,
    pub indices_len: usize,
    pub normals: *const f32,
    pub normals_len: usize,
    pub colors: *const f32,
    pub colors_len: usize,
    pub face_normals: *const f32,
    pub face_normals_len: usize,
    pub face_colors: *const f32,
    pub face_colors_len: usize,
    pub uvs: *const f32,
    pub uvs_len: usize,
    pub flat: bool,
    pub second_uvs: *const f32,
    pub second_uvs_len: usize,
    pub joints: *const u16,
    pub joints_len: usize,
    pub weights: *const f32,
    pub weights_len: usize,
    pub morph_targets: usize,
    pub morph_positions: *const f32,
    pub morph_positions_len: usize,
    pub morph_normals: *const f32,
    pub morph_normals_len: usize,
}
/// `geometry` with `t`'s second coordinates, skin and morph targets.
fn dressed(geometry: zgx_3d::Geometry, t: &RawTriangles) -> Result<zgx_3d::Geometry, String> {
    let list = |at: *const f32, len: usize| -> &[f32] {
        if at.is_null() {
            &[]
        } else {
            // SAFETY: the caller's: as long as it says.
            unsafe { std::slice::from_raw_parts(at, len) }
        }
    };
    let wrong = |e: &str| format!("geometry: {e}");
    let fixed = |name: &str, list: &[f32], n: usize| {
        if list.len().is_multiple_of(n) {
            Ok(())
        } else {
            Err(format!(
                "geometry `{name}` has {} numbers, not {n} a vertex",
                list.len()
            ))
        }
    };
    let mut geometry = geometry;
    let uvs = list(t.second_uvs, t.second_uvs_len);
    if !uvs.is_empty() {
        fixed("second_uvs", uvs, 2)?;
        let uvs = uvs.as_chunks::<2>().0.to_vec();
        geometry = geometry.with_second_uvs(uvs).map_err(wrong)?;
    }
    let weights = list(t.weights, t.weights_len);
    let joints = if t.joints.is_null() {
        &[][..]
    } else {
        // SAFETY: the caller's: as long as it says.
        unsafe { std::slice::from_raw_parts(t.joints, t.joints_len) }
    };
    if !joints.is_empty() || !weights.is_empty() {
        fixed("weights", weights, 4)?;
        if !joints.len().is_multiple_of(4) {
            return Err(format!(
                "geometry `joints` has {} numbers, not 4 a vertex",
                joints.len()
            ));
        }
        let joints = joints.as_chunks::<4>().0.to_vec();
        let weights = weights.as_chunks::<4>().0.to_vec();
        geometry = geometry.with_skin(joints, weights).map_err(wrong)?;
    }
    if t.morph_targets > 0 {
        let (positions, normals) = (
            list(t.morph_positions, t.morph_positions_len),
            list(t.morph_normals, t.morph_normals_len),
        );
        let each = geometry.vertices().len() * 3;
        if positions.len() != each * t.morph_targets
            || !(normals.is_empty() || normals.len() == positions.len())
        {
            return Err(format!(
                "geometry `morph_positions` (and any `morph_normals`) has {} numbers: three a \
                 vertex for each of its {} targets",
                positions.len(),
                t.morph_targets
            ));
        }
        let three = |l: &[f32]| l.as_chunks::<3>().0.to_vec();
        let targets = (0..t.morph_targets)
            .map(|k| {
                let target = zgx_3d::MorphTarget::new(three(&positions[k * each..][..each]));
                if normals.is_empty() {
                    target
                } else {
                    target.with_normals(three(&normals[k * each..][..each]))
                }
            })
            .collect();
        geometry = geometry.with_morph_targets(targets).map_err(wrong)?;
    }
    Ok(geometry)
}

/// Adds a mesh of the app's own triangles, as [`zgx_scene_add`] adds a
/// shape: its id, or 0 with what was wrong told to `error` (lent for the
/// call), as a script's mistake is.
///
/// # Safety
/// `scene` is live; `triangles` points to one whose lists are as long as
/// it says; `material` and `transform` are null or point to one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_add_triangles(
    scene: *const Scene,
    triangles: *const RawTriangles,
    material: *const RawMaterial,
    parent: u64,
    transform: *const RawTransform,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> u64 {
    // SAFETY: the caller's.
    let (scene, t) = unsafe { (&*scene, &*triangles) };
    let list = |at: *const f32, len: usize| -> Option<&[f32]> {
        // SAFETY: the caller's: as long as it says.
        (!at.is_null()).then(|| unsafe { std::slice::from_raw_parts(at, len) })
    };
    let indices = (!t.indices.is_null())
        // SAFETY: the caller's: as long as it says.
        .then(|| unsafe { std::slice::from_raw_parts(t.indices, t.indices_len) }.to_vec());
    let made = zgx_script::native::triangles(
        zgx_script::native::Triangles {
            positions: list(t.positions, t.positions_len).unwrap_or(&[]),
            indices,
            normals: list(t.normals, t.normals_len),
            colors: list(t.colors, t.colors_len),
            face_normals: list(t.face_normals, t.face_normals_len),
            face_colors: list(t.face_colors, t.face_colors_len),
            uvs: list(t.uvs, t.uvs_len),
            flat: t.flat,
        },
        |_| Ok(()),
    )
    .and_then(|(geometry, _)| dressed(geometry, t));
    match made {
        // SAFETY: the caller's.
        Ok(geometry) => unsafe {
            add(
                scene,
                Some(geometry),
                material.as_ref(),
                parent,
                transform.as_ref(),
            )
        },
        Err(message) => {
            if let Some(error) = error {
                // SAFETY: the caller's: lent for the call.
                unsafe { error(data, user, message.as_ptr(), message.len()) };
            }
            0
        }
    }
}

/// Takes object `object` out of the scene: its children stay, drawing
/// nothing until given another parent ([`zgx_scene_set_parent`]).
///
/// # Safety
/// `scene` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_remove(scene: *const Scene, object: u64) {
    // SAFETY: the caller's.
    let scene = unsafe { &*scene };
    if let Some(object) = id(object) {
        if let Some(placing) = scene.models.borrow_mut().remove(&object.to_bits()) {
            placing.playing.set(placing.playing.get() + 1);
        }
        scene.world.remove(object);
    }
}
/// Places object `object` by `transform`.
///
/// # Safety
/// `scene` is live; `transform` points to one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_set_transform(
    scene: *const Scene,
    object: u64,
    transform: *const RawTransform,
) {
    // SAFETY: the caller's.
    let (scene, transform) = unsafe { (&*scene, transform.as_ref()) };
    if let Some(object) = id(object) {
        scene.world.set_transform(object, transform_of(transform));
    }
}
/// Gives mesh `object` `material` (its back faces drawing as it says).
///
/// # Safety
/// `scene` is live; `material` points to one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_set_material(
    scene: *const Scene,
    object: u64,
    material: *const RawMaterial,
) {
    // SAFETY: the caller's.
    let (scene, material) = unsafe { (&*scene, material.as_ref()) };
    if let Some(object) = id(object) {
        scene.world.set_material(object, material_of(material));
        scene
            .world
            .set_double_sided(object, material.is_some_and(|m| m.double_sided));
    }
}
/// Whether object `object` (and its children) draw.
///
/// # Safety
/// `scene` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_set_visible(scene: *const Scene, object: u64, visible: bool) {
    // SAFETY: the caller's.
    let scene = unsafe { &*scene };
    if let Some(object) = id(object) {
        scene.world.update(object, |o| o.visible = visible);
    }
}
/// Object `object` becomes a child of `parent` (0: the world's), placed in
/// its frame from now on.
///
/// # Safety
/// `scene` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_set_parent(scene: *const Scene, object: u64, parent: u64) {
    // SAFETY: the caller's.
    let scene = unsafe { &*scene };
    if let Some(object) = id(object) {
        scene.world.update(object, |o| o.parent = id(parent));
    }
}
/// Object `object`'s parent (0: the world, or no such object).
///
/// # Safety
/// `scene` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_parent(scene: *const Scene, object: u64) -> u64 {
    // SAFETY: the caller's.
    let scene = unsafe { &*scene };
    id(object)
        .and_then(|o| scene.world.object(o)?.parent)
        .map_or(0, ObjectId::to_bits)
}
/// Object `object`'s transform (its rotation as a quaternion) and material
/// (`double_sided` left false: it isn't read back) into `transform` and
/// `material`, and whether it shows; false, nothing written, if it's gone.
///
/// # Safety
/// `scene` is live; `transform`, `material` and `visible` each null or
/// point to room for one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_object(
    scene: *const Scene,
    object: u64,
    transform: *mut RawTransform,
    material: *mut RawMaterial,
    visible: *mut bool,
) -> bool {
    // SAFETY: the caller's.
    let scene = unsafe { &*scene };
    let Some(o) = id(object).and_then(|o| scene.world.object(o)) else {
        return false;
    };
    let (t, m) = (o.transform, o.material);
    let q = t.rotation;
    let [r, g, b] = srgb([m.color[0], m.color[1], m.color[2]]);
    // SAFETY: the caller's.
    unsafe {
        if let Some(out) = transform.as_mut() {
            *out = RawTransform {
                position: t.position.to_array(),
                rotation: [0.; 3],
                scale: t.scale.to_array(),
                quaternion: [q.x, q.y, q.z, q.w],
                use_quaternion: true,
            };
        }
        if let Some(out) = material.as_mut() {
            *out = RawMaterial {
                color: [r, g, b, m.color[3]],
                metallic: m.metallic,
                roughness: m.roughness,
                emissive: srgb(m.emissive),
                unlit: m.unlit,
                double_sided: false,
            };
        }
        if let Some(out) = visible.as_mut() {
            *out = o.visible;
        }
    }
    true
}
/// Object `object`'s matrix in the world (its ancestors' applied), its 16
/// numbers column by column into `out`; false if it's gone, hidden or under
/// a hidden one.
///
/// # Safety
/// `scene` is live; `out` holds 16.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_world_matrix(
    scene: *const Scene,
    object: u64,
    out: *mut [f32; 16],
) -> bool {
    // SAFETY: the caller's.
    let scene = unsafe { &*scene };
    let Some(matrix) = id(object).and_then(|o| scene.world.world_matrix(o)) else {
        return false;
    };
    // SAFETY: the caller's.
    unsafe { *out = std::array::from_fn(|i| matrix.columns[i / 4][i % 4]) };
    true
}
/// Mesh `object`'s skin: `len` joints (objects whose places bend it), each
/// with its inverse bind matrix (16 numbers, column by column); 0: none.
/// False (nothing changed) past 256 joints.
///
/// # Safety
/// `scene` is live; `joints` and `inverse_binds` hold `len`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_set_skin(
    scene: *const Scene,
    object: u64,
    joints: *const u64,
    inverse_binds: *const [f32; 16],
    len: usize,
) -> bool {
    // SAFETY: the caller's.
    let scene = unsafe { &*scene };
    let Some(object) = id(object) else {
        return false;
    };
    if len == 0 {
        scene.world.set_skin(object, None);
        return true;
    }
    // SAFETY: the caller's: `len` each.
    let (joints, binds) = unsafe {
        (
            std::slice::from_raw_parts(joints, len),
            std::slice::from_raw_parts(inverse_binds, len),
        )
    };
    let Some(joints) = joints.iter().map(|&j| id(j)).collect::<Option<Vec<_>>>() else {
        return false;
    };
    let binds = binds
        .iter()
        .map(|m| zgx_3d::Mat4 {
            columns: std::array::from_fn(|c| std::array::from_fn(|r| m[c * 4 + r])),
        })
        .collect();
    match zgx_3d::Skin::new(joints, binds) {
        Ok(skin) => {
            scene.world.set_skin(object, Some(skin));
            true
        }
        Err(_) => false,
    }
}
/// Its back faces draw too, or not: an open shell, a cut-away.
///
/// # Safety
/// `scene` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_set_double_sided(scene: *const Scene, object: u64, on: bool) {
    // SAFETY: the caller's.
    let scene = unsafe { &*scene };
    if let Some(object) = id(object) {
        scene.world.set_double_sided(object, on);
    }
}
/// Pixels whose alpha is under `cutoff` aren't drawn (a leaf's cut-out);
/// below 0: blended as its opacity says.
///
/// # Safety
/// `scene` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_set_alpha_cutoff(scene: *const Scene, object: u64, cutoff: f32) {
    // SAFETY: the caller's.
    let scene = unsafe { &*scene };
    if let Some(object) = id(object) {
        scene
            .world
            .set_alpha_cutoff(object, (cutoff >= 0.).then_some(cutoff));
    }
}
/// Its morph targets' weights, in order (a model's mesh).
///
/// # Safety
/// `scene` is live; `weights` holds `len`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_set_morph_weights(
    scene: *const Scene,
    object: u64,
    weights: *const f32,
    len: usize,
) {
    // SAFETY: the caller's.
    let scene = unsafe { &*scene };
    let weights = if weights.is_null() {
        &[][..]
    } else {
        // SAFETY: the caller's.
        unsafe { std::slice::from_raw_parts(weights, len) }
    };
    if let Some(object) = id(object) {
        scene.world.set_morph_weights(object, weights);
    }
}

/// Glass, water, thin plastic: how much light passes through (0 to 1), its
/// index of refraction, and its volume (thickness in units, 0 thin; the
/// colour, sRGB, light takes on over `distance` units inside it).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawTransmission {
    pub factor: f32,
    pub ior: f32,
    pub thickness: f32,
    pub color: [f32; 3],
    pub distance: f32,
}
/// How light passes through mesh `object` (null: none).
///
/// # Safety
/// `scene` is live; `t` is null or points to one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_set_transmission(
    scene: *const Scene,
    object: u64,
    t: *const RawTransmission,
) {
    // SAFETY: the caller's.
    let (scene, t) = unsafe { (&*scene, t.as_ref()) };
    if let Some(object) = id(object) {
        let t = t.map(|t| {
            Transmission::new(t.factor)
                .ior(t.ior)
                .volume(t.thickness, linear(t.color), t.distance)
        });
        scene.world.set_transmission(object, t);
    }
}
/// A clear coat over mesh `object` (lacquer, car paint): how much, and how
/// rough; `factor` below 0: none.
///
/// # Safety
/// `scene` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_set_clearcoat(
    scene: *const Scene,
    object: u64,
    factor: f32,
    roughness: f32,
) {
    // SAFETY: the caller's.
    let scene = unsafe { &*scene };
    if let Some(object) = id(object) {
        let coat = (factor >= 0.).then(|| Clearcoat::new(factor).roughness(roughness));
        scene.world.set_clearcoat(object, coat);
    }
}
/// How much mesh `object`'s dielectric reflects: a factor, a colour (sRGB)
/// and an index of refraction; `factor` below 0: as glTF's default.
///
/// # Safety
/// `scene` is live; `color` holds three.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_set_specular(
    scene: *const Scene,
    object: u64,
    factor: f32,
    color: *const [f32; 3],
    ior: f32,
) {
    // SAFETY: the caller's.
    let (scene, color) = unsafe { (&*scene, *color) };
    if let Some(object) = id(object) {
        let specular = (factor >= 0.).then(|| Specular::new(factor).color(linear(color)).ior(ior));
        scene.world.set_specular(object, specular);
    }
}
/// How light passes through mesh `object`, into `out`; false (nothing
/// written) for none. Its colour is sRGB; its distance 0 for none.
///
/// # Safety
/// `scene` is live; `out` points to room for one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_transmission(
    scene: *const Scene,
    object: u64,
    out: *mut RawTransmission,
) -> bool {
    // SAFETY: the caller's.
    let scene = unsafe { &*scene };
    let Some(t) = id(object).and_then(|o| scene.world.transmission(o)) else {
        return false;
    };
    let (factor, ior, thickness, color, distance) = t.values();
    // SAFETY: the caller's.
    unsafe {
        *out = RawTransmission {
            factor,
            ior,
            thickness,
            color: srgb(color),
            distance: if distance.is_finite() { distance } else { 0. },
        }
    };
    true
}
/// Mesh `object`'s clear coat, its factor and roughness into `out`; false
/// (nothing written) for none.
///
/// # Safety
/// `scene` is live; `out` holds two.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_clearcoat(
    scene: *const Scene,
    object: u64,
    out: *mut [f32; 2],
) -> bool {
    // SAFETY: the caller's.
    let scene = unsafe { &*scene };
    let Some(coat) = id(object).and_then(|o| scene.world.clearcoat(o)) else {
        return false;
    };
    let (factor, roughness) = coat.values();
    // SAFETY: the caller's.
    unsafe { *out = [factor, roughness] };
    true
}
/// Mesh `object`'s specular, its factor, colour (sRGB) and index of
/// refraction into `out`; false (nothing written) for glTF's default.
///
/// # Safety
/// `scene` is live; `out` holds five.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_specular(
    scene: *const Scene,
    object: u64,
    out: *mut [f32; 5],
) -> bool {
    // SAFETY: the caller's.
    let scene = unsafe { &*scene };
    let Some(specular) = id(object).and_then(|o| scene.world.specular(o)) else {
        return false;
    };
    let (factor, color, ior) = specular.values();
    let [r, g, b] = srgb(color);
    // SAFETY: the caller's.
    unsafe { *out = [factor, r, g, b, ior] };
    true
}

/// An image to draw on meshes: PNG or JPEG bytes decoded (lent for the
/// call); null, with why told to `error`, if they aren't one.
///
/// # Safety
/// `bytes` holds `len`; `error` is null or a function of this type.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_texture_decode(
    at: *const u8,
    len: usize,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *mut Texture {
    // SAFETY: the caller's.
    match Texture::decode(unsafe { bytes(at, len) }) {
        Ok(texture) => Box::into_raw(Box::new(texture)),
        Err(message) => {
            if let Some(error) = error {
                // SAFETY: the caller's: lent for the call.
                unsafe { error(data, user, message.as_ptr(), message.len()) };
            }
            std::ptr::null_mut()
        }
    }
}
/// Lets go of a texture: a mesh drawing it keeps it.
///
/// # Safety
/// `texture` came from [`zgx_texture_decode`], released once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_texture_release(texture: *mut Texture) {
    // SAFETY: the caller's.
    drop(unsafe { Box::from_raw(texture) });
}
/// Its width and height in pixels, into `out`.
///
/// # Safety
/// `texture` is live; `out` holds two.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_texture_size(texture: *const Texture, out: *mut [u32; 2]) {
    // SAFETY: the caller's.
    let texture = unsafe { &*texture };
    // SAFETY: the caller's.
    unsafe { *out = [texture.width(), texture.height()] };
}
/// An image to draw on meshes from `width` by `height` pixels, four bytes
/// each (sRGB red, green, blue and alpha, rows top to bottom; copied); null,
/// with why told to `error`, if there aren't that many.
///
/// # Safety
/// `pixels` holds `len`; `error` is null or a function of this type.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_texture_from_pixels(
    width: u32,
    height: u32,
    pixels: *const u8,
    len: usize,
    error: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> *mut Texture {
    // SAFETY: the caller's.
    let pixels = unsafe { bytes(pixels, len) }.to_vec();
    match Texture::from_rgba8(width, height, pixels) {
        Ok(texture) => Box::into_raw(Box::new(texture)),
        Err(message) => {
            if let Some(error) = error {
                // SAFETY: the caller's: lent for the call.
                unsafe { error(data, user, message.as_ptr(), message.len()) };
            }
            std::ptr::null_mut()
        }
    }
}
/// Where a texture lies on a mesh: offset, rotation (radians), scale, the
/// set of coordinates (0 or 1), and how it wraps across and down (0
/// repeat, 1 clamp, 2 mirror).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawPlacement {
    pub offset: [f32; 2],
    pub rotation: f32,
    pub scale: [f32; 2],
    pub uv_set: u32,
    pub wrap: [u32; 2],
}
/// Draws `texture` (null: none) as mesh `object`'s map `map`: 0 base
/// colour, 1 metal and roughness, 2 normal, 3 emission, 4 occlusion, 5
/// transmission, 6 thickness, 7 clear coat, 8 its roughness, 9 its normal;
/// placed by `placement` (null: as it is).
///
/// # Safety
/// `scene` is live; `texture` is null or live; `placement` is null or
/// points to one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_set_map(
    scene: *const Scene,
    object: u64,
    map: u32,
    texture: *const Texture,
    placement: *const RawPlacement,
) {
    // SAFETY: the caller's.
    let (scene, texture, placement) = unsafe { (&*scene, texture.as_ref(), placement.as_ref()) };
    let map = map_of(map);
    let Some(object) = id(object) else {
        return;
    };
    scene.world.set_map(object, map, texture.cloned());
    if let Some(p) = placement {
        let wrap = |w: u32| match w {
            1 => Wrap::Clamp,
            2 => Wrap::Mirror,
            _ => Wrap::Repeat,
        };
        let placement = MapPlacement::new()
            .offset(p.offset[0], p.offset[1])
            .rotated(p.rotation)
            .scaled(p.scale[0], p.scale[1])
            .uv_set(p.uv_set.min(1) as u8)
            .wrap(wrap(p.wrap[0]), wrap(p.wrap[1]));
        scene.world.set_map_placement(object, map, Some(placement));
    }
}
fn map_of(map: u32) -> Map {
    match map {
        1 => Map::MetalRoughness,
        2 => Map::Normal,
        3 => Map::Emission,
        4 => Map::Occlusion,
        5 => Map::Transmission,
        6 => Map::Thickness,
        7 => Map::Clearcoat,
        8 => Map::ClearcoatRoughness,
        9 => Map::ClearcoatNormal,
        _ => Map::BaseColour,
    }
}
/// The texture mesh `object` draws as map `map` (numbered as
/// [`zgx_scene_set_map`]'s), a texture of the caller's to release; null for
/// none. Where it lies into `placement` (as it is if it wasn't placed).
///
/// # Safety
/// `scene` is live; `placement` is null or points to room for one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_map(
    scene: *const Scene,
    object: u64,
    map: u32,
    placement: *mut RawPlacement,
) -> *mut Texture {
    // SAFETY: the caller's.
    let scene = unsafe { &*scene };
    let (Some(object), map) = (id(object), map_of(map)) else {
        return std::ptr::null_mut();
    };
    let Some(texture) = scene.world.map(object, map) else {
        return std::ptr::null_mut();
    };
    let p = scene.world.map_placement(object, map).unwrap_or_default();
    let (offset, rotation, scale, uv_set, wrap) = p.values();
    let wrap = wrap.map(|w| match w {
        Wrap::Clamp => 1,
        Wrap::Mirror => 2,
        _ => 0,
    });
    // SAFETY: the caller's.
    if let Some(out) = unsafe { placement.as_mut() } {
        *out = RawPlacement {
            offset,
            rotation,
            scale,
            uv_set: u32::from(uv_set),
            wrap,
        };
    }
    Box::into_raw(Box::new(texture))
}

/// A light: 0 directional (sunlight going `direction`), 1 point (a bulb at
/// `position` reaching `range`), 2 hemisphere (`color` from above,
/// `ground` from below); colours sRGB (NaN: white, a hemisphere's a pale sky
/// over brown earth), `intensity` 1 ordinary (3 bright daylight).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct RawLight {
    pub kind: u32,
    pub color: [f32; 3],
    pub ground: [f32; 3],
    pub intensity: f32,
    pub direction: [f32; 3],
    pub position: [f32; 3],
    pub range: f32,
}
fn light_of(l: &RawLight) -> Light {
    match l.kind {
        1 => Light::Point {
            position: l.position.into(),
            color: linear_or(l.color, [1.; 3]),
            intensity: l.intensity,
            range: l.range,
        },
        2 => Light::Hemisphere {
            sky: linear_or(l.color, [0.6, 0.7, 0.85]),
            ground: linear_or(l.ground, [0.2, 0.18, 0.15]),
            intensity: l.intensity,
        },
        _ => Light::Directional {
            direction: l.direction.into(),
            color: linear_or(l.color, [1.; 3]),
            intensity: l.intensity,
        },
    }
}
/// Adds a light (placed in the world's frame); its id.
///
/// # Safety
/// `scene` is live; `light` points to one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_add_light(scene: *const Scene, light: *const RawLight) -> u64 {
    // SAFETY: the caller's.
    let (scene, light) = unsafe { (&*scene, &*light) };
    scene.world.add_light(light_of(light)).to_bits()
}
/// Changes light `id` to `light`.
///
/// # Safety
/// `scene` is live; `light` points to one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_set_light(scene: *const Scene, id: u64, light: *const RawLight) {
    // SAFETY: the caller's.
    let (scene, light) = unsafe { (&*scene, &*light) };
    if let Some(id) = light_id(id) {
        scene.world.set_light(id, light_of(light));
    }
}
/// Takes light `id` out.
///
/// # Safety
/// `scene` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_remove_light(scene: *const Scene, id: u64) {
    // SAFETY: the caller's.
    let scene = unsafe { &*scene };
    if let Some(id) = light_id(id) {
        scene.world.remove_light(id);
    }
}
/// Light `id` follows object `parent` (0: placed in the world's frame).
///
/// # Safety
/// `scene` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_set_light_parent(scene: *const Scene, light: u64, parent: u64) {
    // SAFETY: the caller's.
    let scene = unsafe { &*scene };
    if let Some(light) = light_id(light) {
        scene.world.set_light_parent(light, id(parent));
    }
}
/// A point light made a spot, shining `direction` in a cone: full within
/// `inner` radians, none past `outer`; `outer` 0 or below: a point again.
///
/// # Safety
/// `scene` is live; `direction` holds three.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_set_spot(
    scene: *const Scene,
    light: u64,
    direction: *const [f32; 3],
    inner: f32,
    outer: f32,
) {
    // SAFETY: the caller's.
    let (scene, direction) = unsafe { (&*scene, *direction) };
    if let Some(light) = light_id(light) {
        let spot = (outer > 0.).then(|| Spot::new(direction, inner, outer));
        scene.world.set_spot(light, spot);
    }
}

/// What the pointer at `x`, `y` (points from the view's top left, in a view
/// `width` by `height`) is over: the nearest object there, where on it in
/// the world, and how far from the camera; false over nothing.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RawHit {
    pub object: u64,
    pub point: [f32; 3],
    pub distance: f32,
}
/// # Safety
/// `scene` is live; `out` points to room for one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_pick(
    scene: *const Scene,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    out: *mut RawHit,
) -> bool {
    // SAFETY: the caller's.
    let scene = unsafe { &*scene };
    match scene.world.pick((x, y), (width, height)) {
        Some(hit) => {
            // SAFETY: the caller's.
            unsafe {
                *out = RawHit {
                    object: hit.object.to_bits(),
                    point: hit.point.to_array(),
                    distance: hit.distance,
                }
            };
            true
        }
        None => false,
    }
}

// Off the main thread: models and environments read there, delivered to
// the thread that asked at its loop's next turn.

/// What a piece of work's result is given to, on the thread that asked.
type Delivery = Box<dyn FnOnce(Box<dyn Any + Send>)>;
/// Made on a worker, waiting for the thread that asked: its number, and
/// what came.
type Made = (ThreadId, u64, Box<dyn Any + Send>);
static MADE: Mutex<Vec<Made>> = Mutex::new(Vec::new());
static NEXT_WORK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
thread_local! {
    /// What each piece of work is delivered to, by number.
    static WAITING: RefCell<HashMap<u64, Delivery>> =
        RefCell::default();
}
/// `work` on a thread of its own, what it makes given to `then` here.
fn off_thread<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
    then: impl FnOnce(T) + 'static,
) {
    let number = NEXT_WORK.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    WAITING.with_borrow_mut(|w| {
        w.insert(
            number,
            Box::new(move |made: Box<dyn Any + Send>| {
                if let Ok(made) = made.downcast::<T>() {
                    then(*made);
                }
            }),
        )
    });
    let thread = std::thread::current().id();
    let make = move || {
        let made: Box<dyn Any + Send> = Box::new(work());
        MADE.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((thread, number, made));
    };
    #[cfg(not(target_arch = "wasm32"))]
    let _ = std::thread::Builder::new()
        .name("zgx-c scenes".into())
        .spawn(move || {
            make();
            // SAFETY: a function with no words.
            unsafe {
                crate::post::zgx_post(
                    Some(delivered),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    None,
                )
            };
        });
    // In a page, which has no threads: made at its next turn, as
    // `ui.background`'s work is.
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::{JsCast, closure::Closure};
        let run = Closure::once_into_js(move || {
            make();
            // SAFETY: a function with no words.
            unsafe { delivered(std::ptr::null_mut(), std::ptr::null_mut()) };
        });
        if let Some(window) = web_sys::window() {
            let _ = window.set_timeout_with_callback(run.unchecked_ref());
        }
    }
}
unsafe extern "C" fn delivered(_: *mut c_void, _: *mut c_void) {
    deliver();
}
/// Delivers the models and environments read for this thread since last
/// asked. An app's are delivered on their own, at its loop's next turn; a
/// headless interface's (a test's) as it calls this.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_scene_update() {
    deliver();
}
fn deliver() {
    let me = std::thread::current().id();
    let mine: Vec<Made> = {
        let mut made = MADE.lock().unwrap_or_else(PoisonError::into_inner);
        if made.is_empty() {
            return;
        }
        let (mine, others) = std::mem::take(&mut *made)
            .into_iter()
            .partition(|(thread, _, _)| *thread == me);
        *made = others;
        mine
    };
    for (_, number, made) in mine {
        if let Some(then) = WAITING.with_borrow_mut(|w| w.remove(&number)) {
            then(made);
        }
    }
}
/// A file's bytes, or why not: in a page, one of the app's files.
fn read(path: &std::path::Path) -> Result<Vec<u8>, String> {
    #[cfg(target_arch = "wasm32")]
    return crate::page::file(path);
    #[cfg(not(target_arch = "wasm32"))]
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The light all around a scene: the built-in studio, or a Radiance `.hdr`
/// file's, made off the main thread.
pub struct EnvironmentCell {
    made: RefCell<Option<Environment>>,
    error: RefCell<Option<String>>,
    /// Scenes it's set on before it was made, by address: each world with
    /// its intensity and rotation.
    waiting: RefCell<HashMap<usize, (World, f32, f32)>>,
}
fn environment_made(made: Result<Environment, String>) -> impl FnOnce(&Rc<EnvironmentCell>) {
    move |cell| match made {
        Ok(environment) => {
            for (world, intensity, degrees) in cell.waiting.take().into_values() {
                world.set_environment(Some(
                    environment
                        .clone()
                        .intensity(intensity)
                        .rotated(degrees.to_radians()),
                ));
            }
            *cell.made.borrow_mut() = Some(environment);
        }
        Err(error) => *cell.error.borrow_mut() = Some(error),
    }
}
fn environment(work: impl FnOnce() -> Result<Environment, String> + Send + 'static) -> *mut c_void {
    let cell = Rc::new(EnvironmentCell {
        made: RefCell::default(),
        error: RefCell::default(),
        waiting: RefCell::default(),
    });
    let weak = Rc::downgrade(&cell);
    off_thread(work, move |made| {
        if let Some(cell) = weak.upgrade() {
            environment_made(made)(&cell);
        }
    });
    Rc::into_raw(cell).cast_mut().cast()
}
/// The studio: a soft grey room with a softbox above and in front, a strip
/// light behind and a fill panel.
#[unsafe(no_mangle)]
pub extern "C" fn zgx_environment_studio() -> *mut c_void {
    environment(|| Ok(Environment::studio()))
}
/// A Radiance `.hdr` file's (equirectangular), read and prefiltered off the
/// main thread.
///
/// # Safety
/// `path` holds `len` bytes of UTF-8, lent for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_environment_load(path: *const u8, len: usize) -> *mut c_void {
    // SAFETY: the caller's.
    let path =
        std::path::PathBuf::from(String::from_utf8_lossy(unsafe { bytes(path, len) }).into_owned());
    environment(move || {
        let bytes = read(&path)?;
        Environment::decode_hdr(&bytes).map_err(|e| format!("{}: {e}", path.display()))
    })
}
/// A Radiance `.hdr` file's bytes (copied), decoded and prefiltered off the
/// main thread.
///
/// # Safety
/// `bytes` holds `len`, lent for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_environment_from_hdr(at: *const u8, len: usize) -> *mut c_void {
    // SAFETY: the caller's.
    let bytes = unsafe { bytes(at, len) }.to_vec();
    environment(move || Environment::decode_hdr(&bytes).map_err(str::to_owned))
}
/// An equirectangular panorama `width` by `height`, three linear floats a
/// pixel (red, green, blue, rows top to bottom; copied), prefiltered off the
/// main thread.
///
/// # Safety
/// `rgb` holds `len`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_environment_from_equirect(
    width: u32,
    height: u32,
    rgb: *const f32,
    len: usize,
) -> *mut c_void {
    // SAFETY: the caller's.
    let rgb = unsafe { floats(rgb, len) }.to_vec();
    environment(move || Environment::from_equirect(width, height, &rgb).map_err(str::to_owned))
}
/// A cube's six faces (+x, −x, +y, −y, +z, −z), each `side` square, three
/// linear floats a pixel; `len` floats a face (copied), prefiltered off the
/// main thread.
///
/// # Safety
/// `faces` holds six pointers, each to `len` floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_environment_from_cube(
    side: u32,
    faces: *const *const f32,
    len: usize,
) -> *mut c_void {
    // SAFETY: the caller's.
    let faces: [Vec<f32>; 6] =
        std::array::from_fn(|i| unsafe { floats(*faces.add(i), len) }.to_vec());
    environment(move || {
        Environment::from_cube(side, std::array::from_fn(|i| faces[i].as_slice()))
            .map_err(str::to_owned)
    })
}
/// # Safety
/// `env` came from `zgx_environment_*`, live.
unsafe fn env<'a>(env: *const c_void) -> &'a EnvironmentCell {
    // SAFETY: the caller's.
    unsafe { &*env.cast::<EnvironmentCell>() }
}
/// Whether it's made.
///
/// # Safety
/// `env` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_environment_ready(e: *const c_void) -> bool {
    // SAFETY: the caller's.
    unsafe { env(e) }.made.borrow().is_some()
}
/// Why it couldn't be made, told to `f` (lent for the call); false if it
/// could (or isn't yet).
///
/// # Safety
/// `env` is live; `f` a function of this type.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_environment_error(
    e: *const c_void,
    f: TextFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let error = unsafe { env(e) }.error.borrow();
    match &*error {
        Some(message) => {
            // SAFETY: the caller's: lent for the call.
            unsafe { f(data, user, message.as_ptr(), message.len()) };
            true
        }
        None => false,
    }
}
/// Lets go of it: scenes it lights keep it.
///
/// # Safety
/// `env` came from `zgx_environment_*`, released once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_environment_release(e: *mut c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Rc::from_raw(e.cast_const().cast::<EnvironmentCell>()) });
}
/// Lights the scene with `env` (null: none, its hemisphere lights then
/// lighting it), `intensity` times as bright, turned `degrees` about the
/// vertical; set as it's made, if it isn't yet.
///
/// # Safety
/// `scene` is live; `env` null or live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_set_environment(
    scene: *const Scene,
    e: *const c_void,
    intensity: f32,
    degrees: f32,
) {
    // SAFETY: the caller's.
    let world = &unsafe { &*scene }.world;
    if e.is_null() {
        world.set_environment(None);
        return;
    }
    // SAFETY: the caller's.
    let cell = unsafe { env(e) };
    match &*cell.made.borrow() {
        Some(environment) => world.set_environment(Some(
            environment
                .clone()
                .intensity(intensity)
                .rotated(degrees.to_radians()),
        )),
        None => {
            cell.waiting
                .borrow_mut()
                .insert(scene as usize, (world.clone(), intensity, degrees));
        }
    }
}

/// A glTF 2.0 model: read off the main thread, then placed in scenes.
pub struct ModelCell {
    model: RefCell<Option<Model>>,
    error: RefCell<Option<String>>,
    /// Placings waiting for it.
    waiting: RefCell<Vec<std::rc::Weak<Placing>>>,
}
/// A model from a `.glb` file, or a `.gltf` and the files beside it (its
/// buffers from its own directory or below), read off the main thread.
///
/// # Safety
/// `path` holds `len` bytes of UTF-8, lent for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_model_load(path: *const u8, len: usize) -> *mut c_void {
    // SAFETY: the caller's.
    let path =
        std::path::PathBuf::from(String::from_utf8_lossy(unsafe { bytes(path, len) }).into_owned());
    let cell = Rc::new(ModelCell {
        model: RefCell::default(),
        error: RefCell::default(),
        waiting: RefCell::default(),
    });
    let weak = Rc::downgrade(&cell);
    off_thread(
        move || {
            let bytes = read(&path)?;
            let folder = path
                .parent()
                .unwrap_or(std::path::Path::new("."))
                .to_path_buf();
            Model::from_bytes_with(&bytes, |uri| {
                let beside = folder.join(uri);
                // Its buffers from its own directory or below, no further
                // (in a page, among the app's files, named so).
                #[cfg(target_arch = "wasm32")]
                let within = std::path::Path::new(uri)
                    .components()
                    .all(|c| matches!(c, std::path::Component::Normal(_)));
                #[cfg(not(target_arch = "wasm32"))]
                let within = beside
                    .canonicalize()
                    .ok()
                    .zip(folder.canonicalize().ok())
                    .is_some_and(|(b, f)| b.starts_with(f));
                within.then(|| read(&beside).ok()).flatten()
            })
            .map_err(|e| format!("{}: {e}", path.display()))
        },
        move |made| {
            if let Some(cell) = weak.upgrade() {
                model_made(&cell, made);
            }
        },
    );
    Rc::into_raw(cell).cast_mut().cast()
}
/// A model from a `.glb` file's bytes (or a `.gltf`'s with its buffers
/// inline), read now; with why not told to `error`, it's one that failed.
///
/// # Safety
/// `bytes` holds `len`, lent for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_model_from_bytes(at: *const u8, len: usize) -> *mut c_void {
    let cell = Rc::new(ModelCell {
        model: RefCell::default(),
        error: RefCell::default(),
        waiting: RefCell::default(),
    });
    // SAFETY: the caller's.
    let made = Model::from_bytes(unsafe { bytes(at, len) }).map_err(|e| e.to_string());
    model_made(&cell, made);
    Rc::into_raw(cell).cast_mut().cast()
}
fn model_made(cell: &Rc<ModelCell>, made: Result<Model, String>) {
    match made {
        Ok(model) => {
            *cell.model.borrow_mut() = Some(model);
            for placing in cell.waiting.take() {
                if let Some(placing) = placing.upgrade() {
                    placing.place();
                }
            }
        }
        Err(error) => *cell.error.borrow_mut() = Some(error),
    }
}
/// # Safety
/// `model` came from `zgx_model_*`, live.
unsafe fn model<'a>(model: *const c_void) -> &'a ModelCell {
    // SAFETY: the caller's.
    unsafe { &*model.cast::<ModelCell>() }
}
/// Whether it's read.
///
/// # Safety
/// `model` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_model_ready(m: *const c_void) -> bool {
    // SAFETY: the caller's.
    unsafe { model(m) }.model.borrow().is_some()
}
/// Why it couldn't be read, told to `f` (lent for the call); false if it
/// could (or isn't yet).
///
/// # Safety
/// `model` is live; `f` a function of this type.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_model_error(
    m: *const c_void,
    f: TextFn,
    data: *mut c_void,
    user: *mut c_void,
) -> bool {
    // SAFETY: the caller's.
    let error = unsafe { model(m) }.error.borrow();
    match &*error {
        Some(message) => {
            // SAFETY: the caller's: lent for the call.
            unsafe { f(data, user, message.as_ptr(), message.len()) };
            true
        }
        None => false,
    }
}
/// Lets go of it: scenes it's placed in keep it.
///
/// # Safety
/// `model` came from `zgx_model_*`, released once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_model_release(m: *mut c_void) {
    // SAFETY: the caller's.
    drop(unsafe { Rc::from_raw(m.cast_const().cast::<ModelCell>()) });
}
/// How many clips (animations) it has; -1 until it's read.
///
/// # Safety
/// `model` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_model_clips(m: *const c_void) -> i64 {
    // SAFETY: the caller's.
    unsafe { model(m) }
        .model
        .borrow()
        .as_ref()
        .map_or(-1, |m| m.clips().len() as i64)
}
/// Its box as the file has it, its lowest corner then its highest into
/// `out`; false (nothing written) until it's read, or with nothing in it.
///
/// # Safety
/// `model` is live; `out` holds six.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_model_bounds(m: *const c_void, out: *mut [f32; 6]) -> bool {
    // SAFETY: the caller's.
    let read = unsafe { model(m) }.model.borrow();
    let Some((low, high)) = read.as_ref().and_then(Model::bounds) else {
        return false;
    };
    let ([a, b, c], [d, e, f]) = (low.to_array(), high.to_array());
    // SAFETY: the caller's.
    unsafe { *out = [a, b, c, d, e, f] };
    true
}
/// Clip `index`'s name, told to `f` (lent for the call), and its length in
/// seconds; -1 for no such clip (or none read yet).
///
/// # Safety
/// `model` is live; `f` null or a function of this type.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_model_clip(
    m: *const c_void,
    index: usize,
    f: Option<TextFn>,
    data: *mut c_void,
    user: *mut c_void,
) -> f32 {
    // SAFETY: the caller's.
    let read = unsafe { model(m) }.model.borrow();
    let Some(clip) = read.as_ref().and_then(|m| m.clips().get(index)) else {
        return -1.;
    };
    if let Some(f) = f {
        let name = clip.name().unwrap_or("");
        // SAFETY: the caller's: lent for the call.
        unsafe { f(data, user, name.as_ptr(), name.len()) };
    }
    clip.duration()
}

/// Places `model` in the scene, in a group of its own (a child of
/// `parent`, placed by `transform`) whose id this is, once read: scaled to
/// `fit` units across (its largest side) and centred if `fit` is above 0,
/// else as the file has it. Its lights light the scene.
///
/// # Safety
/// `scene` and `model` are live; `transform` null or points to one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_add_model(
    scene: *const Scene,
    m: *const c_void,
    parent: u64,
    transform: *const RawTransform,
    fit: f32,
) -> u64 {
    // SAFETY: the caller's.
    let (scene, transform) = unsafe { (&*scene, transform.as_ref()) };
    let group = add(scene, None, None, parent, transform);
    let Some(group_id) = id(group) else {
        return 0;
    };
    // SAFETY: the caller's: a live model, counted once more here.
    let cell = unsafe {
        Rc::increment_strong_count(m.cast::<ModelCell>());
        Rc::from_raw(m.cast::<ModelCell>())
    };
    let placing = Rc::new(Placing {
        world: scene.world.clone(),
        group: group_id,
        model: cell.clone(),
        fit,
        placed: RefCell::default(),
        clip: RefCell::new(None),
        playing: Cell::new(0),
    });
    scene.models.borrow_mut().insert(group, placing.clone());
    if cell.model.borrow().is_some() {
        placing.place();
    } else {
        cell.waiting.borrow_mut().push(Rc::downgrade(&placing));
    }
    group
}
/// Which clip: by name, or else by index.
enum Clip {
    Named(String),
    At(usize),
}
/// Model group `group`'s clip `name` (`len` bytes, lent for the call), or
/// with none clip `index` (below 0: none, as placed), played round and
/// round, a pose a frame, or (`seconds` 0 or above) posed at `seconds` into
/// it: a video's frame or a slider's, the same time the same pose. As it's
/// read, if it isn't yet; a clip it hasn't: as placed.
///
/// # Safety
/// `scene` is live; `name` holds `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_model_clip(
    scene: *const Scene,
    group: u64,
    name: *const u8,
    len: usize,
    index: i64,
    seconds: f32,
) {
    // SAFETY: the caller's.
    let (scene, name) = unsafe { (&*scene, bytes(name, len)) };
    let Some(placing) = scene.models.borrow().get(&group).cloned() else {
        return;
    };
    let clip = if name.is_empty() {
        usize::try_from(index).ok().map(Clip::At)
    } else {
        Some(Clip::Named(String::from_utf8_lossy(name).into_owned()))
    };
    *placing.clip.borrow_mut() = clip.map(|clip| (clip, (seconds >= 0.).then_some(seconds)));
    placing.posed();
}
/// Model group `group`'s cameras where its nodes are now (one under a
/// hidden node left out), the first `room` into `out`; how many it has (0
/// until it's placed).
///
/// # Safety
/// `scene` is live; `out` holds `room` (null if 0).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_model_cameras(
    scene: *const Scene,
    group: u64,
    out: *mut RawCamera,
    room: usize,
) -> usize {
    // SAFETY: the caller's.
    let scene = unsafe { &*scene };
    let Some(placing) = scene.models.borrow().get(&group).cloned() else {
        return 0;
    };
    let cameras = match &*placing.placed.borrow() {
        Some(placed) => placed.cameras(&scene.world),
        None => return 0,
    };
    for (i, camera) in cameras.iter().take(room).enumerate() {
        // SAFETY: the caller's: room for `room`.
        unsafe { *out.add(i) = raw_camera(camera) };
    }
    cameras.len()
}
/// Model group `group`'s lights (set, turned off or removed as any), the
/// first `room` into `out`; how many it has (0 until it's placed).
///
/// # Safety
/// `scene` is live; `out` holds `room` (null if 0).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn zgx_scene_model_lights(
    scene: *const Scene,
    group: u64,
    out: *mut u64,
    room: usize,
) -> usize {
    // SAFETY: the caller's.
    let scene = unsafe { &*scene };
    let Some(placing) = scene.models.borrow().get(&group).cloned() else {
        return 0;
    };
    let placed = placing.placed.borrow();
    let lights = placed.as_ref().map_or(&[][..], |p| p.lights());
    for (i, light) in lights.iter().take(room).enumerate() {
        // SAFETY: the caller's: room for `room`.
        unsafe { *out.add(i) = light.to_bits() };
    }
    lights.len()
}

impl Placing {
    /// The model under its group, once read.
    fn place(self: &Rc<Self>) {
        let read = self.model.model.borrow();
        let Some(model) = read.as_ref() else {
            return;
        };
        let placed = self.world.place_model(model);
        let mut transform = Transform::default();
        if let (true, Some((low, high))) = (self.fit > 0., model.bounds()) {
            let size = high - low;
            let scale = self.fit / size.x.max(size.y).max(size.z).max(1e-6);
            transform.scale = Vec3::ONE * scale;
            transform.position = (low + high) * (-0.5 * scale);
        }
        let group = self.group;
        self.world.update(placed.root, |object| {
            object.parent = Some(group);
            object.transform = transform;
        });
        drop(read);
        *self.placed.borrow_mut() = Some(placed);
        self.posed();
    }
    /// Its clip posed, or played, as asked.
    fn posed(self: &Rc<Self>) {
        let playing = self.playing.get() + 1;
        self.playing.set(playing);
        let read = self.model.model.borrow();
        let (Some(model), Some(placed)) = (read.as_ref(), self.placed.borrow().clone()) else {
            return;
        };
        let chosen = self.clip.borrow();
        let Some((clip, at)) = chosen.as_ref() else {
            return;
        };
        let clip = match clip {
            Clip::Named(name) => model.clip(name),
            Clip::At(index) => model.clips().get(*index),
        };
        let (Some(clip), at) = (clip.cloned(), *at) else {
            return;
        };
        drop(chosen);
        drop(read);
        if let Some(seconds) = at {
            placed.pose(&self.world, &clip, seconds);
            return;
        }
        // Round and round, a pose a frame, until what it plays changes.
        let this = Rc::downgrade(self);
        zgx_script::native::areas::reactive::spawn(async move {
            let Some(frames) = zgx_script::native::areas::reactive::frames() else {
                return;
            };
            let duration = clip.duration().max(1e-3);
            let start = frames.next().await.time;
            loop {
                let frame = frames.next().await;
                let Some(this) = this.upgrade().filter(|p| p.playing.get() == playing) else {
                    return;
                };
                let seconds = frame.time.saturating_duration_since(start).as_secs_f32();
                placed.pose(&this.world, &clip, seconds % duration);
            }
        });
    }
}
