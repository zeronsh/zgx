//! Opacity groups, as CSS's does: a translucent node over content that
//! overlaps paints as a layer (`PaintItem::isolated`) composited once, and
//! where nothing it paints overlaps, each part takes its opacity, with no
//! layer.
use zgx::scene::{
    Color, Effects, Insets, Layout, NodeId, NodeKind, PaintItem, QuadStyle, Scene, Style, Transform,
};

const RED: Color = Color(220, 38, 38, 255);
const BLUE: Color = Color(37, 99, 235, 255);

/// A box `size` square at (`left`, `top`) in its parent.
fn placed(left: f32, top: f32, size: f32) -> Style {
    Style {
        absolute: true,
        width: Some(size),
        height: Some(size),
        margin: Insets {
            left,
            top,
            ..Insets::default()
        },
        ..Style::default()
    }
}
fn faded(opacity: f32) -> Effects {
    Effects {
        opacity,
        ..Effects::default()
    }
}
/// A 110-point container at (10, 10) holding two 70-point squares, the
/// second at (`second`, `second`): they overlap below 70.
fn pair(second: f32) -> (Scene, NodeId, [NodeId; 2]) {
    let mut scene = Scene::new(240., 130.);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    let group = scene.append(
        scene.root(),
        NodeKind::Container(Layout::Overlay),
        placed(10., 10., 110.),
    );
    let a = scene.append(group, NodeKind::Rect(RED), placed(0., 0., 70.));
    let b = scene.append(group, NodeKind::Rect(BLUE), placed(second, second, 70.));
    scene.flush();
    (scene, group, [a, b])
}
/// `id`'s item as the window's paint walk yields it, a layer's included.
fn item(scene: &Scene, id: NodeId) -> Option<PaintItem<'_>> {
    scene
        .layer_items(None)
        .into_iter()
        .find(|item| item.id == id)
}
/// A box filled with `fill`, holding what it holds as an overlay.
fn filled(fill: Color) -> NodeKind {
    NodeKind::Panel {
        layout: Layout::Overlay,
        quad: QuadStyle {
            fill,
            ..QuadStyle::default()
        },
    }
}

#[test]
fn translucent_over_overlapping_children_paints_one_group() {
    let (mut scene, group, [a, b]) = pair(40.);
    scene.set_effects(group, faded(0.5));
    scene.flush();
    assert!(scene.is_layer(group) && scene.is_grouped(group));
    assert!(
        !scene.is_isolated(group),
        "grouped, not isolated by the app"
    );
    let layer = item(&scene, group).expect("its layer paints");
    assert!(layer.isolated);
    assert_eq!(layer.effects.opacity, 0.5);
    // Inside the layer each square paints whole: the group's opacity once.
    let inside = scene.layer_items(Some(group));
    for id in [a, b] {
        let square = inside.iter().find(|item| item.id == id).unwrap();
        assert_eq!(square.effects.opacity, 1.);
    }
    assert!(
        item(&scene, a).is_none(),
        "the window paints the layer alone"
    );
}

#[test]
fn children_apart_keep_their_own_opacity_and_no_layer() {
    let (mut scene, group, [a, b]) = pair(70.);
    scene.set_effects(group, faded(0.5));
    scene.flush();
    assert!(
        !scene.is_layer(group),
        "squares touching at a corner overlap nowhere"
    );
    assert!(!item(&scene, group).unwrap().isolated);
    for id in [a, b] {
        assert_eq!(item(&scene, id).unwrap().effects.opacity, 0.5);
    }
}

#[test]
fn a_translucent_leaf_is_no_layer() {
    let (mut scene, _, [a, _]) = pair(70.);
    scene.set_effects(a, faded(0.4));
    scene.flush();
    assert!(!scene.is_layer(a));
    assert_eq!(item(&scene, a).unwrap().effects.opacity, 0.4);
}

#[test]
fn a_box_under_its_child_groups() {
    let mut scene = Scene::new(200., 100.);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    let card = scene.append(scene.root(), filled(RED), placed(0., 0., 80.));
    let label = scene.append(card, NodeKind::Rect(BLUE), placed(10., 10., 20.));
    scene.set_effects(card, faded(0.45));
    scene.flush();
    assert!(scene.is_layer(card), "its fill under its child overlaps it");
    assert!(item(&scene, label).is_none());
    // A clear box holding the same child paints nothing under it.
    let other = scene.append(
        scene.root(),
        filled(Color(0, 0, 0, 0)),
        placed(100., 0., 80.),
    );
    scene.append(other, NodeKind::Rect(BLUE), placed(10., 10., 20.));
    scene.set_effects(other, faded(0.45));
    scene.flush();
    assert!(!scene.is_layer(other));
}

