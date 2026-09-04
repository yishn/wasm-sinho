use crate::SignalLike;
use js_sys::JsString;
use wasm_bindgen::{JsValue, prelude::wasm_bindgen};
use web_sys::Node;

#[wasm_bindgen(module = "/src/template/element_builder.js")]
extern "C" {
  #[wasm_bindgen(js_name = "setStyle")]
  fn set_style(element: &Node, style: &JsString, value: &JsValue);
}

pub trait StyleValue {
  fn to_js(&self) -> JsValue;
}

impl StyleValue for String {
  fn to_js(&self) -> JsValue {
    self.into()
  }
}

macro_rules! impl_style_value_for_numbers {
  ($( $T:ty ),* $(,)?) => {
    $(
      impl StyleValue for $T {
        fn to_js(&self) -> JsValue {
          (*self).into()
        }
      }
    )*
  };
}

impl_style_value_for_numbers! {
  f32, f64,
  i8, i16, i32, i64, i128, isize,
  u8, u16, u32, u64, u128, usize,
}

#[derive(Default)]
pub struct Style {
  pub(super) element_updaters: Vec<Box<dyn FnOnce(&Node)>>,
}

impl Style {
  pub fn new() -> Self {
    Self::default()
  }

  pub fn set<T>(
    mut self,
    style: impl Into<JsString> + 'static,
    value: impl SignalLike<Target = T> + 'static,
  ) -> Self
  where
    T: StyleValue + 'static,
  {
    self.element_updaters.push(Box::new(move |node| {
      set_style(node, &style.into(), &value.get().to_js());
    }));
    self
  }
}
