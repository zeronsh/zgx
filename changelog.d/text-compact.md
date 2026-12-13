---
section: changed
---
- **A text node and its accessible name hold one text** (zgx): `scene::NodeKind::Text`'s `text` and `SemanticNode::label` are a `TextStr`, which holds short text in itself, a literal as it is, and a long `String` as it was made, and is cloned without copying. A text was a `String` for assistive technology and a copy of it for the scene. Both read as a `str`; code that took either as a `String` or an `Arc<str>` writes `.as_str()`, `String::from(..)` or `.into()`. `compose::text`, `Ui::label`, `SemanticNode::new` and `Scene::set_text` take what they took.
