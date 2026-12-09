//! 3D scenes through the C interface (the `scene3d` feature): a material's
//! colour left unsaid takes zgx-3d's default, and a mesh that isn't one
//! says why.
#![cfg(feature = "scene3d")]
use std::ffi::c_void;
use zgx_c::embed::scene3d::*;

unsafe extern "C" fn told(data: *mut c_void, _: *mut c_void, at: *const u8, len: usize) {
    // SAFETY: the library's: `len` bytes lent for the call.
    let text = unsafe { std::slice::from_raw_parts(at, len) };
    // SAFETY: the test's: a String.
    unsafe { &mut *data.cast::<String>() }.push_str(&String::from_utf8_lossy(text));
}
fn triangles(positions: &[f32]) -> RawTriangles {
    RawTriangles {
        positions: positions.as_ptr(),
        positions_len: positions.len(),
        indices: std::ptr::null(),
        indices_len: 0,
        normals: std::ptr::null(),
        normals_len: 0,
        colors: std::ptr::null(),
        colors_len: 0,
        face_normals: std::ptr::null(),
        face_normals_len: 0,
        face_colors: std::ptr::null(),
        face_colors_len: 0,
        uvs: std::ptr::null(),
        uvs_len: 0,
        flat: false,
        second_uvs: std::ptr::null(),
        second_uvs_len: 0,
        joints: std::ptr::null(),
        joints_len: 0,
        weights: std::ptr::null(),
        weights_len: 0,
        morph_targets: 0,
        morph_positions: std::ptr::null(),
        morph_positions_len: 0,
        morph_normals: std::ptr::null(),
        morph_normals_len: 0,
    }
}
/// Adds `t`: its id, and what was wrong.
fn add(scene: *mut Scene, t: &RawTriangles) -> (u64, String) {
    let mut error = String::new();
    // SAFETY: a live scene, lists as long as they say.
    let id = unsafe {
        zgx_scene_add_triangles(
            scene,
            t,
            std::ptr::null(),
            0,
            std::ptr::null(),
            Some(told),
            (&raw mut error).cast(),
            std::ptr::null_mut(),
        )
    };
    (id, error)
}

#[test]
fn a_mesh_that_is_not_one_says_why_and_adds_nothing() {
    let scene = zgx_scene_new();
    let positions = [-1., -1., 0., 1., -1., 0., 0., 1., 0.];
    let (made, error) = add(scene, &triangles(&positions));
    assert!(made != 0 && error.is_empty(), "{error}");

    let (none, error) = add(scene, &triangles(&positions[..8]));
    assert_eq!(none, 0);
    assert!(error.contains("`positions` has 8 numbers"), "{error}");
    let indices = [0_u32, 1, 3];
    let (none, error) = add(
        scene,
        &RawTriangles {
            indices: indices.as_ptr(),
            indices_len: 3,
            ..triangles(&positions)
        },
    );
    assert_eq!(none, 0);
    assert!(error.contains("`indices`[2] is 3"), "{error}");
    // A skin of two vertices' joints for three, and morph positions for
    // half a target.
    let weights = [1_f32, 0., 0., 0., 1., 0., 0., 0.];
    let joints = [0_u16; 8];
    let (none, error) = add(
        scene,
        &RawTriangles {
            weights: weights.as_ptr(),
            weights_len: 8,
            joints: joints.as_ptr(),
            joints_len: 8,
            ..triangles(&positions)
        },
    );
    assert_eq!(none, 0);
    assert!(
        error.contains("joints and weights for every vertex"),
        "{error}"
    );
    let (none, error) = add(
        scene,
        &RawTriangles {
            morph_targets: 2,
            morph_positions: positions.as_ptr(),
            morph_positions_len: 9,
            ..triangles(&positions)
        },
    );
    assert_eq!(none, 0);
    assert!(error.contains("each of its 2 targets"), "{error}");
    // SAFETY: made above, released once.
    unsafe { zgx_scene_release(scene) };
}

#[test]
fn a_colour_unsaid_takes_zgx_3ds_default() {
    let scene = zgx_scene_new();
    let material = RawMaterial {
        color: [f32::NAN, 0., 0., 0.5],
        metallic: 2.,
        roughness: 0.25,
        emissive: [0.; 3],
        unlit: false,
        double_sided: false,
    };
    let shape = RawShape {
        kind: 1,
        size: [1.; 3],
        radius: 0.5,
        height: 1.,
        tube: 0.15,
        segments: 1,
    };
    // SAFETY: a live scene; each points to one.
    let id = unsafe { zgx_scene_add(scene, &shape, &material, 0, std::ptr::null()) };
    assert_ne!(id, 0);
    // SAFETY: as made.
    let world: &zgx_3d::World = unsafe { &*scene.cast() };
    let object = world
        .object(zgx_3d::ObjectId::from_bits(id).unwrap())
        .unwrap();
    assert_eq!(object.material.color, [0.8, 0.8, 0.8, 0.5]);
    assert_eq!(object.material.metallic, 1.);
    assert_eq!(object.material.roughness, 0.25);
    // SAFETY: made above, released once.
    unsafe { zgx_scene_release(scene) };
}
