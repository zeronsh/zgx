package zgx

import "base:runtime"
import "core:math"
import "core:math/linalg"

// 3D scenes (zgx-3d, the library's `scene3d` feature): a world of meshes,
// groups, lights, glTF models and the light around them, shown by
// `scene3d`, as Luau's `ui.scene3d` and a Rust app's `zgx_3d::World`.
// Objects are added and changed by id, each change drawn at the next frame;
// a still scene draws nothing.
//
//	s := ui.scene()
//	ui.light(s, {kind = .Hemisphere})
//	ui.light(s, {direction = {-0.5, -1, -0.4}, intensity = 3})
//	cube := ui.mesh(s, {material = {color = ui.rgb(0x4f8cff), roughness = 0.3}, on_click = picked})
//	ui.scene3d(s, {ui.grow(1), ui.orbit()})
//
// What a Luau prop follows as a state, an app follows with an effect
// calling the setter (`scene_set_material`, `scene_set_transform`,
// `scene_exposure`, `model_clip`): `ui.effect(proc(s: ^ui.Scene) {...}, s)`.
// Colours are sRGB (`ui.rgb(0xRRGGBB)`); rotations degrees about X, then Y,
// then Z.
Scene :: struct {
	raw:       rawptr,
	// Handlers by object: a click or the pointer on a mesh goes to the
	// nearest of it and its parents that has one.
	handlers:  map[Object3D]Scene_Handler,
	// Heard for any object (after an object's own): the object, 0 for none.
	on_click:  proc(hit: Hit3D, data: rawptr),
	on_hover:  proc(object: Object3D, data: rawptr),
	data:      rawptr,
	// The object whose hover handler last heard `true`, and the one hit.
	over, hit: Object3D,
	hovers:    int,
	allocator: runtime.Allocator,
}
// An object (a mesh, a group, a model's group) in a scene; 0 none.
Object3D :: distinct u64
// A light in a scene; 0 none.
Light_Id :: distinct u64
Vec3 :: [3]f32
Scene_Handler :: struct {
	// A click on it (a press let go where it began; a drag clicks nothing).
	click: proc(hit: Hit3D, data: rawptr),
	// The pointer coming over it (true) and leaving (false).
	hover: proc(over: bool, data: rawptr),
	data:  rawptr,
}
// Where a click landed: the mesh hit (`object`, perhaps a child of the one
// hearing it), the point in the scene's frame, and how far from the camera.
Hit3D :: struct {
	object:   Object3D,
	point:    Vec3,
	distance: f32,
}
// A camera: where it is, what it looks at, its field of view (degrees top
// to bottom; an orthographic one's: units), near and far.
Camera3D :: struct {
	position, target: Vec3,
	fov, near, far:   f32,
	orthographic:     bool,
}
// How a surface takes light (metallic-roughness): its colour (unsaid a
// light grey) and `opacity` (unsaid 1), how metallic (0 to 1) and rough
// (unsaid 0.5), the light it gives, shown `unlit` as it is, its back faces
// drawn too (`double_sided`: an open shell, a cut-away).
Material3D :: struct {
	color:              Maybe(Rgba),
	metallic:           f32,
	roughness, opacity: Maybe(f32),
	emissive:           Rgba,
	unlit, double_sided: bool,
}
// Where an object is in its parent's frame: its position, its rotation (or
// `quaternion` in its place) and its scale (unsaid 1; a number for all
// three, or each).
Transform3D :: struct {
	position, rotation: Vec3,
	quaternion:         Maybe(quaternion128),
	scale:              union {
		f32,
		Vec3,
	},
}
// The most joints a skin may have.
MAX_JOINTS :: 256
// Point lights a frame shades with (the nearest the camera's target, past
// this many).
POINT_LIGHTS :: 8
Shape3D :: enum u32 {
	Box,
	Sphere,
	Plane,
	Cylinder,
	Cone,
	Torus,
}
// A mesh's own triangles, flat lists read once: `positions` three a vertex;
// `indices` three a triangle, from 0, counter-clockwise from its front
// (none: each three vertices are one); `normals` three and `colors` (sRGB 0
// to 1) three or four a vertex; `face_normals` and `face_colors` a
// triangle's each instead, drawing it flat, as `flat` does without them;
// `uvs` two a vertex. Of a mesh not drawn flat: `second_uvs` two a vertex
// (a map's `uv_set` 1); a skin's `joints` (places in its skin,
// `scene_set_skin`) and `weights`, four a vertex each; `morph_targets`
// shapes to blend toward (`scene_set_morph_weights`), `morph_positions`
// (and any `morph_normals`) three a vertex a target, target by target.
Triangles3D :: struct {
	positions, normals, colors, face_normals, face_colors, uvs: []f32,
	indices:                                                    []u32,
	flat:                                                       bool,
	second_uvs, weights, morph_positions, morph_normals:       []f32,
	joints:                                                     []u16,
	morph_targets:                                              int,
}
// A mesh: its shape (unsaid a box), sized by `size` (a box's x, y and z, a
// plane's x and z; unsaid 1), `radius` (0.5), `height` (1), `tube` (a
// torus's, 0.15) and `segments` (32); or its own triangles.
Mesh :: struct {
	using transform: Transform3D,
	shape:           Shape3D,
	size:            union {
		f32,
		Vec3,
	},
	radius, height, tube: Maybe(f32),
	segments:        u32,
	triangles:       ^Triangles3D,
	material:        Material3D,
	parent:          Object3D,
	using handler:   Scene_Handler,
}
Light_Kind :: enum u32 {
	Directional,
	Point,
	Hemisphere,
}
// A light: `Directional` (sunlight going `direction`, unsaid down and
// across), `Point` (a bulb at `position` reaching `range`, unsaid 10) or
// `Hemisphere` (`color` from above, `ground` from below); colours unsaid
// white (a hemisphere's a pale sky over brown earth); `intensity` unsaid 1
// (3 bright daylight).
Light3D :: struct {
	kind:                Light_Kind,
	color, ground:       Maybe(Rgba),
	intensity, range:    Maybe(f32),
	direction, position: Maybe(Vec3),
	// What it follows (0: placed in the scene's frame).
	parent:              Object3D,
}
// A group: nothing drawn, placing its children (objects given it as
// `parent`); it hears its meshes' clicks and hovers, unless a mesh hears
// them itself.
Group3D :: struct {
	using transform: Transform3D,
	parent:          Object3D,
	using handler:   Scene_Handler,
}
// A glTF model placed: in a group of its own (the id `model` answers),
// scaled to `fit` units across (its largest side) and centred if above 0,
// else as the file has it; playing `animation` (a clip's name) or clip
// `clip` (from 0; unsaid none) round and round, or posed `time` seconds
// into it. Its meshes' clicks and hovers go to its handler.
Model3D :: struct {
	using transform: Transform3D,
	model:           Model,
	fit:             f32,
	animation:       string,
	clip:            Maybe(int),
	time:            Maybe(f32),
	parent:          Object3D,
	using handler:   Scene_Handler,
}
// A glTF 2.0 model, read off the main thread (`load_model`) or now
// (`model_from_bytes`): placed in scenes once read.
Model :: distinct rawptr
// The light all around a scene (image-based): the studio, or a Radiance
// `.hdr` file's, made off the main thread.
Environment :: distinct rawptr
// An image drawn on meshes (PNG or JPEG).
Texture :: distinct rawptr
Tone_Mapping :: enum u32 {
	Neutral,
	Aces,
	Linear,
}
// A scene's look: the sun (its first directional light) casts shadows;
// how lit colours map to the display; stops of exposure (each doubles the
// light); edges drawn hard (`aliased`: less GPU work and memory).
Scene_Look :: struct {
	shadows:      bool,
	tone_mapping: Tone_Mapping,
	exposure:     f32,
	aliased:      bool,
}
// Glass, water, thin plastic: how much light passes through (0 to 1), its
// index of refraction (1.5 glass), and its volume: thickness in units (0
// thin), the colour (sRGB) light takes on over `distance` units inside it.
Transmission3D :: struct {
	factor, ior, thickness: f32,
	color:                  Vec3,
	distance:               f32,
}
// Which of a mesh's maps a texture is.
Map3D :: enum u32 {
	Base_Colour,
	Metal_Roughness,
	Normal,
	Emission,
	Occlusion,
	Transmission,
	Thickness,
	Clearcoat,
	Clearcoat_Roughness,
	Clearcoat_Normal,
}
Wrap3D :: enum u32 {
	Repeat,
	Clamp,
	Mirror,
}
// Where a texture lies on a mesh: offset, rotation (radians), scale, the
// set of coordinates (0 or 1), and how it wraps across and down.
Placement3D :: struct {
	offset:   [2]f32,
	rotation: f32,
	scale:    [2]f32,
	uv_set:   u32,
	wrap:     [2]Wrap3D,
}

