//! Types and traits for rendering template output.
use crate::scope::{IntoSignalLike, SignalLike, use_effect};
use js_sys::JsString;
use std::{cell::RefCell, fmt::Display, ops::Deref, rc::Rc};
use wasm_bindgen::prelude::wasm_bindgen;
use web_sys::Node;

#[wasm_bindgen(module = "/src/template/template.js")]
extern "C" {
  #[wasm_bindgen(js_name = createTextNode)]
  fn create_text_node() -> Node;

  #[wasm_bindgen(js_name = setTextContent)]
  fn set_text_content(node: &Node, text: &JsString) -> Node;
}

/// The rendered node or node collection produced by a template.
#[derive(Debug, Clone)]
pub enum TemplateNode {
  /// A single DOM node.
  Node(Node),
  /// A mutable collection of template nodes.
  Fragment(Rc<RefCell<Vec<TemplateNode>>>),
}

impl TemplateNode {
  pub(crate) fn last(&self, last_index: Option<usize>) -> Option<Node> {
    match self {
      TemplateNode::Node(node)
        if last_index == Some(0) || last_index.is_none() =>
      {
        Some(node.clone())
      }
      TemplateNode::Fragment(vec) if vec.borrow().len() > 0 => {
        let last_index = last_index.unwrap_or(vec.borrow().len() - 1);
        if last_index >= vec.borrow().len() {
          panic!("out of bounds");
        }

        for i in (0..=last_index).rev() {
          let last = &vec.borrow()[i];

          if let TemplateNode::Node(node) = last {
            return Some(node.clone());
          }

          let last_node = last.last(None);

          if last_node.is_some() {
            return last_node;
          }
        }

        None
      }
      _ => None,
    }
  }
}

impl Default for TemplateNode {
  fn default() -> Self {
    vec![].into()
  }
}

impl<'a> IntoIterator for &'a TemplateNode {
  type Item = Node;
  type IntoIter = Box<dyn Iterator<Item = Node> + 'a>;

  fn into_iter(self) -> Self::IntoIter {
    match self {
      TemplateNode::Node(node) => Box::new([node.clone()].into_iter()),
      TemplateNode::Fragment(nodes) => Box::new(
        nodes
          .borrow()
          .iter()
          .flat_map(|template_node| {
            template_node.into_iter().collect::<Vec<_>>()
          })
          .collect::<Vec<_>>()
          .into_iter(),
      ),
    }
  }
}

impl From<Node> for TemplateNode {
  fn from(node: Node) -> Self {
    TemplateNode::Node(node)
  }
}

impl From<Vec<TemplateNode>> for TemplateNode {
  fn from(template_nodes: Vec<TemplateNode>) -> Self {
    TemplateNode::Fragment(Rc::new(RefCell::new(template_nodes)))
  }
}

/// Produces DOM nodes for rendering.
pub trait Template: 'static {
  /// Builds the template's rendered node representation.
  fn build(&self) -> TemplateNode;
}

impl Template for () {
  fn build(&self) -> TemplateNode {
    TemplateNode::default()
  }
}

impl Template for Box<dyn Template> {
  fn build(&self) -> TemplateNode {
    self.deref().build()
  }
}

impl Template for Rc<dyn Template> {
  fn build(&self) -> TemplateNode {
    self.deref().build()
  }
}

macro_rules! impl_into_template_for_tuples {
  (@impl) => {};
  (@impl $( $A:ident ),+) => {
    #[allow(non_snake_case)]
    impl<$( $A, )+> Template for ($( $A, )+)
    where
      $( $A: Template, )+
    {
      fn build(&self) -> TemplateNode {
        let ($( $A, )+) = self;
        vec![$( $A.build() ),+].into()
      }
    }

    impl_into_template_for_tuples!(@next $( $A ),+);
  };
  (@next $first:ident) => {};
  (@next $first:ident, $( $tt:tt )*) => {
    impl_into_template_for_tuples!(@impl $( $tt )*);
  };
  ($( $A:ident ),*) => {
    impl_into_template_for_tuples!(@impl $( $A ),*);
  }
}

impl_into_template_for_tuples!(
  A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z
);

impl<S> Template for S
where
  S: IntoSignalLike + Clone + 'static,
  S::Target: Display,
{
  fn build(&self) -> TemplateNode {
    let node = create_text_node();
    let signal = self.clone().into_signal_like();

    use_effect({
      let node = node.clone();

      move || {
        let text_content = signal.get().to_string();
        set_text_content(&node, &text_content.into());
      }
    });

    TemplateNode::Node(node)
  }
}
