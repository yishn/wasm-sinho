use crate::{
  signals::{RefSignal, Signal, SignalLike, SignalRef, SignalSetter},
  use_effect, use_ref, use_signal,
};
use js_sys::{Function, JsString};
use std::{fmt::Debug, marker::PhantomData};
use wasm_bindgen::{JsCast, JsValue, UnwrapThrowExt, prelude::wasm_bindgen};

pub trait JsPropType: Sized + 'static {
  fn from_js(value: JsValue) -> Option<Self>;

  fn to_js(&self) -> JsValue;
}

pub trait JsAttributePropType: JsPropType {
  fn attr_transform() -> Function;
}

impl JsPropType for JsValue {
  fn from_js(value: JsValue) -> Option<Self> {
    Some(value)
  }

  fn to_js(&self) -> JsValue {
    self.clone()
  }
}

#[wasm_bindgen(module = "/src/component/prop.js")]
extern "C" {
  #[wasm_bindgen(thread_local_v2)]
  static STRING_ATTR_TRANSFORM: Function;
  #[wasm_bindgen(thread_local_v2)]
  static NUMBER_ATTR_TRANSFORM: Function;
  #[wasm_bindgen(thread_local_v2)]
  static BOOLEAN_ATTR_TRANSFORM: Function;
  #[wasm_bindgen(thread_local_v2)]
  static JSON_ATTR_TRANSFORM: Function;

  #[wasm_bindgen(js_name = "camelCaseToKebabCase")]
  fn camel_case_to_kebab_case(input: &JsString) -> JsString;
}

impl JsPropType for JsString {
  fn from_js(value: JsValue) -> Option<Self> {
    value.dyn_into::<JsString>().ok()
  }

  fn to_js(&self) -> JsValue {
    self.into()
  }
}

impl JsAttributePropType for JsString {
  fn attr_transform() -> Function {
    STRING_ATTR_TRANSFORM.with(|x| x.clone())
  }
}

impl JsPropType for String {
  fn from_js(value: JsValue) -> Option<Self> {
    value.as_string()
  }

  fn to_js(&self) -> JsValue {
    self.into()
  }
}

impl JsAttributePropType for String {
  fn attr_transform() -> Function {
    STRING_ATTR_TRANSFORM.with(|x| x.clone())
  }
}

impl JsPropType for bool {
  fn from_js(value: JsValue) -> Option<Self> {
    value.as_bool()
  }

  fn to_js(&self) -> JsValue {
    (*self).into()
  }
}

impl JsAttributePropType for bool {
  fn attr_transform() -> Function {
    BOOLEAN_ATTR_TRANSFORM.with(|x| x.clone())
  }
}

macro_rules! numbers {
  ($($T:ident $(,)?)*) => {
    $(
      impl JsPropType for $T {
        fn from_js(value: JsValue) -> Option<Self> {
          value.as_f64().map(|n| n as $T)
        }

        fn to_js(&self) -> JsValue {
          (*self).into()
        }
      }

      impl JsAttributePropType for $T {
        fn attr_transform() -> Function {
          NUMBER_ATTR_TRANSFORM.with(|x| x.clone())
        }
      }
    )*
  }
}

numbers! { f32, f64, i8, u8, i16, u16, i32, u32 }

impl<T> JsPropType for Option<T>
where
  T: JsPropType,
{
  fn from_js(value: JsValue) -> Option<Self> {
    if value.is_null_or_undefined() {
      Some(None)
    } else {
      T::from_js(value).map(Some)
    }
  }

  fn to_js(&self) -> JsValue {
    match self {
      Some(value) => value.to_js(),
      None => JsValue::NULL,
    }
  }
}

pub struct PropJsOpts<T> {
  name: JsString,
  attr_name: JsString,
  attr_static: bool,
  attr_transform: Option<Function>,
  on_change: Option<Function>,
  phantom: PhantomData<T>,
}

