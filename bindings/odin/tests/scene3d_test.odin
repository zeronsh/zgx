// 3D scenes: objects added, changed and taken out by id, a click or the
// pointer on a mesh heard by it or its group, a glTF model read now or off
// the thread, placed, and posed by its clip.
package zgx_test

import "core:fmt"
import "core:os"
import "core:path/filepath"
import "core:testing"
import "core:time"
import ui "lib:zgx"

@(private = "file")
Heard :: struct {
	group_clicks, beside_clicks, scene_clicks: int,
	over:                                      bool,
	hit:                                       ui.Hit3D,
}
@(private = "file")
heard: Heard

// A 200 by 200 scene, with a text over its middle and one over its top
// left corner, the pointer passing through each to the scene.
@(private = "file")
shown :: proc(h: ui.Headless, s: ^ui.Scene) {
	ui.mount(
		h,
		ui.column(
			{
				ui.overlay(
					{
						ui.scene3d(s, {ui.w(200), ui.h(200), ui.scene_label("Cubes")}),
						ui.text({"middle", ui.w(200), ui.h(200), ui.pointer_events(false)}),
						ui.text({"corner", ui.w(10), ui.h(10), ui.pointer_events(false)}),
					},
				),
			},
		),
	)
}

@(test)
a_click_on_a_mesh_reaches_its_group_and_the_pointer_says_over_and_out :: proc(t: ^testing.T) {
	h := ui.headless()
	defer ui.destroy(h)
	heard = {}
	s := ui.scene()
	defer ui.release_scene(s)
	ui.light(s, {kind = .Hemisphere})
	ui.light(s, {direction = ui.Vec3{0, -1, 0}, intensity = 3})
	g := ui.group(s, {click = proc(hit: ui.Hit3D, _: rawptr) {heard.group_clicks += 1;heard.hit = hit}, hover = proc(over: bool, _: rawptr) {heard.over = over}})
	cube := ui.mesh(s, {parent = g, material = {color = ui.rgb(0x4f8cff), roughness = 0.3}})
	beside := ui.mesh(s, {shape = .Sphere, position = {3, 0, 0}, click = proc(_: ui.Hit3D, _: rawptr) {heard.beside_clicks += 1}})
	s.on_click = proc(_: ui.Hit3D, _: rawptr) {heard.scene_clicks += 1}
	shown(h, s)
	testing.expect(t, cube != 0 && beside != 0 && cube != beside)
	testing.expect_value(t, ui.scene_parent(s, cube), g)
	testing.expect_value(t, ui.scene_parent(s, g), 0)

	// The camera at (0, 1.5, 5) looks at the cube's middle: its front face
	// is hit, 0.15 up.
	testing.expect(t, ui.click(h, "middle"))
	testing.expect_value(t, heard.group_clicks, 1)
	testing.expect_value(t, heard.scene_clicks, 1)
	testing.expect_value(t, heard.beside_clicks, 0)
	testing.expect_value(t, heard.hit.object, cube)
	testing.expect(t, abs(heard.hit.point.z - 0.5) < 1e-3 && abs(heard.hit.point.y - 0.15) < 1e-3)
	// Nothing in the corner: a click on nothing is no click.
	testing.expect(t, ui.click(h, "corner"))
	testing.expect_value(t, heard.group_clicks, 1)
	testing.expect_value(t, heard.scene_clicks, 1)

	testing.expect(t, ui.hover_over(h, "middle"))
	testing.expect(t, heard.over)
	testing.expect(t, ui.hover_over(h, "corner"))
	testing.expect(t, !heard.over)

	// Picked as the view would: the cube, then nothing once it's hidden,
	// and the cube again once moved back after a move away.
	hit, ok := ui.scene_pick(s, {100, 100}, {200, 200})
	testing.expect(t, ok && hit.object == cube)
	ui.scene_set_visible(s, g, false)
	_, ok = ui.scene_pick(s, {100, 100}, {200, 200})
	testing.expect(t, !ok)
	ui.scene_set_visible(s, g, true)
	ui.scene_set_transform(s, cube, {position = {0, 10, 0}})
	_, ok = ui.scene_pick(s, {100, 100}, {200, 200})
	testing.expect(t, !ok)
	ui.scene_set_transform(s, cube, {scale = f32(1)})
	hit, ok = ui.scene_pick(s, {100, 100}, {200, 200})
	testing.expect(t, ok && hit.object == cube)

	// Its group taken out, as a Rust app's World does: the cube stays,
	// drawing nothing (and picked by nothing) until given another parent.
	ui.scene_remove(s, g)
	testing.expect_value(t, ui.scene_parent(s, cube), g)
	_, ok = ui.scene_pick(s, {100, 100}, {200, 200})
	testing.expect(t, !ok)
	testing.expect_value(t, len(s.handlers), 1)
	ui.scene_set_parent(s, cube, 0)
	testing.expect_value(t, ui.scene_parent(s, cube), 0)
	hit, ok = ui.scene_pick(s, {100, 100}, {200, 200})
	testing.expect(t, ok && hit.object == cube)
	// Its group's handlers went with it: a click reaches the scene alone.
	testing.expect(t, ui.click(h, "middle"))
	testing.expect_value(t, heard.group_clicks, 1)
	testing.expect_value(t, heard.scene_clicks, 2)
}