@(private)
Raw_Transform :: struct {
	position, rotation, scale: Vec3,
	quaternion:                quaternion128,
	use_quaternion:            bool,
}
@(private)
Raw_Material :: struct {
	color:               [4]f32,
	metallic, roughness: f32,
	emissive:            Vec3,
	unlit, double_sided: bool,
}
@(private)
Raw_Shape :: struct {
	kind:                Shape3D,
	size:                Vec3,
	radius, height, tube: f32,
	segments:            u32,
}
@(private)
Raw_Triangles :: struct {
	positions:    [^]f32,
	positions_len: uint,
	indices:      [^]u32,
	indices_len:  uint,
	normals:      [^]f32,
	normals_len:  uint,
	colors:       [^]f32,
	colors_len:   uint,
	face_normals: [^]f32,
	face_normals_len: uint,
	face_colors:  [^]f32,
	face_colors_len: uint,
	uvs:          [^]f32,
	uvs_len:      uint,
	flat:         bool,
	second_uvs:   [^]f32,
	second_uvs_len: uint,
	joints:       [^]u16,
	joints_len:   uint,
	weights:      [^]f32,
	weights_len:  uint,
	morph_targets: uint,
	morph_positions: [^]f32,
	morph_positions_len: uint,
	morph_normals: [^]f32,
	morph_normals_len: uint,
}
@(private)
Raw_Light :: struct {
	kind:                Light_Kind,
	color, ground:       Vec3,
	intensity:           f32,
	direction, position: Vec3,
	range:               f32,
}
@(private)
Raw_Hit :: struct {
	object:   u64,
	point:    Vec3,
	distance: f32,
}

