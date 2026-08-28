use super::Props;
use crate::{
  renderer::IntoTemplate,
  scope::{ScopeHandle, use_subscope},
};
use js_sys::{Array, Function};
use std::{any::type_name, cell::RefCell};
use wasm_bindgen::{
  JsCast, JsValue, UnwrapThrowExt,
  prelude::{Closure, wasm_bindgen},
};
use web_sys::HtmlElement;

#[wasm_bindgen(module = "/src/component/component.js")]
extern "C" {
  #[wasm_bindgen(js_name = "createComponent")]
  fn _create_component(
    name: &str,
    props: &dyn Fn() -> Array,
    on_setup: &mut dyn FnMut(HtmlElement) -> JsValue,
    on_mount: &mut dyn FnMut(HtmlElement) -> JsValue,
  ) -> HtmlElement;
}

pub trait Component: Props {
  fn tag_name() -> &'static str;

  fn render(self, html_element: &HtmlElement) -> impl IntoTemplate;
}

#[wasm_bindgen]
struct ComponentHandle(ScopeHandle);

pub(super) fn create_component<C>(
  f: impl FnOnce() -> C + 'static,
) -> HtmlElement
where
  C: Component,
{
  let component = RefCell::new(None);
  let mut on_setup = Some(|html_element| {
    let (_component, handle) = use_subscope(|| {
      let component = f();
      component.setup(&html_element);
      component
    });
    *component.borrow_mut() = Some(_component);

    ComponentHandle(handle)
  });

  _create_component(
    type_name::<C>(),
    &|| {
      let (result, _) = use_subscope(|| {
        C::default()
          .describe()
          .into_iter()
          .map(|x| x.to_js())
          .collect::<Array>()
      });

      result
    },
    &mut |html_element| on_setup.take().unwrap_throw()(html_element).into(),
    &mut |html_element| {
      // on_mount

      let (_, handle) = use_subscope(|| {
        let component = component.borrow().unwrap_throw();
        let template = component.render(&html_element).into_template();
        let nodes = template.build();
      });

      ComponentHandle(handle).into()
    },
  )
}