@(test)
a_scenes_camera_look_lights_and_own_triangles :: proc(t: ^testing.T) {
	s := ui.scene()
	defer ui.release_scene(s)
	c := ui.scene_camera(s)
	testing.expect_value(t, c.position, ui.Vec3{0, 1.5, 5})
	testing.expect(t, abs(c.fov - 45) < 1e-3)
	ui.scene_set_camera(s, {position = {0, 0, 3}, fov = 60})
	c = ui.scene_camera(s)
	testing.expect_value(t, c.position, ui.Vec3{0, 0, 3})
	testing.expect(t, abs(c.fov - 60) < 1e-3 && abs(c.near - 0.05) < 1e-6 && c.far == 200)
	ui.scene_look(s, {shadows = true, tone_mapping = .Aces, exposure = 1})
	ui.scene_exposure(s, -0.5)
	ui.scene_background(s, ui.rgb(0x101820))
	ui.scene_background(s, nil)

	sun := ui.light(s, {direction = ui.Vec3{0, -1, 0}})
	bulb := ui.light(s, {kind = .Point, position = ui.Vec3{0, 2, 0}, range = 5})
	testing.expect(t, sun != 0 && bulb != 0 && sun != bulb)
	ui.scene_set_spot(s, bulb, {0, -1, 0}, 0.3, 0.5)
	ui.scene_set_light(s, bulb, {kind = .Point, color = ui.rgb(0xffcc88), intensity = 2})
	ui.scene_remove_light(s, sun)

	// A triangle of its own, facing the camera at (0, 0, 3).
	positions := [9]f32{-1, -1, 0, 1, -1, 0, 0, 1, 0}
	tri := ui.Triangles3D{positions = positions[:], flat = true}
	o := ui.mesh(s, {triangles = &tri, material = {double_sided = true, opacity = 0.5}})
	testing.expect(t, o != 0)
	hit, ok := ui.scene_pick(s, {50, 50}, {100, 100})
	testing.expect(t, ok && hit.object == o)
	testing.expect(t, abs(hit.distance - 3) < 1e-3)
	ui.scene_set_material(s, o, {color = ui.rgb(0xff0000), metallic = 1, emissive = ui.rgb(0x200000)})
	ui.scene_set_clearcoat(s, o, 1, 0.1)
	ui.scene_set_clearcoat(s, o, nil)
	ui.scene_set_specular(s, o, 0.5)
	ui.scene_set_transmission(s, o, ui.Transmission3D{factor = 1, ior = 1.5})
	ui.scene_set_alpha_cutoff(s, o, 0.5)
	ui.scene_set_double_sided(s, o, false)

	// Placed in the world: its matrix; a quaternion turns it as degrees do.
	ui.scene_set_transform(s, o, {position = {1, 2, 3}})
	m, placed := ui.scene_world_matrix(s, o)
	testing.expect(t, placed && m[0, 3] == 1 && m[1, 3] == 2 && m[2, 3] == 3)
	ui.scene_set_transform(s, o, {rotation = {0, 90, 0}})
	turned, _ := ui.scene_world_matrix(s, o)
	ui.scene_set_transform(s, o, {quaternion = quaternion(w = 0.70710678, x = 0, y = 0.70710678, z = 0)})
	m, _ = ui.scene_world_matrix(s, o)
	for r in 0 ..< 4 {for c in 0 ..< 4 {testing.expect(t, abs(m[r, c] - turned[r, c]) < 1e-5)}}
	ui.scene_set_visible(s, o, false)
	_, placed = ui.scene_world_matrix(s, o)
	testing.expect(t, !placed)

	// Skinned to a joint, and with a shape to blend toward.
	joints := [12]u16{}
	weights := [12]f32{1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0}
	moved := [9]f32{0, 0, 1, 0, 0, 1, 0, 0, 1}
	bendy := ui.Triangles3D {
		positions       = positions[:],
		joints          = joints[:],
		weights         = weights[:],
		morph_targets   = 1,
		morph_positions = moved[:],
	}
	b := ui.mesh(s, {triangles = &bendy})
	bone := ui.group(s, {position = {0, 1, 0}})
	testing.expect(t, b != 0)
	testing.expect(t, ui.scene_set_skin(s, b, {bone}, {1}))
	testing.expect(t, !ui.scene_set_skin(s, b, {bone}, {}))
	testing.expect(t, ui.scene_set_skin(s, b, {}, {}))
	ui.scene_set_morph_weights(s, b, {0.5})
	testing.expect(t, abs(ui.srgb_to_linear(0.5) - 0.21404) < 1e-4)

	// A texture: two by one pixels of PNG.
	png := [?]u8 {
		0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
		0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x7b, 0x40, 0xe8,
		0xdd, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0x00, 0x04,
		0xff, 0x01, 0x07, 0x00, 0x01, 0xff, 0xe2, 0x23, 0x9e, 0x59, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
		0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
	}
	tex, why := ui.decode_texture(png[:])
	testing.expect(t, tex != nil, why)
	if tex != nil {
		testing.expect_value(t, ui.texture_size(tex), [2]u32{2, 1})
		ui.scene_set_map(s, o, .Base_Colour, tex, ui.Placement3D{scale = {2, 2}, wrap = {.Mirror, .Clamp}})
		ui.release_texture(tex)
	}
	_, why = ui.decode_texture({1, 2, 3})
	testing.expect(t, why != "")

	env := ui.studio_environment()
	ui.scene_environment(s, env, 1.5, 90)
	ui.release_environment(env)
}

