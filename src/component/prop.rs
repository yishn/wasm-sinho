use crate::{
  signals::{RefSignal, SignalLike},
  use_effect, use_ref,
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

pub struct JsPropOpts<T> {
  name: JsString,
  attr: Option<AttributeOpts<T>>,
  on_change: Option<Function>,
  phantom: PhantomData<T>,
}

impl<T> JsPropOpts<T>
where
  T: JsPropType,
{
  pub fn define(name: impl Into<JsString>) -> Self {
    Self {
      name: name.into(),
      attr: None,
      on_change: None,
      phantom: PhantomData,
    }
  }

  pub fn with_attr(mut self, opts: AttributeOpts<T>) -> Self {
    self.attr = Some(opts);
    self
  }
}

impl<T> Debug for JsPropOpts<T> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("JsPropOpts")
      .field("name", &self.name)
      .field("attr", &self.attr)
      .field("on_change", &self.on_change)
      .field("phantom", &self.phantom)
      .finish()
  }
}

pub struct AttributeOpts<T> {
  name: JsString,
  r#static: bool,
  transform: Function,
  phantom: PhantomData<T>,
}

impl<T> AttributeOpts<T>
where
  T: JsPropType,
{
  pub fn define(name: impl Into<JsString>) -> Self
  where
    T: JsAttributePropType,
  {
    Self::define_with_transform(name, T::attr_transform())
  }

  pub fn define_with_transform(
    name: impl Into<JsString>,
    transform: Function,
  ) -> Self {
    Self {
      name: name.into(),
      r#static: false,
      transform,
      phantom: PhantomData,
    }
  }

  pub fn static_attr(mut self) -> Self {
    self.r#static = true;
    self
  }

  pub fn with_transform(mut self, transform: Function) -> Self {
    self.transform = transform;
    self
  }
}

impl<T> Debug for AttributeOpts<T> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("AttributeOpts")
      .field("name", &self.name)
      .field("r#static", &self.r#static)
      .field("transform", &self.transform)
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
  js: RefSignal<Option<JsPropOpts<T>>>,
}

impl<T> Prop<T>
where
  T: 'static,
{
  pub fn define(value: T) -> Self {
    Self {
      signal: use_ref(value),
      js: use_ref(None),
    }
  }

  pub fn with_js(self, opts: JsPropOpts<T>) -> Self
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

    self.js.update_mut(|js| *js = Some(opts));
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
    self.js.update_mut(|js| {
      js.as_mut().map(|js| js.on_change = Some(f));
    });
  }
}

impl<T> SignalLike for Prop<T>
where
  T: 'static,
{
  type Target = <RefSignal<T> as SignalLike>::Target;
  type Ref = <RefSignal<T> as SignalLike>::Ref;

  fn get(&self) -> Self::Ref {
    self.signal.get()
  }
}

impl<T> Debug for Prop<T> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Prop")
      .field("signal", &self.signal)
      .field("js", &self.js)
      .finish()
  }
}

impl<T> Clone for Prop<T> {
  fn clone(&self) -> Self {
    Self {
      signal: self.signal.clone(),
      js: self.js.clone(),
    }
  }
}

impl<T> Copy for Prop<T> {}
