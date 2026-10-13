use super::{Portal, Template, TemplateNode, use_renderer_state};
use crate::{
  IntoSignalLike, SignalLike, h,
  scope::{GenericSignalLike, use_effect_once},
};
use js_sys::{Function, JsString};
use wasm_bindgen::{JsValue, UnwrapThrowExt, prelude::wasm_bindgen};
use web_sys::window;

#[wasm_bindgen(module = "/src/template/style.js")]
extern "C" {
  #[wasm_bindgen(js_name = useStyleSheet)]
  fn use_style_sheet(
    style_root: &JsValue,
    css: &JsString,
  ) -> Function<fn() -> JsValue>;
}

/// Renders static or reactive CSS for a component.
#[derive(Clone)]
pub struct Style {
  light: bool,
  dynamic: bool,
  css: GenericSignalLike<String>,
}

impl Style {
  /// Creates an empty dynamic stylesheet.
  pub fn new() -> Self {
    Self {
      light: false,
      dynamic: true,
      css: GenericSignalLike::source("".into()),
    }
  }

  /// Renders the stylesheet in the document head.
  pub fn light(mut self) -> Self {
    self.light = true;
    self
  }

  /// Sets static CSS content.
  pub fn static_css(mut self, css: String) -> Self {
    self.dynamic = false;
    self.css = GenericSignalLike::source(css);
    self
  }

  /// Sets reactive CSS content.
  pub fn dynamic_css(
    mut self,
    css: impl IntoSignalLike<Target = String>,
  ) -> Self {
    self.dynamic = true;
    self.css = css.into_generic_signal_like();
    self
  }
}

impl Template for Style {
  fn build(&self) -> TemplateNode {
    if self.dynamic {
      let style_el = h!(style).children(self.css.clone());

      if self.light {
        Portal::new(
          window()
            .unwrap_throw()
            .document()
            .unwrap_throw()
            .head()
            .unwrap_throw()
            .into(),
        )
        .children(style_el)
        .build()
      } else {
        style_el.build()
      }
    } else {
      let style_root = if self.light {
        window().unwrap_throw().document().unwrap_throw().into()
      } else {
        use_renderer_state()
          .get()
          .component_element
          .as_ref()
          .expect_throw("no component found")
          .shadow_root()
          .unwrap_throw()
          .into()
      };

      let css = self.css.clone();

      use_effect_once(move || {
        let cleanup = use_style_sheet(&style_root, &(&**css.get()).into());

        move || {
          cleanup.call0(&JsValue::NULL).unwrap_throw();
        }
      });

      vec![].into()
    }
  }
}