impl<T> PropJsOpts<T>
where
  T: JsPropType,
{
  pub fn define(name: impl Into<JsString>) -> Self {
    let name = name.into();

    Self {
      attr_name: camel_case_to_kebab_case(&name),
      attr_static: false,
      attr_transform: None,
      name,
      on_change: None,
      phantom: PhantomData,
    }
  }

  pub fn with_attr(self) -> Self
  where
    T: JsAttributePropType,
  {
    self.with_attr_transform(T::attr_transform())
  }

  pub fn with_attr_transform(mut self, transform: Function) -> Self {
    self.attr_transform = Some(transform);
    self
  }

  pub fn with_attr_name(mut self, name: impl Into<JsString>) -> Self {
    self.attr_name = name.into();
    self
  }

  pub fn with_attr_static(mut self) -> Self {
    self.attr_static = true;
    self
  }
}

impl<T> Debug for PropJsOpts<T> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("PropJsOpts")
      .field("name", &self.name)
      .field("attr_name", &self.attr_name)
      .field("attr_static", &self.attr_static)
      .field("attr_transform", &self.attr_transform)
      .field("on_change", &self.on_change)
      .field("phantom", &self.phantom)
      .finish()
  }
}

trait JsProp {
  fn get_js(&self) -> Option<JsValue>;
  fn set_js(&self, value: JsValue) -> Option<()>;
  fn on_change(&self, f: Function);
}

#[doc(hidden)]
#[wasm_bindgen]
pub struct _WasmJsProp(Box<dyn JsProp>);

#[wasm_bindgen]
impl _WasmJsProp {
  pub fn get_js(&self) -> Option<JsValue> {
    self.0.get_js()
  }

  pub fn set_js(&self, value: JsValue) {
    self.0.set_js(value).expect_throw("type mismatch")
  }

  pub fn on_change(&self, f: Function) {
    self.0.on_change(f);
  }
}

impl<T> From<Prop<T>> for _WasmJsProp
where
  T: JsPropType + 'static,
{
  fn from(value: Prop<T>) -> Self {
    Self(Box::new(value))
  }
}

pub struct Prop<T> {
  signal: RefSignal<T>,
  js: Signal<Option<PropJsOpts<T>>>,
  js_setter: SignalSetter<Option<PropJsOpts<T>>>,
}

impl<T> Prop<T>
where
  T: 'static,
{
  pub fn define(value: T) -> Self {
    let (js, js_setter) = use_signal(None);

    Self {
      signal: use_ref(value),
      js,
      js_setter,
    }
  }

  pub fn with_js(self, opts: PropJsOpts<T>) -> Self
  where
    T: JsPropType,
  {
    use_effect(move || {
      self.js.get().as_ref().and_then(|js| {
        js.on_change.as_ref().map(|on_change| {
          on_change.call1(&JsValue::UNDEFINED, &self.signal.get().to_js())
        })
      });
    });

    self.js_setter.force_set(Some(opts));
    self
  }
}

impl<T> JsProp for Prop<T>
where
  T: JsPropType + 'static,
{
  fn get_js(&self) -> Option<JsValue> {
    Some(self.signal.get().to_js())
  }

  fn set_js(&self, value: JsValue) -> Option<()> {
    T::from_js(value).map(|value| self.signal.set(value))
  }

  fn on_change(&self, f: Function) {
    self.js_setter.update_mut(|js| {
      js.as_mut().map(|js| js.on_change = Some(f));
    });
  }
}

impl<T> SignalLike for Prop<T>
where
  T: 'static,
{
  type Target = <RefSignal<T> as SignalLike>::Target;

  fn get(&self) -> SignalRef<Self::Target> {
    self.signal.get()
  }
}

impl<T> Debug for Prop<T> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Prop")
      .field("signal", &self.signal)
      .field("js", &self.js)
      .field("js_setter", &self.js_setter)
      .finish()
  }
}

impl<T> Clone for Prop<T> {
  fn clone(&self) -> Self {
    Self {
      signal: self.signal.clone(),
      js: self.js.clone(),
      js_setter: self.js_setter.clone(),
    }
  }
}

impl<T> Copy for Prop<T> {}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn test() {
    struct Counter {
      greeting: Prop<String>,
      count: Prop<i32>,
    }

    impl Default for Counter {
      fn default() -> Self {
        Self {
          greeting: Prop::define("Hello".into())
            .with_js(PropJsOpts::define("greeting").with_attr()),
          count: Prop::define(0)
            .with_js(PropJsOpts::define("count").with_attr()),
        }
      }
    }
  }
}