// A new, empty scene: the camera at (0, 1.5, 5) looking at the origin, 45°
// top to bottom. A view showing it keeps its world after `release_scene`.
scene :: proc(allocator := context.allocator) -> ^Scene {
	s := new(Scene, allocator)
	s.raw = zgx_scene_new()
	s.allocator = allocator
	s.handlers = make(map[Object3D]Scene_Handler, allocator)
	return s
}
release_scene :: proc(s: ^Scene) {
	zgx_scene_release(s.raw)
	delete(s.handlers)
	free(s, s.allocator)
}

// The view showing it. `orbit` turns its camera about its target as it's
// dragged; `on_click` and `on_hover` handlers in it (an object's, or the
// scene's) are heard. Hovers are picked as the pointer moves only if a
// hover handler was given before the view was built.
scene3d :: proc(s: ^Scene, args: []Arg = nil) -> Node {
	own: [3]Raw_Prop
	own[0] = {prop = EXTRA_SCENE, tag = TAG_INDEX, a = u64(uintptr(s.raw))}
	own[1] = {prop = EXTRA_SCENE_ON_CLICK, tag = TAG_FN, a = u64(uintptr(rawptr(scene_clicked))), b = u64(uintptr(s))}
	n := 2
	if s.hovers > 0 || s.on_hover != nil {
		own[n] = {prop = EXTRA_SCENE_ON_HOVER, tag = TAG_FN, a = u64(uintptr(rawptr(scene_hovered))), b = u64(uintptr(s))}
		n += 1
	}
	return node(KIND_SCENE3D, args, own[:n])
}
// Its accessible name (unsaid "3D scene").
scene_label :: proc(label: string) -> Arg {
	return Prop{prop = EXTRA_SCENE_LABEL, tag = TAG_STR, a = u64(uintptr(raw_data(label))), b = u64(len(label))}
}
// Its camera orbits its target, as a model viewer's: dragged (coasting on
// after a flick unless reduced motion is on), right- or Shift-dragged to
// pan, scrolled or pinched to zoom; focused, the arrow keys turn it (pan
// with Shift), + and - zoom, Home puts it back. `auto_rotate`: degrees a
// second it turns on its own, a number or a Num state followed.
orbit :: proc(zoom := true, pan := true) -> Arg {
	word: u32 = 1
	if !zoom {word |= 2}
	if !pan {word |= 4}
	return Prop{prop = EXTRA_SCENE_ORBIT, tag = TAG_BOOL, word = word}
}
auto_rotate :: proc {
	auto_rotate_num,
	auto_rotate_state,
}
auto_rotate_num :: proc(degrees: f32) -> Arg {
	return Prop{prop = EXTRA_SCENE_AUTO_ROTATE, tag = TAG_NUM, a = transmute(u64)f64(degrees)}
}
auto_rotate_state :: proc(degrees: Num) -> Arg {return Prop(state_prop(EXTRA_SCENE_AUTO_ROTATE, TAG_STATE_NUM, rawptr(degrees)))}
// Where an orbiting camera looks: `f(data)`, run in an effect, so what it
// reads moves the target (a pan stays until it does). `data` lives as long
// as the view.
orbit_target :: proc(f: proc(data: ^$T) -> Vec3, data: ^T) -> Arg {
	return Prop {
		prop = EXTRA_SCENE_TARGET,
		tag = TAG_FN,
		a = u64(uintptr(rawptr(proc "c" (data, user: rawptr, out: ^Vec3) {
				context = handler_context
				out^ = (cast(proc(_: rawptr) -> Vec3)data)(user)
			}))),
		b = u64(uintptr(rawptr(f))),
		c = u64(uintptr(data)),
	}
}