// A `.glb` of a unit square facing +z, with a clip ("slide") moving it
// from 0 to 4 along x over 4 seconds (as zgx-script's test has it); `lit`,
// with a camera 5 in front of it and a point light.
@(private = "file")
square_glb :: proc(lit := false) -> []u8 {
	put :: proc(b: ^[dynamic]u8, v: $T) {
		bytes := transmute([size_of(T)]u8)v
		append(b, ..bytes[:])
	}
	bin := make([dynamic]u8, context.temp_allocator)
	for v in ([12]f32{-0.5, -0.5, 0, 0.5, -0.5, 0, 0.5, 0.5, 0, -0.5, 0.5, 0}) {put(&bin, v)}
	for i in ([6]u16{0, 1, 2, 0, 2, 3}) {put(&bin, i)}
	for v in ([8]f32{0, 4, 0, 0, 0, 4, 0, 0}) {put(&bin, v)}
	json := make([dynamic]u8, context.temp_allocator)
	append(
		&json,
		fmt.tprintf(
			`{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":%d}}],` +
			`"bufferViews":[{{"buffer":0,"byteLength":48}},{{"buffer":0,"byteOffset":48,"byteLength":12}},` +
			`{{"buffer":0,"byteOffset":60,"byteLength":8}},{{"buffer":0,"byteOffset":68,"byteLength":24}}],` +
			`"accessors":[{{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3"}},` +
			`{{"bufferView":1,"componentType":5123,"count":6,"type":"SCALAR"}},` +
			`{{"bufferView":2,"componentType":5126,"count":2,"type":"SCALAR"}},` +
			`{{"bufferView":3,"componentType":5126,"count":2,"type":"VEC3"}}],` +
			`"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1}}]}}],` +
			`"animations":[{{"name":"slide","samplers":[{{"input":2,"output":3}}],` +
			`"channels":[{{"sampler":0,"target":{{"node":0,"path":"translation"}}}}]}}],` +
			`%s}}`,
			len(bin),
			lit ? `"extensionsUsed":["KHR_lights_punctual"],"extensions":{"KHR_lights_punctual":{"lights":[{"type":"point"}]}},` +
			`"cameras":[{"type":"perspective","perspective":{"yfov":0.8,"znear":0.1,"zfar":50}}],` +
			`"nodes":[{"mesh":0},{"camera":0,"translation":[0,0,5]},{"extensions":{"KHR_lights_punctual":{"light":0}}}],` +
			`"scenes":[{"nodes":[0,1,2]}]` : `"nodes":[{"mesh":0}],"scenes":[{"nodes":[0]}]`,
		),
	)
	for len(json) % 4 != 0 {append(&json, ' ')}
	out := make([dynamic]u8, context.temp_allocator)
	append(&out, "glTF")
	put(&out, u32(2))
	put(&out, u32(12 + 8 + len(json) + 8 + len(bin)))
	put(&out, u32(len(json)))
	append(&out, "JSON")
	append(&out, ..json[:])
	put(&out, u32(len(bin)))
	append(&out, "BIN\x00")
	append(&out, ..bin[:])
	return out[:]
}

