---
section: changed
---
- **A text node and its accessible name hold one text** (zgx): `scene::NodeKind::Text`'s `text` and `SemanticNode::label` are a `TextStr`, one shared text cloned as a count. A text was an `Arc<str>` for the scene and a `String` copied from it for assistive technology. Both read as a `str`; code that took either as a `String` or an `Arc<str>` writes `.as_str()`, `String::from(..)` or `.into()`. `compose::text`, `Ui::label`, `SemanticNode::new` and `Scene::set_text` take what they took.