@(private)
scene_clicked :: proc "c" (data, _: rawptr, object: u64, hit: ^[4]f32) {
	context = handler_context
	s := (^Scene)(data)
	h := Hit3D{Object3D(object), {hit[0], hit[1], hit[2]}, hit[3]}
	for o := Object3D(object); o != 0; o = Object3D(zgx_scene_parent(s.raw, u64(o))) {
		if c, ok := s.handlers[o]; ok && c.click != nil {
			c.click(h, c.data)
			break
		}
	}
	if s.on_click != nil {s.on_click(h, s.data)}
}
@(private)
scene_hovered :: proc "c" (data, _: rawptr, object: u64) {
	context = handler_context
	s := (^Scene)(data)
	// The nearest of it and its parents hearing hovers.
	over: Object3D
	for o := Object3D(object); o != 0; o = Object3D(zgx_scene_parent(s.raw, u64(o))) {
		if c, ok := s.handlers[o]; ok && c.hover != nil {over = o;break}
	}
	if over != s.over {
		left := s.over
		s.over = over
		if c, ok := s.handlers[left]; ok && c.hover != nil {c.hover(false, c.data)}
		if c, ok := s.handlers[over]; ok && c.hover != nil {c.hover(true, c.data)}
	}
	s.hit = Object3D(object)
	if s.on_hover != nil {s.on_hover(Object3D(object), s.data)}
}

// Object `o`'s handlers (both nil: none).
scene_handle :: proc(s: ^Scene, o: Object3D, h: Scene_Handler) {
	if old, ok := s.handlers[o]; ok && old.hover != nil {s.hovers -= 1}
	if h.click == nil && h.hover == nil {
		delete_key(&s.handlers, o)
		return
	}
	if h.hover != nil {s.hovers += 1}
	s.handlers[o] = h
}

// The look.

// The background behind it, sRGB (nil: none, the box's own showing).
scene_background :: proc(s: ^Scene, color: Maybe(Rgba)) {
	c, ok := color.?
	zgx_scene_background(s.raw, c.rgba, ok)
}
scene_look :: proc(s: ^Scene, look: Scene_Look) {
	zgx_scene_look(s.raw, look.shadows, u32(look.tone_mapping), look.exposure, 1 if look.aliased else 4)
}
// Stops of exposure alone (a state's, followed in an effect).
scene_exposure :: proc(s: ^Scene, stops: f32) {zgx_scene_exposure(s.raw, stops)}
// The camera (an orbiting view's takes over as it's dragged). Unsaid `fov`
// is 45°, `near` 0.05, `far` 200.
scene_set_camera :: proc(s: ^Scene, c: Camera3D) {
	c := camera_said(c)
	zgx_scene_set_camera(s.raw, &c)
}
scene_camera :: proc(s: ^Scene) -> (c: Camera3D) {
	zgx_scene_camera(s.raw, &c)
	return
}
@(private)
camera_said :: proc(c: Camera3D) -> Camera3D {
	c := c
	if c.fov == 0 {c.fov = 45}
	if c.near == 0 {c.near = 0.05}
	if c.far == 0 {c.far = 200}
	return c
}
// Camera `c`'s view (the scene to its frame) and its projection for a box
// `aspect` wide for 1 high, as a scene draws it (depth 0 near to 1 far);
// unsaid numbers as `scene_set_camera`'s.
camera_matrices :: proc(c: Camera3D, aspect: f32) -> (view, projection: matrix[4, 4]f32) {
	c := camera_said(c)
	zgx_camera_matrices(&c, aspect, &view, &projection)
	return
}
// The light all around: the environment, `intensity` times as bright (0:
// 1), turned `degrees` about the vertical; nil: none. Set as it's made, if
// it isn't yet.
scene_environment :: proc(s: ^Scene, e: Environment, intensity: f32 = 1, degrees: f32 = 0) {
	zgx_scene_set_environment(s.raw, rawptr(e), intensity, degrees)
}
// What the pointer at `at` (points from the view's top left, in a view of
// `size`) is over: the nearest object there.
scene_pick :: proc(s: ^Scene, at, size: [2]f32) -> (hit: Hit3D, ok: bool) {
	raw: Raw_Hit
	ok = zgx_scene_pick(s.raw, at.x, at.y, size.x, size.y, &raw)
	return {Object3D(raw.object), raw.point, raw.distance}, ok
}
// Delivers the models and environments read since last asked: an app's
// are on their own, a headless interface's (a test's) as this is called.
scene_update :: proc() {zgx_scene_update()}

// Objects.

