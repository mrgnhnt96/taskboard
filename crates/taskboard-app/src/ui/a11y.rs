//! The accessibility tree: what VoiceOver reads and Slate drives by. GPUI puts an element in it
//! when it has both an element id and a role; `node` gives it the role, its label and an
//! accessibility id taken from its element id, so the id a drive names is the one in the code.
use gpui_kit::*;

/// The id outside the process for an element id: its text (`side-goal-3`, `nav-needs`).
pub fn id_of(id: &ElementId) -> SharedString {
    match id {
        ElementId::Name(name) => name.clone(),
        other => other.to_string().into(),
    }
}

pub trait Node: StatefulInteractiveElement + Sized {
    /// This element as a node: a role, a label, and its element id as its accessibility id.
    fn node(mut self, role: Role, label: impl Into<SharedString>) -> Self {
        let id = self.interactivity().element_id.as_ref().map(id_of);
        let el = self.role(role).aria_label(label);
        match id {
            Some(id) => el.accessibility_id(id),
            None => el,
        }
    }
}

impl<E: StatefulInteractiveElement> Node for E {}

#[cfg(test)]
mod tests {
    use super::id_of;
    use gpui_kit::ElementId;

    #[test]
    fn named_ids_keep_their_text() {
        assert_eq!(id_of(&ElementId::Name("nav-needs".into())), "nav-needs");
        assert_eq!(id_of(&ElementId::NamedInteger("row".into(), 3)), "row-3");
    }
}
