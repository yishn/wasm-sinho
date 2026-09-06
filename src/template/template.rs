use crate::{
  scope::{IntoSignalLike, Signal, SignalLike, use_effect},
  use_signal,
};
use js_sys::JsString;
use std::{borrow::Borrow, ops::Deref};
use wasm_bindgen::prelude::wasm_bindgen;
use web_sys::Node;

#[wasm_bindgen(module = "/src/template/template.js")]
extern "C" {
  #[wasm_bindgen(js_name = createTextNode)]
  fn create_text_node() -> Node;

  #[wasm_bindgen(js_name = setTextContent)]
  fn set_text_content(node: &Node, text: &JsString) -> Node;
}

#[derive(Debug, Clone)]
pub enum TemplateNode {
  Node(Node),
  Fragment(Vec<Signal<TemplateNode>>),
}

impl TemplateNode {
  pub(crate) fn last(&self, last_index: Option<usize>) -> Option<Node> {
    match self {
      TemplateNode::Node(node)
        if last_index == Some(0) || last_index.is_none() =>
      {
        Some(node.clone())
      }
      TemplateNode::Fragment(vec) => {
        let last_index = last_index.unwrap_or(vec.len() - 1);
        if last_index >= vec.len() {
          panic!("out of bounds");
        }

        for i in (0..=last_index).rev() {
          let last = &vec[i];

          if let TemplateNode::Node(node) = &*last.get() {
            return Some(node.clone());
          }

          let last_node = last.get().last(None);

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

impl<'a> IntoIterator for &'a TemplateNode {
  type Item = Node;
  type IntoIter = Box<dyn Iterator<Item = Node> + 'a>;

  fn into_iter(self) -> Self::IntoIter {
    match self {
      TemplateNode::Node(node) => Box::new([node.clone()].into_iter()),
      TemplateNode::Fragment(template_nodes) => {
        Box::new(template_nodes.iter().flat_map(|template_node| {
          template_node.get().into_iter().collect::<Vec<_>>()
        }))
      }
    }
  }
}

impl From<Node> for TemplateNode {
  fn from(node: Node) -> Self {
    TemplateNode::Node(node)
  }
}

impl From<Vec<Signal<TemplateNode>>> for TemplateNode {
  fn from(template_nodes: Vec<Signal<TemplateNode>>) -> Self {
    TemplateNode::Fragment(template_nodes)
  }
}

pub trait Template: 'static {
  fn build(&self) -> Signal<TemplateNode>;
}

impl Template for () {
  fn build(&self) -> Signal<TemplateNode> {
    use_signal(TemplateNode::Fragment(vec![])).0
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
      fn build(&self) -> Signal<TemplateNode> {
        let ($( $A, )+) = self;
        use_signal(TemplateNode::Fragment(vec![$( $A.build() ),+])).0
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
  S::Target: Borrow<str>,
{
  fn build(&self) -> Signal<TemplateNode> {
    let node = create_text_node();
    let signal = self.clone().into_signal_like();

    use_effect({
      let node = node.clone();

      move || {
        let text_content = signal.get().deref().borrow().into();
        set_text_content(&node, &text_content);
      }
    });

    use_signal(TemplateNode::Node(node)).0
  }
}
