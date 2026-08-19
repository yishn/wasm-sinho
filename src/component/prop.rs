use crate::{
  signals::{RefSignal, Signal, SignalLike, SignalRef, SignalSetter},
  use_effect, use_ref, use_signal,
};
use js_sys::{
  Boolean, Function, JsGeneric, JsNullable, JsString, Number, Undefined,
};
use std::{fmt::Debug, marker::PhantomData};
use wasm_bindgen::{JsCast, JsValue, UnwrapThrowExt, prelude::wasm_bindgen};
use web_sys::console;

pub trait JsPropType: Sized + 'static {
  type JsType: JsCast + JsGeneric;

  fn from_js(value: Self::JsType) -> Option<Self>;

  fn to_js(&self) -> Self::JsType;
}

pub trait JsAttributePropType: JsPropType {
  fn attr_transform() -> Function<fn(JsString) -> Self::JsType>;
}

impl JsPropType for JsValue {
  type JsType = Self;

  fn from_js(value: Self) -> Option<Self> {
    Some(value)
  }

  fn to_js(&self) -> Self {
    self.clone()
  }
}

#[wasm_bindgen(module = "/src/component/prop.js")]
extern "C" {
  #[wasm_bindgen(thread_local_v2, js_name = "stringAttrTransform")]
  static STRING_ATTR_TRANSFORM: Function<fn(JsString) -> JsString>;
  #[wasm_bindgen(thread_local_v2, js_name = "numberAttrTransform")]
  static NUMBER_ATTR_TRANSFORM: Function<fn(JsString) -> Number>;
  #[wasm_bindgen(thread_local_v2, js_name = "booleanAttrTransform")]
  static BOOLEAN_ATTR_TRANSFORM: Function<fn(JsString) -> Boolean>;
  #[wasm_bindgen(thread_local_v2, js_name = "jsonAttrTransform")]
  static JSON_ATTR_TRANSFORM: Function<fn(JsString) -> JsValue>;

  #[wasm_bindgen(js_name = "camelCaseToKebabCase")]
  fn camel_case_to_kebab_case(input: &JsString) -> JsString;
}

macro_rules! impl_for_js_cast {
  ($($T:path: $F:expr $(,)?)*) => {
    $(
      impl JsPropType for $T {
        type JsType = Self;

        fn from_js(value: Self) -> Option<Self> {
          value.dyn_into::<Self>().ok()
        }

        fn to_js(&self) -> Self {
          self.clone()
        }
      }

      impl JsAttributePropType for $T {
        fn attr_transform() -> Function<fn(JsString) -> Self> {
          $F.with(|x| x.clone()).dyn_into().expect_throw("type mismatch")
        }
      }
    )*
  }
}

impl_for_js_cast! {
  JsString: STRING_ATTR_TRANSFORM,
  Boolean: BOOLEAN_ATTR_TRANSFORM,
  Number: NUMBER_ATTR_TRANSFORM,
}

impl JsPropType for String {
  type JsType = JsString;

  fn from_js(value: Self::JsType) -> Option<Self> {
    value.as_string()
  }

  fn to_js(&self) -> Self::JsType {
    self.clone().into()
  }
}

impl JsAttributePropType for String {
  fn attr_transform() -> Function<fn(JsString) -> Self::JsType> {
    STRING_ATTR_TRANSFORM.with(|x| x.clone())
  }
}

impl JsPropType for bool {
  type JsType = Boolean;

  fn from_js(value: Self::JsType) -> Option<Self> {
    value.as_bool()
  }

  fn to_js(&self) -> Self::JsType {
    (*self).into()
  }
}

impl JsAttributePropType for bool {
  fn attr_transform() -> Function<fn(JsString) -> Boolean> {
    BOOLEAN_ATTR_TRANSFORM.with(|x| x.clone())
  }
}

macro_rules! impl_for_numbers {
  ($($T:ident $(,)?)*) => {
    $(
      impl JsPropType for $T {
        type JsType = Number;

        fn from_js(value: Number) -> Option<Self> {
          value.as_f64().map(|n| n as $T)
        }

        fn to_js(&self) -> Number {
          (*self).into()
        }
      }

      impl JsAttributePropType for $T {
        fn attr_transform() -> Function<fn(JsString) -> Number> {
          NUMBER_ATTR_TRANSFORM.with(|x| x.clone())
        }
      }
    )*
  }
}

impl_for_numbers! { f32, f64, i8, u8, i16, u16, i32, u32 }

impl<T> JsPropType for Option<T>
where
  T: JsPropType,
{
  type JsType = JsNullable<T::JsType>;

  fn from_js(value: Self::JsType) -> Option<Self> {
    match value.into_option() {
      Some(js) => match T::from_js(js) {
        Some(value) => Some(Some(value)),
        None => {
          return None;
        }
      },
      None => Some(None),
    }
  }

  fn to_js(&self) -> Self::JsType {
    match self {
      Some(value) => JsNullable::wrap(value.to_js()),
      None => JsNullable::new(),
    }
  }
}

impl<T> JsAttributePropType for Option<T>
where
  T: JsAttributePropType,
{
  fn attr_transform() -> Function<fn(JsString) -> JsNullable<T::JsType>> {
    T::attr_transform().dyn_into().expect_throw("type mismatch")
  }
}