// Whether `o` is `group` or one of its children's.
@(private = "file")
within :: proc(s: ^ui.Scene, o, group: ui.Object3D) -> bool {
	for at := o; at != 0; at = ui.scene_parent(s, at) {if at == group {return true}}
	return false
}

@(test)
a_model_is_placed_and_posed_by_its_clip :: proc(t: ^testing.T) {
	s := ui.scene()
	defer ui.release_scene(s)
	ui.scene_set_camera(s, {position = {0, 0, 3}})
	m := ui.model_from_bytes(square_glb())
	defer ui.release_model(m)
	why, failed := ui.model_error(m)
	testing.expect(t, ui.model_ready(m) && !failed, why)
	testing.expect_value(t, ui.model_clips(m), 1)
	name, seconds, ok := ui.model_clip_info(m, 0)
	testing.expect(t, ok && name == "slide" && seconds == 4)
	_, _, ok = ui.model_clip_info(m, 1)
	testing.expect(t, !ok)

	// Fit to 2 across and centred: the square fills the middle.
	o := ui.model(s, {model = m, fit = 2, animation = "slide", time = 0})
	testing.expect(t, o != 0)
	hit, picked := ui.scene_pick(s, {50, 50}, {100, 100})
	testing.expect(t, picked && within(s, hit.object, o))
	// Posed 2 s in: slid away from the middle; back at 0, there again.
	ui.model_clip(s, o, "slide", seconds = 2)
	_, picked = ui.scene_pick(s, {50, 50}, {100, 100})
	testing.expect(t, !picked)
	ui.model_clip(s, o, "", index = 0, seconds = 0)
	_, picked = ui.scene_pick(s, {50, 50}, {100, 100})
	testing.expect(t, picked)

	broken := ui.model_from_bytes({1, 2, 3})
	defer ui.release_model(broken)
	_, failed = ui.model_error(broken)
	testing.expect(t, failed && !ui.model_ready(broken))
}