#[test]
fn children_moving_into_each_other_group_and_opaque_again_ungroups() {
    let (mut scene, group, [_, b]) = pair(70.);
    scene.set_effects(group, faded(0.5));
    scene.flush();
    assert!(!scene.is_layer(group));
    // A translation moves the second square onto the first.
    scene.set_transform(b, Transform { x: -20., y: -20. });
    scene.flush();
    assert!(scene.is_layer(group), "overlapping now");
    // Apart again, it stays a group while translucent: either paints right.
    scene.set_transform(b, Transform::default());
    scene.flush();
    assert!(scene.is_layer(group));
    // Opaque, its parts paint as any, with no layer.
    scene.set_effects(group, faded(1.));
    scene.flush();
    assert!(!scene.is_layer(group));
    assert!(!item(&scene, group).unwrap().isolated);
}

#[test]
fn a_child_added_over_another_groups() {
    let (mut scene, group, _) = pair(70.);
    scene.set_effects(group, faded(0.5));
    scene.flush();
    assert!(!scene.is_layer(group));
    scene.append(group, NodeKind::Rect(BLUE), placed(30., 30., 20.));
    scene.flush();
    assert!(scene.is_layer(group));
}

#[test]
fn deeper_overlap_groups_and_a_layer_inside_paints_as_one() {
    let mut scene = Scene::new(240., 130.);
    let outer = scene.append(
        scene.root(),
        NodeKind::Container(Layout::Overlay),
        placed(0., 0., 200.),
    );
    let inner = scene.append(
        outer,
        NodeKind::Container(Layout::Overlay),
        placed(0., 0., 110.),
    );
    scene.append(inner, NodeKind::Rect(RED), placed(0., 0., 70.));
    scene.append(inner, NodeKind::Rect(BLUE), placed(40., 40., 70.));
    scene.set_effects(outer, faded(0.5));
    scene.flush();
    assert!(scene.is_layer(outer), "its grandchildren overlap");
    // Isolated, the inner pair paints as one picture inside the outer.
    scene.set_effects(outer, faded(1.));
    scene.flush();
    scene.set_isolated(inner, true);
    scene.set_effects(outer, faded(0.5));
    scene.flush();
    assert!(!scene.is_layer(outer));
}

#[test]
fn isolation_cleared_on_a_translucent_group_keeps_it_grouped() {
    let (mut scene, group, _) = pair(40.);
    scene.set_isolated(group, true);
    scene.set_effects(group, faded(0.5));
    scene.flush();
    assert!(scene.is_isolated(group));
    scene.set_isolated(group, false);
    scene.flush();
    assert!(!scene.is_isolated(group));
    assert!(scene.is_layer(group), "its squares overlap");
    // And the other way: isolated while grouped, it stays a layer opaque.
    scene.set_isolated(group, true);
    scene.set_effects(group, faded(1.));
    scene.flush();
    assert!(scene.is_layer(group) && scene.is_isolated(group));
}

#[test]
fn removed_translucent_nodes_leave_no_walks_behind() {
    let (mut scene, group, _) = pair(40.);
    scene.set_effects(group, faded(0.5));
    scene.flush();
    assert!(scene.is_layer(group));
    scene.remove(group);
    scene.flush();
    assert_eq!(scene.isolated_nodes().count(), 0);
}

#[test]
fn invisible_is_no_layer_and_fading_in_groups() {
    let (mut scene, group, _) = pair(40.);
    scene.set_effects(group, faded(0.));
    scene.flush();
    assert!(!scene.is_layer(group), "it paints nothing");
    scene.set_effects(group, faded(0.3));
    scene.flush();
    assert!(scene.is_layer(group));
    scene.set_effects(group, faded(0.));
    scene.flush();
    assert!(!scene.is_layer(group));
}