@(private)
raw_transform :: proc(t: Transform3D) -> Raw_Transform {
	scale := Vec3{1, 1, 1}
	switch v in t.scale {
	case f32: scale = {v, v, v}
	case Vec3: scale = v
	}
	q, has_q := t.quaternion.?
	return {t.position, t.rotation, scale, q, has_q}
}
// An sRGB channel (0 to 1) in linear light, as lighting reads it.
srgb_to_linear :: proc(c: f32) -> f32 {
	if c <= 0.04045 {return c / 12.92}
	return math.pow((c + 0.055) / 1.055, 2.4)
}
@(private)
srgb :: proc(c: Rgba) -> Vec3 {
	return {f32(c.rgba >> 24) / 255, f32(c.rgba >> 16 & 0xff) / 255, f32(c.rgba >> 8 & 0xff) / 255}
}
@(private)
srgb_or_unsaid :: proc(c: Maybe(Rgba)) -> Vec3 {
	if c, ok := c.?; ok {return srgb(c)}
	// NaN: unsaid, the library's default.
	return {transmute(f32)u32(0x7fc0_0000), 0, 0}
}
@(private)
raw_material :: proc(m: Material3D) -> Raw_Material {
	color := srgb_or_unsaid(m.color)
	alpha: f32 = 1
	if c, ok := m.color.?; ok {alpha = f32(c.rgba & 0xff) / 255}
	return {
		color = {color.x, color.y, color.z, alpha * (m.opacity.? or_else 1)},
		metallic = m.metallic,
		roughness = m.roughness.? or_else 0.5,
		emissive = srgb(m.emissive),
		unlit = m.unlit,
		double_sided = m.double_sided,
	}
}

// Adds a mesh; its id. Its handlers heard as `scene_handle`'s. Triangles
// that aren't a mesh (a list's length, an index past the vertices) panic
// with what's wrong.
mesh :: proc(s: ^Scene, m: Mesh) -> Object3D {
	material, transform := raw_material(m.material), raw_transform(m.transform)
	o: Object3D
	if t := m.triangles; t != nil {
		raw := Raw_Triangles {
			raw_data(t.positions), uint(len(t.positions)),
			raw_data(t.indices), uint(len(t.indices)),
			raw_data(t.normals), uint(len(t.normals)),
			raw_data(t.colors), uint(len(t.colors)),
			raw_data(t.face_normals), uint(len(t.face_normals)),
			raw_data(t.face_colors), uint(len(t.face_colors)),
			raw_data(t.uvs), uint(len(t.uvs)),
			t.flat,
			raw_data(t.second_uvs), uint(len(t.second_uvs)),
			raw_data(t.joints), uint(len(t.joints)),
			raw_data(t.weights), uint(len(t.weights)),
			uint(max(t.morph_targets, 0)),
			raw_data(t.morph_positions), uint(len(t.morph_positions)),
			raw_data(t.morph_normals), uint(len(t.morph_normals)),
		}
		// Lists left out are null, so none.
		if t.indices == nil {raw.indices = nil}
		o = Object3D(zgx_scene_add_triangles(s.raw, &raw, &material, u64(m.parent), &transform, mesh_refused, nil, nil))
	} else {
		size := Vec3{1, 1, 1}
		switch v in m.size {
		case f32: size = {v, v, v}
		case Vec3: size = v
		}
		shape := Raw_Shape{m.shape, size, m.radius.? or_else 0.5, m.height.? or_else 1, m.tube.? or_else 0.15, m.segments if m.segments != 0 else 32}
		o = Object3D(zgx_scene_add(s.raw, &shape, &material, u64(m.parent), &transform))
	}
	if o != 0 {scene_handle(s, o, m.handler)}
	return o
}
@(private)
mesh_refused :: proc "c" (_, _: rawptr, at: [^]u8, len: uint) {
	context = handler_context
	panic(string(at[:len]))
}
// Adds a group; its id.
group :: proc(s: ^Scene, g: Group3D) -> Object3D {
	transform := raw_transform(g.transform)
	o := Object3D(zgx_scene_add(s.raw, nil, nil, u64(g.parent), &transform))
	scene_handle(s, o, g.handler)
	return o
}
// Adds a light; its id.
light :: proc(s: ^Scene, l: Light3D) -> Light_Id {
	raw := raw_light(l)
	id := Light_Id(zgx_scene_add_light(s.raw, &raw))
	if l.parent != 0 {zgx_scene_set_light_parent(s.raw, u64(id), u64(l.parent))}
	return id
}
@(private)
raw_light :: proc(l: Light3D) -> Raw_Light {
	return {
		kind = l.kind,
		color = srgb_or_unsaid(l.color),
		ground = srgb_or_unsaid(l.ground),
		intensity = l.intensity.? or_else 1,
		direction = l.direction.? or_else {-0.5, -1, -0.4},
		position = l.position.? or_else {},
		range = l.range.? or_else 10,
	}
}
// Places a model; the id of its group.
model :: proc(s: ^Scene, m: Model3D) -> Object3D {
	transform := raw_transform(m.transform)
	o := Object3D(zgx_scene_add_model(s.raw, rawptr(m.model), u64(m.parent), &transform, m.fit))
	scene_handle(s, o, m.handler)
	if m.animation != "" || m.clip != nil {model_clip(s, o, m.animation, m.clip.? or_else -1, m.time.? or_else -1)}
	return o
}
// Model group `o`'s clip `name` (or with none clip `index`, below 0 none)
// played round and round, or (`seconds` 0 or above) posed that far into
// it: the same time, the same pose. As it's read, if it isn't yet.
model_clip :: proc(s: ^Scene, o: Object3D, name: string, index := -1, seconds: f32 = -1) {
	zgx_scene_model_clip(s.raw, u64(o), raw_data(name), uint(len(name)), i64(index), seconds)
}

