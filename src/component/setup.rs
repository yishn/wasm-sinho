use super::{Event, EventType, Prop};
use crate::{Source, scope::SignalLike, use_effect_with_deps};
use js_sys::{Function, JsOption, JsString};
use std::ops::Deref;
use wasm_bindgen::{
  JsCast, JsError, JsValue, UnwrapThrowExt,
  prelude::{Closure, wasm_bindgen},
};
use web_sys::HtmlElement;

#[wasm_bindgen(module = "/src/component/prop.js")]
extern "C" {
  #[wasm_bindgen(js_name = "snakeCaseToCamelCase")]
  fn snake_case_to_camel_case(input: &JsString) -> JsString;

  #[wasm_bindgen(js_name = "rustNameToEventName")]
  fn rust_name_to_event_name(input: &JsString) -> JsString;

  #[wasm_bindgen(js_name = "defineProperty")]
  fn define_property(
    el: &HtmlElement,
    name: &JsString,
    get: &Function<fn() -> JsValue>,
    set: &Function<fn(JsValue) -> JsValue>,
  );

  #[wasm_bindgen(js_name = "addEventListener")]
  fn add_event_listener(
    el: &HtmlElement,
    name: &JsString,
    listener: &Function<fn(JsValue) -> JsValue>,
  );

  #[wasm_bindgen(js_name = "removeEventListener")]
  fn remove_event_listener(
    el: &HtmlElement,
    name: &JsString,
    listener: &Function<fn(JsValue) -> JsValue>,
  );
}

#[doc(hidden)]
pub trait Setup {
  fn set_default_name(&self, rust_name: &JsString);

  fn setup(&self, html_element: &HtmlElement);

  fn to_js(&self) -> JsValue;
}

impl<T> Setup for Prop<T>
where
  T: 'static,
{
  fn set_default_name(&self, rust_name: &JsString) {
    if self.js_name.get().is_none() {
      self
        .js_name
        .set(Source(Some(snake_case_to_camel_case(rust_name))));
    }

    let rust_name = rust_name.clone();

    self.attr.1.update_mut(move |attr| {
      if let Some(attr) = attr
        && attr.name.is_none()
      {
        attr.name = Some(rust_name_to_event_name(&rust_name));
      }
    });
  }

  fn setup(&self, html_element: &HtmlElement) {
    let prop = *self;

    let get = Closure::<dyn Fn() -> Result<JsValue, JsError>>::own(move || {
      if let Some(to_js) = &*prop.to_js.peek() {
        Ok(to_js(prop.value.peek().deref()))
      } else {
        Err(JsError::new("cannot get prop"))
      }
    });
    let set = Closure::<dyn Fn(JsOption<JsValue>) -> Result<(), JsError>>::own(
      move |x: JsOption<JsValue>| {
        if let Some(from_js) = prop.from_js.peek().deref() {
          match x.into_option() {
            Some(x) => {
              prop.set(Source(
                from_js(x).map_err(|_| JsError::new("type mismatch"))?,
              ));
            }
            None => prop.set(prop.default_value),
          }
        } else {
          return Err(JsError::new("cannot set prop"));
        }

        Ok(())
      },
    );

    define_property(
      html_element,
      self.js_name.get().as_ref().unwrap_throw(),
      &get.into_js_value().dyn_into().unwrap_throw(),
      &set.into_js_value().dyn_into().unwrap_throw(),
    );
  }

  fn to_js(&self) -> JsValue {
    (*self).into()
  }
}

impl<E> Setup for Event<E>
where
  E: EventType,
{
  fn set_default_name(&self, rust_name: &JsString) {
    if self.js_name.get().is_none() {
      self
        .js_name
        .set(Source(Some(rust_name_to_event_name(rust_name))));
    }
  }

  fn setup(&self, html_element: &HtmlElement) {
    let html_element = html_element.clone();
    let js_name = self.js_name.get().as_ref().unwrap_throw().clone();
    let value = self.value;

    use_effect_with_deps(
      move || {
        if let Some(listener) = value.get().as_ref() {
          let listener = listener.clone();

          add_event_listener(&html_element, &js_name, &listener);

          let html_element = html_element.clone();
          let js_name = js_name.clone();

          return Some(move || {
            remove_event_listener(&html_element, &js_name, &listener);
          });
        }

        None
      },
      (self.value,),
    );
  }

  fn to_js(&self) -> JsValue {
    (*self).into()
  }
}
