use super::{ContextProp, EventProp, Prop, provide_context};
use crate::{
  Source,
  scope::{Scope, SignalLike, use_batch, use_effect_once},
};
use js_sys::{Function, JsOption, JsString};
use std::ops::Deref;
use wasm_bindgen::{
  JsCast, JsError, JsValue, UnwrapThrowExt,
  prelude::{Closure, wasm_bindgen},
};
use web_sys::{HtmlElement, Node};

#[wasm_bindgen(module = "/src/component/setup.js")]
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
    el: &Node,
    name: &JsString,
    listener: &Function<fn(JsValue) -> JsValue>,
  );

  #[wasm_bindgen(js_name = "removeEventListener")]
  fn remove_event_listener(
    el: &Node,
    name: &JsString,
    listener: &Function<fn(JsValue) -> JsValue>,
  );
}

/// Component initialization and setup behavior.
#[doc(hidden)]
pub trait Setup {
  /// Sets the default JavaScript name derived from the Rust field name.
  fn set_default_name(&self, rust_name: &JsString);

  /// Configures this entry on the component host element.
  fn setup(&self, html_element: &HtmlElement);

  /// Converts this entry into its JavaScript representation.
  fn to_js(&self) -> JsValue;
}

impl<T> Setup for Prop<T>
where
  T: 'static,
{
  fn set_default_name(&self, rust_name: &JsString) {
    if self.js_name.get().is_none() {
      self.js_name.set(Some(snake_case_to_camel_case(rust_name)));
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
              prop.set(Source::new(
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
      get.into_js_value().unchecked_ref(),
      set.into_js_value().unchecked_ref(),
    );
  }

  fn to_js(&self) -> JsValue {
    (*self).into()
  }
}

impl<T> Setup for ContextProp<T>
where
  T: 'static,
{
  fn set_default_name(&self, rust_name: &JsString) {
    self.prop.set_default_name(rust_name);
  }

  fn setup(&self, html_element: &HtmlElement) {
    provide_context(html_element, self.context, self.prop);
    self.prop.setup(html_element);
  }

  fn to_js(&self) -> JsValue {
    (*self).into()
  }
}

impl<T> Setup for EventProp<T>
where
  T: 'static,
{
  fn set_default_name(&self, rust_name: &JsString) {
    if self.js_name.get().is_none() {
      self.js_name.set(Some(rust_name_to_event_name(rust_name)));
    }
  }

  fn setup(&self, html_element: &HtmlElement) {
    let html_element = html_element.clone();
    let js_name = self.js_name.get().as_ref().unwrap_throw().clone();
    let value = self.value;

    use_effect_once(move || {
      value.get().as_ref().cloned().map(|f| {
        let scope_id = Scope::with_current_scope(|scope| scope.id);
        let listener = Closure::<dyn FnMut(JsValue)>::own(move |evt| {
          Scope::run(scope_id, || {
            use_batch(|| f.call(&JsValue::UNDEFINED, (&evt,)))
          });
        })
        .into_js_value()
        .unchecked_into();

        add_event_listener(&html_element, &js_name, &listener);

        move || remove_event_listener(&html_element, &js_name, &listener)
      })
    });
  }

  fn to_js(&self) -> JsValue {
    (*self).into()
  }
}
