//! What assistive technology is told that GPUI's own elements cannot say.

use gpui::{
    App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId, Pixels, Window,
};

/// Reports the element it wraps as disabled to assistive technology. GPUI's div has no such property; a control
/// drawn before its action exists is reported this way (`design/UI.md`, "Porting the draft").
///
/// The wrapped element needs an id and a role, or it is not in the accessibility tree and there is nothing to report.
pub(crate) struct Disabled<E>(E);

pub(crate) fn disabled<E: Element>(element: E) -> Disabled<E> {
    Disabled(element)
}

impl<E: Element> Element for Disabled<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        self.0.id()
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.0.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.0.request_layout(id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.0
            .prepaint(id, inspector_id, bounds, request_layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0.paint(
            id,
            inspector_id,
            bounds,
            request_layout,
            prepaint,
            window,
            cx,
        );
    }

    fn a11y_role(&self) -> Option<accesskit::Role> {
        self.0.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        self.0.write_a11y_info(node);
        node.set_disabled();
    }

    fn a11y_synthetic_children(
        &mut self,
        prepaint: &mut Self::PrepaintState,
        builder: &mut gpui::A11ySubtreeBuilder,
    ) {
        self.0.a11y_synthetic_children(prepaint, builder);
    }
}

#[cfg(test)]
mod tests {
    use gpui::{
        Context, InteractiveElement, IntoElement, ParentElement, Render, Role,
        StatefulInteractiveElement, TestAppContext, Window, div,
    };
    use serde_json::Value;

    use super::*;

    fn probe() -> impl Element {
        div().id("probe").role(Role::Button).aria_label("Probe")
    }

    struct Probe;

    impl Render for Probe {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div().child(disabled(probe()))
        }
    }

    /// GPUI's test platform drops the tree it is sent and its JSON dump leaves out the disabled flag, so the flag is
    /// read from the node the element writes, and the tree shows that the wrapper kept the element in it.
    #[gpui::test]
    fn a_disabled_element_is_reported_disabled(cx: &mut TestAppContext) {
        let mut node = accesskit::Node::new(Role::Button);
        disabled(probe()).write_a11y_info(&mut node);
        assert!(node.is_disabled());
        assert_eq!(node.label(), Some("Probe"));
        let mut enabled = accesskit::Node::new(Role::Button);
        probe().write_a11y_info(&mut enabled);
        assert!(!enabled.is_disabled(), "the flag comes from the wrapper");

        let (_probe, window) = cx.add_window_view(|_, _| Probe);
        window.simulate_accessibility_activation();
        window.run_until_parked();
        let tree: Value = serde_json::from_str(
            &window
                .update(|window, _| window.debug_a11y_tree_json())
                .expect("the tree is dumped"),
        )
        .expect("the dump is JSON");
        let aria = &tree["nodes"]
            .as_object()
            .expect("the dump has nodes")
            .values()
            .find(|node| node["element_id"] == "Name(\"probe\")")
            .expect("the wrapped element stays in the tree")["aria"];
        assert_eq!(aria["role"], "Button");
        assert_eq!(aria["label"], "Probe");
    }
}