// Takes object `o` out: its children stay, drawing nothing until given
// another parent (`scene_set_parent`).
scene_remove :: proc(s: ^Scene, o: Object3D) {
	scene_handle(s, o, {})
	zgx_scene_remove(s.raw, u64(o))
}
scene_set_transform :: proc(s: ^Scene, o: Object3D, t: Transform3D) {
	raw := raw_transform(t)
	zgx_scene_set_transform(s.raw, u64(o), &raw)
}
scene_set_material :: proc(s: ^Scene, o: Object3D, m: Material3D) {
	raw := raw_material(m)
	zgx_scene_set_material(s.raw, u64(o), &raw)
}
scene_set_visible :: proc(s: ^Scene, o: Object3D, visible: bool) {zgx_scene_set_visible(s.raw, u64(o), visible)}
// It becomes a child of `parent` (0: the scene's), placed in its frame.
scene_set_parent :: proc(s: ^Scene, o, parent: Object3D) {zgx_scene_set_parent(s.raw, u64(o), u64(parent))}
// Its parent (0: the scene, or no such object; a removed one's id stays
// until it's given another).
scene_parent :: proc(s: ^Scene, o: Object3D) -> Object3D {return Object3D(zgx_scene_parent(s.raw, u64(o)))}
// Object `o` as it is now: its transform (its rotation as a quaternion),
// its material (`double_sided` isn't read back: false) and whether it
// shows; not ok if it's gone.
scene_object :: proc(s: ^Scene, o: Object3D) -> (t: Transform3D, m: Material3D, visible, ok: bool) {
	raw_t: Raw_Transform
	raw_m: Raw_Material
	if !zgx_scene_object(s.raw, u64(o), &raw_t, &raw_m, &visible) {return}
	t = {position = raw_t.position, quaternion = raw_t.quaternion, scale = raw_t.scale}
	byte :: proc(c: f32) -> u32 {return u32(math.round(clamp(c, 0, 1) * 255))}
	c := raw_m.color
	m = {
		color = rgba(byte(c[0]) << 24 | byte(c[1]) << 16 | byte(c[2]) << 8 | byte(c[3])),
		metallic = raw_m.metallic,
		roughness = raw_m.roughness,
		emissive = rgb(byte(raw_m.emissive.x) << 16 | byte(raw_m.emissive.y) << 8 | byte(raw_m.emissive.z)),
		unlit = raw_m.unlit,
	}
	return t, m, visible, true
}
// Its matrix in the world, its ancestors' applied; not ok if it's gone,
// hidden or under a hidden one.
scene_world_matrix :: proc(s: ^Scene, o: Object3D) -> (m: matrix[4, 4]f32, ok: bool) {
	ok = zgx_scene_world_matrix(s.raw, u64(o), &m)
	return
}
// Mesh `o`'s skin: its joints (objects whose places bend it), each with its
// inverse bind matrix; none: no skin. False (nothing changed) unless there
// is one of each, at most `MAX_JOINTS`.
scene_set_skin :: proc(s: ^Scene, o: Object3D, joints: []Object3D, inverse_binds: []matrix[4, 4]f32) -> bool {
	if len(joints) != len(inverse_binds) {return false}
	return zgx_scene_set_skin(s.raw, u64(o), raw_data(joints), raw_data(inverse_binds), uint(len(joints)))
}
scene_set_double_sided :: proc(s: ^Scene, o: Object3D, on: bool) {zgx_scene_set_double_sided(s.raw, u64(o), on)}
// Pixels whose alpha is under `cutoff` aren't drawn (a leaf's cut-out);
// nil: blended as its opacity says.
scene_set_alpha_cutoff :: proc(s: ^Scene, o: Object3D, cutoff: Maybe(f32)) {zgx_scene_set_alpha_cutoff(s.raw, u64(o), cutoff.? or_else -1)}
// Its morph targets' weights, in order (a model's mesh).
scene_set_morph_weights :: proc(s: ^Scene, o: Object3D, weights: []f32) {zgx_scene_set_morph_weights(s.raw, u64(o), raw_data(weights), uint(len(weights)))}
// How light passes through it (nil: none).
scene_set_transmission :: proc(s: ^Scene, o: Object3D, t: Maybe(Transmission3D)) {
	if t, ok := t.?; ok {
		t := t
		zgx_scene_set_transmission(s.raw, u64(o), &t)
	} else {
		zgx_scene_set_transmission(s.raw, u64(o), nil)
	}
}
// A clear coat over it (lacquer, car paint): how much, and how rough;
// `factor` nil: none.
scene_set_clearcoat :: proc(s: ^Scene, o: Object3D, factor: Maybe(f32), roughness: f32 = 0) {zgx_scene_set_clearcoat(s.raw, u64(o), factor.? or_else -1, roughness)}
// How much its dielectric reflects: a factor, a colour and an index of
// refraction; `factor` nil: as glTF's default.
scene_set_specular :: proc(s: ^Scene, o: Object3D, factor: Maybe(f32), color := Vec3{1, 1, 1}, ior: f32 = 1.5) {
	color := color
	zgx_scene_set_specular(s.raw, u64(o), factor.? or_else -1, &color, ior)
}
// How light passes through it; not ok for none.
scene_transmission :: proc(s: ^Scene, o: Object3D) -> (t: Transmission3D, ok: bool) {
	ok = zgx_scene_transmission(s.raw, u64(o), &t)
	return
}
// Its clear coat; not ok for none.
scene_clearcoat :: proc(s: ^Scene, o: Object3D) -> (factor, roughness: f32, ok: bool) {
	out: [2]f32
	ok = zgx_scene_clearcoat(s.raw, u64(o), &out)
	return out[0], out[1], ok
}
// Its specular; not ok for glTF's default.
scene_specular :: proc(s: ^Scene, o: Object3D) -> (factor: f32, color: Vec3, ior: f32, ok: bool) {
	out: [5]f32
	ok = zgx_scene_specular(s.raw, u64(o), &out)
	return out[0], {out[1], out[2], out[3]}, out[4], ok
}
// Draws `t` (nil: none) as its `which` map, placed by `placement`.
scene_set_map :: proc(s: ^Scene, o: Object3D, which: Map3D, t: Texture, placement: Maybe(Placement3D) = nil) {
	if p, ok := placement.?; ok {
		p := p
		zgx_scene_set_map(s.raw, u64(o), u32(which), rawptr(t), &p)
	} else {
		zgx_scene_set_map(s.raw, u64(o), u32(which), rawptr(t), nil)
	}
}
// The texture it draws as its `which` map (yours to release) and where it
// lies; not ok for none.
scene_map :: proc(s: ^Scene, o: Object3D, which: Map3D) -> (t: Texture, placement: Placement3D, ok: bool) {
	t = Texture(zgx_scene_map(s.raw, u64(o), u32(which), &placement))
	return t, placement, t != nil
}