pub struct PropJsOpts<T>
where
  T: JsPropType,
{
  name: JsString,
  attr_name: JsString,
  attr_static: bool,
  attr_transform: Option<Function<fn(JsString) -> T::JsType>>,
  on_change: Option<Function<fn(T::JsType) -> Undefined>>,
  phantom: PhantomData<T>,
}

impl<T> PropJsOpts<T>
where
  T: JsPropType,
{
  pub fn define() -> Self {
    let name = JsString::default();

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

  pub fn with_attr_transform(
    mut self,
    transform: Function<fn(JsString) -> T::JsType>,
  ) -> Self {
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

impl<T> Debug for PropJsOpts<T>
where
  T: JsPropType,
{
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

impl<T> From<Prop<T>> for _WasmJsProp
where
  T: JsPropType + 'static,
{
  fn from(value: Prop<T>) -> Self {
    Self(Box::new(value))
  }
}

pub struct Prop<T>
where
  T: JsPropType,
{
  signal: RefSignal<T>,
  js: Signal<Option<PropJsOpts<T>>>,
  js_setter: SignalSetter<Option<PropJsOpts<T>>>,
}

impl<T> Prop<T>
where
  T: JsPropType + 'static,
{
  pub fn define(value: T) -> Self {
    let (js, js_setter) = use_signal(None);

    Self {
      signal: use_ref(value),
      js,
      js_setter,
    }
  }

  pub fn with_js(
    self,
    name: impl Into<JsString>,
    mut opts: PropJsOpts<T>,
  ) -> Self
  where
    T: JsPropType,
  {
    opts.name = name.into();

    use_effect(move || {
      self.js.get().as_ref().and_then(|js| {
        js.on_change.as_ref().map(|on_change| {
          on_change
            .call(
              &JsValue::UNDEFINED,
              (&self.get_js().dyn_into().expect_throw("type mismatch"),),
            )
            .expect_throw("on_change error");
        })
      });
    });

    self.js_setter.force_set(Some(opts));
    self
  }

  pub fn get(&self) -> SignalRef<T> {
    self.signal.get()
  }

  pub fn set(&self, value: T) {
    self.signal.force_set(value);
  }

  pub fn set_signal(&self, signal: impl SignalLike<Target = T> + 'static) {
    self.signal.force_set_signal(signal);
  }
}

impl<T> SignalLike for Prop<T>
where
  T: JsPropType + 'static,
{
  type Target = <RefSignal<T> as SignalLike>::Target;

  fn get(&self) -> SignalRef<Self::Target> {
    self.signal.get()
  }
}

impl<T> Debug for Prop<T>
where
  T: JsPropType,
{
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Prop")
      .field("signal", &self.signal)
      .field("js", &self.js.get())
      .finish()
  }
}

impl<T> Clone for Prop<T>
where
  T: JsPropType,
{
  fn clone(&self) -> Self {
    Self {
      signal: self.signal.clone(),
      js: self.js.clone(),
      js_setter: self.js_setter.clone(),
    }
  }
}

impl<T> Copy for Prop<T> where T: JsPropType {}

trait JsProp {
  fn get_js(&self) -> JsValue;
  fn set_js(&self, value: JsValue) -> Option<()>;
  fn on_change(&self, f: Function<fn(JsValue) -> Undefined>);
}

impl<T> JsProp for Prop<T>
where
  T: JsPropType + 'static,
{
  fn get_js(&self) -> JsValue {
    self.signal.get().to_js().into()
  }

  fn set_js(&self, value: JsValue) -> Option<()> {
    value
      .dyn_into::<T::JsType>()
      .ok()
      .and_then(|value| T::from_js(value))
      .map(|value| self.signal.set(value))
  }

  fn on_change(&self, f: Function<fn(JsValue) -> Undefined>) {
    self.js_setter.update_mut(|js| {
      js.as_mut().map(|js| {
        js.on_change = Some(f.dyn_into().expect_throw("type mismatch"))
      });
    });
  }
}

#[doc(hidden)]
#[wasm_bindgen]
pub struct _WasmJsProp(Box<dyn JsProp>);

#[wasm_bindgen]
impl _WasmJsProp {
  pub fn get_js(&self) -> JsValue {
    self.0.get_js()
  }

  pub fn set_js(&self, value: JsValue) {
    self.0.set_js(value).expect_throw("type mismatch")
  }

  pub fn on_change(&self, f: Function<fn(JsValue) -> Undefined>) {
    self.0.on_change(f);
  }
}

#[wasm_bindgen(start)]
pub fn start() {
  #[derive(Debug)]
  struct Counter {
    greeting: Prop<String>,
    count: Prop<i32>,
  }

  impl Default for Counter {
    fn default() -> Self {
      Self {
        greeting: Prop::define("Hello".into())
          .with_js("greeting", PropJsOpts::define().with_attr()),
        count: Prop::define(0)
          .with_js("count", PropJsOpts::define().with_attr()),
      }
    }
  }

  let counter = Counter::default();

  console::log_1(&format!("{:#?}", counter).into());
}
