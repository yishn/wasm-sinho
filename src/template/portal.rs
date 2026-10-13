use super::{Template, TemplateNode};
use crate::scope::use_effect_once;
use std::rc::Rc;
use wasm_bindgen::UnwrapThrowExt;
use web_sys::Node;

/// Renders template content into a separate DOM mount node.
#[derive(Clone)]
pub struct Portal {
  mount: Node,
  children: Rc<dyn Template>,
}

impl Portal {
  /// Creates a portal targeting `mount`.
  pub fn new(mount: Node) -> Self {
    Self {
      mount,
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
    let nodes = self.children.build();

    use_effect_once(|| {
      for node in &nodes {
        self.mount.append_child(&node).unwrap_throw();
      }

      let nodes = nodes.clone();
      let mount = self.mount.clone();

      move || {
        for node in &nodes {
          mount.remove_child(&node).unwrap_throw();
        }
      }
    });

    vec![].into()
  }
}
