use super::Prop;
use crate::signals::SignalLike;
use js_sys::JsString;
use std::ops::Deref;
use wasm_bindgen::prelude::wasm_bindgen;
use web_sys::HtmlElement;

#[wasm_bindgen(module = "/src/component/prop.js")]
extern "C" {
  #[wasm_bindgen(js_name = "snakeCaseToCamelCase")]
  fn snake_case_to_camel_case(input: &JsString) -> JsString;

  #[wasm_bindgen(js_name = "snakeCaseToKebabCase")]
  fn snake_case_to_kebab_case(input: &JsString) -> JsString;
}

pub trait Setup {
  fn setup(&self, rust_name: &JsString, html_element: &HtmlElement);
}

impl<T> Setup for Prop<T>
where
  T: 'static,
{
  fn setup(&self, rust_name: &JsString, html_element: &HtmlElement) {
    if self.js_name.get().is_none() {
      self.js_name.set(Some(snake_case_to_camel_case(rust_name)));
    }

    let rust_name = rust_name.clone();

    self.attr.1.update_mut(move |attr| {
      if let Some(attr) = attr
        && attr.name.is_none()
      {
        attr.name = Some(snake_case_to_kebab_case(&rust_name));
      }
    });
  }
}