@(test)
a_model_file_is_read_off_the_thread_and_placed_once_read :: proc(t: ^testing.T) {
	dir, _ := os.temp_directory(context.allocator)
	defer delete(dir)
	path, _ := filepath.join({dir, fmt.tprintf("zgx-scene3d-test-%p.glb", t)})
	defer delete(path)
	testing.expect(t, os.write_entire_file(path, square_glb()) == nil)
	defer os.remove(path)
	s := ui.scene()
	defer ui.release_scene(s)
	ui.scene_set_camera(s, {position = {0, 0, 3}})
	m := ui.load_model(path)
	defer ui.release_model(m)
	o := ui.model(s, {model = m, fit = 2})
	// Placed as it's read: nothing there until then.
	for i := 0; i < 2000 && !ui.model_ready(m); i += 1 {
		ui.scene_update()
		if !ui.model_ready(m) {time.sleep(time.Millisecond)}
	}
	testing.expect(t, ui.model_ready(m))
	hit, picked := ui.scene_pick(s, {50, 50}, {100, 100})
	testing.expect(t, picked && within(s, hit.object, o))

	missing := ui.load_model("/no/such/model.glb")
	defer ui.release_model(missing)
	failed: bool
	why: string
	for i := 0; i < 2000 && !failed; i += 1 {
		ui.scene_update()
		why, failed = ui.model_error(missing)
		if !failed {time.sleep(time.Millisecond)}
	}
	testing.expect(t, failed)
	testing.expect(t, len(why) > 0)
}

