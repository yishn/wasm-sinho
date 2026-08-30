use super::{IntoTemplate, Template};
use crate::scope::{SignalLike, use_effect};
use js_sys::JsString;
use wasm_bindgen::{JsValue, prelude::wasm_bindgen};
use web_sys::Node;

#[wasm_bindgen(module = "/src/template/create_element.js")]
extern "C" {
  #[wasm_bindgen(js_name = setStyle)]
  fn set_style(node: &Node, key: JsString, value: JsValue);

  #[wasm_bindgen(js_name = setProp)]
  fn set_prop(node: &Node, name: &JsString, value: &JsValue, heuristic: bool);
}

pub struct ElementBuilder {
  create_element: Box<dyn FnOnce() -> Node>,
  update_element: Box<dyn FnOnce(&Node)>,
  set_prop_heuristic: bool,
}

impl ElementBuilder {
  pub fn set(
    mut self,
    prop: impl Into<JsString>,
    value: impl SignalLike<Target = JsValue> + 'static,
  ) -> Self {
    let update_element = self.update_element;
    let prop = prop.into();

    self.update_element = Box::new(move |node| {
      update_element(node);

      let node = node.clone();
      let prop = prop.clone();

      use_effect(move || {
        set_prop(&node, &prop, &*value.get(), self.set_prop_heuristic);
      });
    });
    self
  }
}

impl IntoTemplate for ElementBuilder {
  fn into_template(self) -> Template {
    Template::Node(Box::new(move || {
      let node = (self.create_element)();
      (self.update_element)(&node);
      node
    }))
  }
}
