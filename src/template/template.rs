use crate::{
  Source,
  scope::{SignalLike, use_effect},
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

pub enum Template {
  Fragment(Vec<Template>),
  Node(Box<dyn FnOnce() -> Node>),
}

impl Template {
  pub fn build(self) -> Vec<Node> {
    match self {
      Template::Fragment(templates) => {
        templates.into_iter().flat_map(|t| t.build()).collect()
      }
      Template::Node(f) => vec![f()],
    }
  }
}

impl IntoIterator for Template {
  type Item = Box<dyn FnOnce() -> Node>;
  type IntoIter = Box<dyn Iterator<Item = Box<dyn FnOnce() -> Node>>>;

  fn into_iter(self) -> Self::IntoIter {
    match self {
      Template::Fragment(list) => {
        Box::new(list.into_iter().flat_map(|template| template.into_iter()))
      }
      Template::Node(f) => Box::new(Some(f).into_iter()),
    }
  }
}

pub trait IntoTemplate {
  fn into_template(self) -> Template;
}

impl IntoTemplate for Template {
  fn into_template(self) -> Template {
    self
  }
}

macro_rules! impl_into_template_for_tuples {
  (@impl) => {};
  (@impl $( $A:ident ),+) => {
    #[allow(non_snake_case)]
    impl<$( $A, )+> IntoTemplate for ($( $A, )+)
    where
      $( $A: IntoTemplate, )+
    {
      fn into_template(self) -> Template {
        let ($( $A, )+) = self;
        Template::Fragment(vec![$( $A.into_template(), )+])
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

impl<S> IntoTemplate for S
where
  S: SignalLike + 'static,
  S::Target: Display,
{
  fn into_template(self) -> Template {
    Template::Node(Box::new(|| {
      let node = create_text_node();

      use_effect({
        let node = node.clone();

        move || {
          let text_content = self.get().to_string().into();
          set_text_content(&node, &text_content);
        }
      });

      node
    }))
  }
}

impl<'a> IntoTemplate for &'a str {
  fn into_template(self) -> Template {
    Source(self.to_string()).into_template()
  }
}

macro_rules! impl_into_template_for_display {
  { $( $T:ty ),* $(,)? } => {
    $(
      impl IntoTemplate for $T
      where
        $T: 'static
      {
        fn into_template(self) -> Template {
          Source(self).into_template()
        }
      }
    )*
  };
}

// Implement `IntoTemplate` for as many `Display` types as possible
impl_into_template_for_display! {
  String, JsString,
  f32, f64,
  i8, i16, i32, i64, i128, isize,
  u8, u16, u32, u64, u128, usize,
}
