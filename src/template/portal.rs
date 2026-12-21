use super::{Template, TemplateNode};
use crate::{
  GenericSignalLike, IntoSignalLike, SignalLike,
  hooks::{use_effect, use_memo_eq},
};
use std::rc::Rc;
use wasm_bindgen::UnwrapThrowExt;
use web_sys::Node;

/// Renders template content into a separate DOM mount node.
#[derive(Clone)]
pub struct Portal {
  mount: GenericSignalLike<Node>,
  children: Rc<dyn Template>,
}

impl Portal {
  /// Creates a portal targeting `mount`.
  pub fn new(mount: impl IntoSignalLike<Target = Node>) -> Self {
    Self {
      mount: mount.into_generic_signal_like(),
      children: Rc::new(()),
    }
  }

  /// Sets the content rendered into the portal mount.
  pub fn children(mut self, children: impl Template + 'static) -> Self {
    self.children = Rc::new(children);
    self
  }
}

impl Template for Portal {
  fn build(&self) -> TemplateNode {
    let mount = self.mount.clone();
    let mount = use_memo_eq(move || mount.get().clone());
    let nodes = self.children.build();

    use_effect(move || {
      let mount = mount.get().clone();
      let nodes = nodes.clone();

      for node in &nodes {
        mount.append_child(&node).unwrap_throw();
      }

      move || {
        for node in &nodes {
          mount.remove_child(&node).unwrap_throw();
        }
      }
    });

    vec![].into()
  }
}