#[test]
fn a_deeper_move_into_overlap_groups() {
    let mut scene = Scene::new(240., 130.);
    let outer = scene.append(
        scene.root(),
        NodeKind::Container(Layout::Overlay),
        placed(0., 0., 200.),
    );
    let inner = scene.append(
        outer,
        NodeKind::Container(Layout::Overlay),
        placed(0., 0., 200.),
    );
    scene.append(inner, NodeKind::Rect(RED), placed(0., 0., 70.));
    let b = scene.append(inner, NodeKind::Rect(BLUE), placed(100., 0., 70.));
    scene.set_effects(outer, faded(0.5));
    scene.flush();
    assert!(!scene.is_layer(outer));
    // Layout moves the grandchild onto its sibling.
    scene.set_style(b, placed(40., 0., 70.));
    scene.flush();
    assert!(scene.is_layer(outer), "a change two levels down reaches it");
}

#[test]
fn a_translucent_box_given_overlapping_children_groups() {
    let mut scene = Scene::new(240., 130.);
    let group = scene.append(
        scene.root(),
        NodeKind::Container(Layout::Overlay),
        placed(10., 10., 110.),
    );
    scene.set_effects(group, faded(0.5));
    scene.flush();
    assert!(!scene.is_layer(group), "it holds nothing");
    scene.append(group, NodeKind::Rect(RED), placed(0., 0., 70.));
    scene.flush();
    assert!(!scene.is_layer(group), "one square overlaps nothing");
    scene.append(group, NodeKind::Rect(BLUE), placed(40., 40., 70.));
    scene.flush();
    assert!(scene.is_layer(group));
}

#[test]
fn a_group_whose_children_all_go_holds_nothing_and_takes_one_again() {
    let (mut scene, group, [a, b]) = pair(70.);
    scene.set_effects(group, faded(0.5));
    scene.flush();
    scene.remove(a);
    scene.remove(b);
    scene.flush();
    assert!(!scene.is_layer(group));
    scene.append(group, NodeKind::Rect(RED), placed(0., 0., 70.));
    scene.append(group, NodeKind::Rect(BLUE), placed(40., 40., 70.));
    scene.flush();
    assert!(scene.is_layer(group));
}

#[test]
fn many_fades_in_one_frame_each_settle() {
    let mut scene = Scene::new(800., 800.);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    // More than a flush notes one by one: each settles all the same.
    let groups: Vec<NodeId> = (0..40)
        .map(|at| {
            let group = scene.append(
                scene.root(),
                NodeKind::Container(Layout::Overlay),
                placed((at % 8) as f32 * 100., (at / 8) as f32 * 100., 90.),
            );
            scene.append(group, NodeKind::Rect(RED), placed(0., 0., 50.));
            scene.append(group, NodeKind::Rect(BLUE), placed(30., 30., 50.));
            group
        })
        .collect();
    scene.flush();
    for &group in &groups {
        scene.set_effects(group, faded(0.5));
    }
    scene.flush();
    assert!(groups.iter().all(|&group| scene.is_layer(group)));
    // Every other one opaque again; one there and back in the frame.
    for &group in groups.iter().step_by(2) {
        scene.set_effects(group, faded(1.));
    }
    scene.set_effects(groups[1], faded(1.));
    scene.set_effects(groups[1], faded(0.6));
    scene.flush();
    for (at, &group) in groups.iter().enumerate() {
        assert_eq!(scene.is_layer(group), at % 2 == 1, "group {at}");
    }
}

#[test]
fn a_fade_there_and_back_in_one_frame_is_as_it_ends() {
    let (mut scene, group, _) = pair(40.);
    scene.set_effects(group, faded(0.5));
    scene.set_effects(group, faded(1.));
    scene.flush();
    assert!(!scene.is_layer(group));
    scene.set_effects(group, faded(0.));
    scene.set_effects(group, faded(0.7));
    scene.flush();
    assert!(scene.is_layer(group));
}

#[test]
fn a_box_growing_under_what_it_holds_groups() {
    let mut scene = Scene::new(300., 100.);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    let card = scene.append(scene.root(), filled(RED), placed(0., 0., 80.));
    // Beside its box, not over it: nothing overlaps.
    scene.append(card, NodeKind::Rect(BLUE), placed(100., 10., 20.));
    scene.set_effects(card, faded(0.5));
    scene.flush();
    assert!(!scene.is_layer(card));
    // Its own box grows under the child, which stays where it is.
    scene.set_style(card, placed(0., 0., 150.));
    scene.flush();
    assert!(scene.is_layer(card), "its fill under its child now");
}