// Lights.

scene_set_light :: proc(s: ^Scene, id: Light_Id, l: Light3D) {
	raw := raw_light(l)
	zgx_scene_set_light(s.raw, u64(id), &raw)
	zgx_scene_set_light_parent(s.raw, u64(id), u64(l.parent))
}
scene_remove_light :: proc(s: ^Scene, id: Light_Id) {zgx_scene_remove_light(s.raw, u64(id))}
// A point light made a spot, shining `direction` in a cone: full within
// `inner` radians, none past `outer`; `outer` 0: a point again.
scene_set_spot :: proc(s: ^Scene, id: Light_Id, direction: Vec3, inner, outer: f32) {
	direction := direction
	zgx_scene_set_spot(s.raw, u64(id), &direction, inner, outer)
}

// Textures.

// PNG or JPEG bytes decoded (lent for the call); why not, if they aren't.
decode_texture :: proc(bytes: []u8, allocator := context.temp_allocator) -> (t: Texture, error: string) {
	into := Read_Into{allocator = allocator}
	t = Texture(zgx_texture_decode(raw_data(bytes), uint(len(bytes)), read_into, &into, nil))
	return t, into.text
}
// Lets go of it: a mesh drawing it keeps it.
release_texture :: proc(t: Texture) {zgx_texture_release(rawptr(t))}
texture_size :: proc(t: Texture) -> (size: [2]u32) {
	zgx_texture_size(rawptr(t), &size)
	return
}
// A texture `width` by `height` pixels, four bytes each (sRGB red, green,
// blue and alpha, rows top to bottom; copied); why not, if there aren't
// that many.
texture_from_pixels :: proc(width, height: u32, pixels: []u8, allocator := context.temp_allocator) -> (t: Texture, error: string) {
	into := Read_Into{allocator = allocator}
	t = Texture(zgx_texture_from_pixels(width, height, raw_data(pixels), uint(len(pixels)), read_into, &into, nil))
	return t, into.text
}

// Environments.