@(test)
what_a_scene_holds_is_read_back_and_matrices_are_the_scenes :: proc(t: ^testing.T) {
	near :: proc(a, b: f32) -> bool {return abs(a - b) < 1e-3}
	s := ui.scene()
	defer ui.release_scene(s)

	// The camera's matrices put what it looks at in the middle.
	view, projection := ui.camera_matrices({position = {0, 2, 6}, target = {1, 0, 0}}, 2)
	p := projection * view * [4]f32{1, 0, 0, 1}
	testing.expect(t, near(p.x / p.w, 0) && near(p.y / p.w, 0) && p.z / p.w > 0 && p.z / p.w < 1)

	// An object as set: its transform, material and showing.
	o := ui.mesh(s, {transform = {position = {1, 2, 3}, scale = f32(2)}, material = {color = ui.rgb(0xff8000), metallic = 0.25, unlit = true}})
	ui.scene_set_visible(s, o, false)
	tr, m, visible, ok := ui.scene_object(s, o)
	testing.expect(t, ok && !visible && tr.position == {1, 2, 3} && tr.scale.(ui.Vec3) == {2, 2, 2})
	q, has_q := tr.quaternion.?
	testing.expect(t, has_q && near(q.w, 1))
	testing.expect_value(t, m.color.?, ui.rgba(0xff8000ff))
	testing.expect(t, near(m.metallic, 0.25) && m.unlit)
	_, _, _, ok = ui.scene_object(s, 0)
	testing.expect(t, !ok)

	// Its looks read back as set, and none once taken away.
	_, ok = ui.scene_transmission(s, o)
	testing.expect(t, !ok)
	ui.scene_set_transmission(s, o, ui.Transmission3D{factor = 0.5, ior = 1.33, thickness = 0.2, color = {1, 1, 1}, distance = 3})
	glass, has := ui.scene_transmission(s, o)
	testing.expect(t, has && near(glass.factor, 0.5) && near(glass.ior, 1.33) && near(glass.thickness, 0.2) && near(glass.distance, 3))
	testing.expect(t, near(glass.color.x, 1))
	ui.scene_set_clearcoat(s, o, 0.75, 0.25)
	coat, rough, coated := ui.scene_clearcoat(s, o)
	testing.expect(t, coated && near(coat, 0.75) && near(rough, 0.25))
	ui.scene_set_clearcoat(s, o, nil)
	_, _, coated = ui.scene_clearcoat(s, o)
	testing.expect(t, !coated)
	ui.scene_set_specular(s, o, 0.5, {1, 1, 1}, 2)
	factor, tint, ior, specular := ui.scene_specular(s, o)
	testing.expect(t, specular && near(factor, 0.5) && near(tint.y, 1) && near(ior, 2))

	// A texture from pixels, drawn as a map and read back where it lies.
	_, wrong := ui.texture_from_pixels(2, 2, {1, 2, 3})
	testing.expect(t, len(wrong) > 0)
	pixels: [16]u8
	tex, why := ui.texture_from_pixels(2, 2, pixels[:])
	testing.expect(t, tex != nil, why)
	testing.expect_value(t, ui.texture_size(tex), [2]u32{2, 2})
	ui.scene_set_map(s, o, .Emission, tex, ui.Placement3D{scale = {2, 3}, uv_set = 1, wrap = {.Clamp, .Mirror}})
	ui.release_texture(tex)
	drawn, placed, mapped := ui.scene_map(s, o, .Emission)
	testing.expect(t, mapped && placed.scale == {2, 3} && placed.uv_set == 1 && placed.wrap == {.Clamp, .Mirror})
	testing.expect_value(t, ui.texture_size(drawn), [2]u32{2, 2})
	ui.release_texture(drawn)
	_, _, mapped = ui.scene_map(s, o, .Normal)
	testing.expect(t, !mapped)

	// Triangles' box.
	low, high := ui.triangles_bounds({positions = {0, 1, 2, -1, 5, 0, 3, -2, 1}})
	testing.expect(t, low == {-1, -2, 0} && high == {3, 5, 2})

	// A model's box, cameras and lights.
	model := ui.model_from_bytes(square_glb(lit = true))
	defer ui.release_model(model)
	why, _ = ui.model_error(model)
	testing.expect(t, ui.model_ready(model), why)
	box_low, box_high, boxed := ui.model_bounds(model)
	testing.expect(t, boxed && box_low.xy == {-0.5, -0.5} && box_high.xy == {0.5, 0.5})
	g := ui.model(s, {model = model})
	cameras := ui.model_cameras(s, g)
	testing.expect_value(t, len(cameras), 1)
	if len(cameras) == 1 {
		testing.expect(t, near(cameras[0].position.z, 5) && cameras[0].target.z < 5 && near(cameras[0].fov, 0.8 * 180 / 3.14159265))
	}
	testing.expect_value(t, len(ui.model_lights(s, g)), 1)
	testing.expect_value(t, len(ui.model_cameras(s, o)), 0)

	// Environments made from numbers and bytes, or said why not.
	panorama: [4 * 2 * 3]f32
	for &c in panorama {c = 0.5}
	envs := [3]ui.Environment {
		ui.environment_from_equirect(4, 2, panorama[:]),
		ui.environment_from_cube(1, {panorama[:3], panorama[:3], panorama[:3], panorama[:3], panorama[:3], panorama[:3]}),
		ui.environment_from_hdr({1, 2, 3}),
	}
	for i := 0; i < 2000; i += 1 {
		ui.scene_update()
		_, e2 := ui.environment_error(envs[2])
		if ui.environment_ready(envs[0]) && ui.environment_ready(envs[1]) && e2 {break}
		time.sleep(time.Millisecond)
	}
	testing.expect(t, ui.environment_ready(envs[0]) && ui.environment_ready(envs[1]))
	_, bad := ui.environment_error(envs[2])
	testing.expect(t, bad)
	for e in envs {ui.release_environment(e)}
}