#[test]
fn a_clear_box_filled_in_place_under_what_it_holds_groups() {
    let mut scene = Scene::new(300., 100.);
    scene.set_kind(scene.root(), NodeKind::Container(Layout::Overlay));
    let card = scene.append(scene.root(), filled(Color(0, 0, 0, 0)), placed(0., 0., 80.));
    scene.append(card, NodeKind::Rect(BLUE), placed(10., 10., 20.));
    let beside = scene.append(scene.root(), NodeKind::Rect(RED), placed(100., 0., 20.));
    scene.set_effects(card, faded(0.5));
    scene.flush();
    assert!(!scene.is_layer(card), "a clear box paints nothing under it");
    // Laid out again as what's beside it changes, nothing of it changing.
    for size in [30., 40.] {
        scene.set_style(beside, placed(100., 0., size));
        scene.flush();
        assert!(!scene.is_layer(card));
    }
    // Filled where it is: the same box, and what it holds as it was.
    scene.set_kind(card, filled(RED));
    scene.flush();
    assert!(scene.is_layer(card), "its fill under its child now");
}

#[test]
fn a_group_repaints_its_layer_for_what_it_holds_not_for_its_own_fade() {
    let mut scene = Scene::new(240., 130.);
    let group = scene.append(
        scene.root(),
        NodeKind::Container(Layout::Overlay),
        placed(0., 0., 200.),
    );
    let inner = scene.append(
        group,
        NodeKind::Container(Layout::Overlay),
        placed(0., 0., 200.),
    );
    let a = scene.append(inner, NodeKind::Rect(RED), placed(0., 0., 70.));
    scene.append(inner, NodeKind::Rect(BLUE), placed(40., 40., 70.));
    scene.set_effects(group, faded(0.5));
    scene.flush();
    assert!(scene.is_grouped(group));
    let mut revision = scene.layer_revision(group);
    // Its own fade or move composites the same layer.
    scene.set_effects(group, faded(0.6));
    scene.set_transform(group, Transform { x: 5., y: 0. });
    scene.flush();
    assert_eq!(scene.layer_revision(group), revision);
    // A grandchild's colour, then its place, paints it anew, each frame.
    scene.set_kind(a, NodeKind::Rect(BLUE));
    scene.flush();
    assert_ne!(scene.layer_revision(group), revision);
    revision = scene.layer_revision(group);
    scene.set_transform(a, Transform { x: 3., y: 3. });
    scene.flush();
    assert_ne!(scene.layer_revision(group), revision);
    revision = scene.layer_revision(group);
    scene.flush();
    assert_eq!(scene.layer_revision(group), revision, "nothing changed");
    // A group made inside it changes its pixels too.
    scene.set_effects(inner, faded(0.5));
    scene.flush();
    assert!(scene.is_grouped(inner));
    assert_ne!(scene.layer_revision(group), revision);
}

/// A blended node in a translucent one mixes with what the group holds,
/// as CSS's opacity isolates it: a group though nothing overlaps, its
/// child alone in it; and where a blend is set later, two levels down.
#[test]
fn a_blended_node_inside_makes_a_group() {
    use zgx::scene::BlendMode;
    let (mut scene, group, [a, b]) = pair(100.);
    scene.set_effects(group, faded(0.5));
    scene.flush();
    assert!(!scene.is_layer(group), "apart: no layer");
    scene.set_blend(b, BlendMode::Multiply);
    scene.flush();
    assert!(
        scene.is_layer(group) && scene.is_grouped(group),
        "a blended child groups it"
    );
    assert!(item(&scene, group).unwrap().isolated);
    assert!(
        item(&scene, a).is_none(),
        "the window paints the layer alone"
    );

    let mut scene = Scene::new(240., 130.);
    let outer = scene.append(
        scene.root(),
        NodeKind::Container(Layout::Overlay),
        placed(0., 0., 200.),
    );
    let inner = scene.append(
        outer,
        NodeKind::Container(Layout::Overlay),
        placed(0., 0., 200.),
    );
    let lone = scene.append(inner, NodeKind::Rect(RED), placed(0., 0., 70.));
    scene.set_effects(outer, faded(0.5));
    scene.flush();
    assert!(!scene.is_layer(outer));
    scene.set_blend(lone, BlendMode::Screen);
    scene.flush();
    assert!(scene.is_layer(outer), "a blend two levels down reaches it");
    scene.set_effects(outer, faded(1.));
    scene.flush();
    assert!(!scene.is_layer(outer), "opaque again: no group");
}