// The studio: a soft grey room with a softbox above and in front, a strip
// light behind and a fill panel.
studio_environment :: proc() -> Environment {return Environment(zgx_environment_studio())}
// A Radiance `.hdr` file's (equirectangular), read and prefiltered off the
// main thread.
load_environment :: proc(path: string) -> Environment {return Environment(zgx_environment_load(raw_data(path), uint(len(path))))}
// A Radiance `.hdr` file's bytes (copied), decoded and prefiltered off the
// main thread.
environment_from_hdr :: proc(bytes: []u8) -> Environment {return Environment(zgx_environment_from_hdr(raw_data(bytes), uint(len(bytes))))}
// An equirectangular panorama `width` by `height`, three linear floats a
// pixel (copied), prefiltered off the main thread.
environment_from_equirect :: proc(width, height: u32, rgb: []f32) -> Environment {
	return Environment(zgx_environment_from_equirect(width, height, raw_data(rgb), uint(len(rgb))))
}
// A cube's six faces (+x, -x, +y, -y, +z, -z), each `side` square, three
// linear floats a pixel (copied), prefiltered off the main thread.
environment_from_cube :: proc(side: u32, faces: [6][]f32) -> Environment {
	at: [6][^]f32
	n := len(faces[0])
	for f, i in faces {
		at[i] = raw_data(f)
		n = min(n, len(f))
	}
	return Environment(zgx_environment_from_cube(side, &at, uint(n)))
}
environment_ready :: proc(e: Environment) -> bool {return zgx_environment_ready(rawptr(e))}
// Why it couldn't be made; not ok if it could (or isn't yet).
environment_error :: proc(e: Environment, allocator := context.temp_allocator) -> (string, bool) {
	into := Read_Into{allocator = allocator}
	ok := zgx_environment_error(rawptr(e), read_into, &into, nil)
	return into.text, ok
}
// Lets go of it: scenes it lights keep it.
release_environment :: proc(e: Environment) {zgx_environment_release(rawptr(e))}

// Models.

// A `.glb` file, or a `.gltf` and the files beside it (its buffers from
// its own directory or below), read off the main thread.
load_model :: proc(path: string) -> Model {return Model(zgx_model_load(raw_data(path), uint(len(path))))}
// A `.glb` file's bytes (or a `.gltf`'s with its buffers inline), read now
// (`model_error` says why not).
model_from_bytes :: proc(bytes: []u8) -> Model {return Model(zgx_model_from_bytes(raw_data(bytes), uint(len(bytes))))}
model_ready :: proc(m: Model) -> bool {return zgx_model_ready(rawptr(m))}
model_error :: proc(m: Model, allocator := context.temp_allocator) -> (string, bool) {
	into := Read_Into{allocator = allocator}
	ok := zgx_model_error(rawptr(m), read_into, &into, nil)
	return into.text, ok
}
// Lets go of it: scenes it's placed in keep it.
release_model :: proc(m: Model) {zgx_model_release(rawptr(m))}
// How many clips (animations) it has; -1 until it's read.
model_clips :: proc(m: Model) -> int {return int(zgx_model_clips(rawptr(m)))}
// Clip `index`'s name and length in seconds; not ok for no such clip.
model_clip_info :: proc(m: Model, index: int, allocator := context.temp_allocator) -> (name: string, seconds: f32, ok: bool) {
	if index < 0 {return}
	into := Read_Into{allocator = allocator}
	seconds = zgx_model_clip(rawptr(m), uint(index), read_into, &into, nil)
	return into.text, seconds, seconds >= 0
}
// Its box as the file has it, lowest corner and highest; not ok until it's
// read, or with nothing in it.
model_bounds :: proc(m: Model) -> (low, high: Vec3, ok: bool) {
	out: [6]f32
	ok = zgx_model_bounds(rawptr(m), &out)
	return {out[0], out[1], out[2]}, {out[3], out[4], out[5]}, ok
}
// Model `o`'s cameras (`model`'s group) where its nodes are now, for
// `scene_set_camera`; none until it's placed.
model_cameras :: proc(s: ^Scene, o: Object3D, allocator := context.temp_allocator) -> []Camera3D {
	n := zgx_scene_model_cameras(s.raw, u64(o), nil, 0)
	cameras := make([]Camera3D, n, allocator)
	zgx_scene_model_cameras(s.raw, u64(o), raw_data(cameras), n)
	return cameras
}
// Model `o`'s lights, set, turned off or removed as any; none until it's
// placed.
model_lights :: proc(s: ^Scene, o: Object3D, allocator := context.temp_allocator) -> []Light_Id {
	n := zgx_scene_model_lights(s.raw, u64(o), nil, 0)
	lights := make([]Light_Id, n, allocator)
	zgx_scene_model_lights(s.raw, u64(o), raw_data(lights), n)
	return lights
}
// The box holding triangles' positions, lowest corner and highest; zero
// for none.
triangles_bounds :: proc(t: Triangles3D) -> (low, high: Vec3) {
	if len(t.positions) < 3 {return}
	low, high = math.F32_MAX, -math.F32_MAX
	for i := 0; i + 2 < len(t.positions); i += 3 {
		p := Vec3{t.positions[i], t.positions[i + 1], t.positions[i + 2]}
		low, high = linalg.min(low, p), linalg.max(high, p)
	}
	return
}
