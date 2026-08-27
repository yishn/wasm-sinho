use super::Props;
use web_sys::{HtmlElement, Node};

pub enum Template {
  Fragment(Vec<Template>),
  Node(Box<dyn FnOnce() -> Node>),
}

impl Template {
  pub fn build(self, html_element: &HtmlElement) -> Vec<Node> {
    match self {
      Template::Fragment(templates) => templates
        .into_iter()
        .flat_map(|t| t.build(html_element))
        .collect(),
      Template::Node(f) => vec![f()],
    }
  }
}

pub trait Component: Props {
  fn tag_name() -> &'static str;

  fn render(self, html_element: &HtmlElement) -> impl IntoTemplate;
}

pub trait IntoTemplate {
  fn into_template(self) -> Template;
}

impl IntoTemplate for Template {
  fn into_template(self) -> Template {
    self
  }
}

impl IntoTemplate for Node {
  fn into_template(self) -> Template {
    Template::Node(Box::new(move || self))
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