/// A colour filter (`Effects::color_matrix`) over a blended node isolates
/// it, as CSS's filter does: a group though it's opaque and nothing
/// overlaps, the blend mixing with what it holds and the filter taking
/// the group's colours. The blend gone, so is the group; a layer between
/// bounds the blend itself, so the filtered node above stays as it was.
#[test]
fn a_colour_filter_over_a_blended_node_makes_a_group() {
    use zgx::scene::BlendMode;
    let (mut scene, group, [_, b]) = pair(100.);
    let dimmed = Effects {
        brightness: 0.8,
        ..Effects::default()
    };
    scene.set_effects(group, dimmed);
    scene.flush();
    assert!(!scene.is_layer(group), "a filter alone: per part, no layer");
    scene.set_blend(b, BlendMode::Multiply);
    scene.flush();
    assert!(scene.is_layer(group) && scene.is_grouped(group));
    assert!(item(&scene, group).unwrap().isolated);
    scene.set_blend(b, BlendMode::Normal);
    scene.flush();
    assert!(!scene.is_layer(group), "no blend inside: no group");
    // The blend set again, then the filter taken away.
    scene.set_blend(b, BlendMode::Screen);
    scene.flush();
    assert!(scene.is_layer(group));
    scene.set_effects(group, Effects::default());
    scene.flush();
    assert!(!scene.is_layer(group), "no filter: no group");

    let (mut scene, group, [a, _]) = pair(100.);
    scene.set_effects(group, dimmed);
    scene.set_isolated(a, true);
    let inner = scene.append(a, NodeKind::Rect(BLUE), placed(0., 0., 10.));
    scene.set_blend(inner, BlendMode::Multiply);
    scene.flush();
    assert!(!scene.is_layer(group), "an isolated child bounds the blend");
}

/// A backdrop blur or a layer shader reading the backdrop reads what the
/// group holds under it, as CSS's backdrop root: a translucent or
/// colour-filtered node above it groups, though nothing overlaps; set
/// first or later. The reader gone, a filtered node's group goes.
#[test]
fn a_backdrop_read_under_a_translucent_or_filtered_node_groups() {
    let blurred = Effects {
        blur_radius: 6.,
        ..Effects::default()
    };
    let (mut scene, group, [_, b]) = pair(100.);
    scene.set_effects(b, blurred);
    scene.set_effects(group, faded(0.8));
    scene.flush();
    assert!(scene.is_grouped(group), "a backdrop blur inside groups it");

    let (mut scene, group, [_, b]) = pair(100.);
    scene.set_effects(group, faded(0.8));
    scene.flush();
    assert!(!scene.is_layer(group));
    scene.set_effects(b, blurred);
    scene.flush();
    assert!(scene.is_grouped(group), "a backdrop blur added groups it");

    let reading = zgx::decoration::FillShader::new(
        "fn layer(input: LayerInput) -> vec4<f32> {
    return mix(zgx_backdrop(input.p), input.color, 0.5);
}",
        None,
    );
    assert!(reading.reads_backdrop());
    let (mut scene, group, [a, _]) = pair(100.);
    scene.set_effects(group, faded(0.8));
    scene.flush();
    scene.set_layer_shader(a, Some(reading));
    scene.flush();
    assert!(scene.is_grouped(group), "a backdrop read added groups it");

    let (mut scene, group, [_, b]) = pair(100.);
    scene.set_effects(
        group,
        Effects {
            brightness: 0.8,
            ..Effects::default()
        },
    );
    scene.flush();
    assert!(!scene.is_layer(group), "a filter alone: per part, no layer");
    scene.set_effects(b, blurred);
    scene.flush();
    assert!(
        scene.is_grouped(group),
        "a filter over a backdrop blur groups"
    );
    scene.set_effects(b, Effects::default());
    scene.flush();
    assert!(!scene.is_layer(group), "no backdrop read inside: no group");
}
