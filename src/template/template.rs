use crate::{
  scope::{Signal, SignalLike, use_effect},
  use_signal,
};
use js_sys::JsString;
use std::fmt::Display;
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

pub trait Template: 'static {
  fn build(self) -> Signal<TemplateNode>;
}

impl Template for () {
  fn build(self) -> Signal<TemplateNode> {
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
      fn build(self) -> Signal<TemplateNode> {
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
  S: SignalLike + 'static,
  S::Target: Display,
{
  fn build(self) -> Signal<TemplateNode> {
    let node = create_text_node();

    use_effect({
      let node = node.clone();

      move || {
        let text_content = self.get().to_string().into();
        set_text_content(&node, &text_content);
      }
    });

    use_signal(TemplateNode::Node(node)).0
  }
}
