use super::Setup;
use crate::{
  IntoSignalLike, Source,
  scope::{RefSignal, Signal, SignalLike, SignalRef, SignalSetter},
  use_ref, use_signal,
};
use js_sys::{
  Boolean, Function, JsGeneric, JsNullable, JsString, Number, Object,
};
use std::{fmt::Debug, marker::PhantomData};
use wasm_bindgen::{JsCast, JsValue, UnwrapThrowExt, prelude::wasm_bindgen};
use web_sys::HtmlElement;

#[wasm_bindgen(module = "/src/component/prop.js")]
extern "C" {
  #[wasm_bindgen(thread_local_v2, js_name = "stringAttrTransform")]
  static STRING_ATTR_TRANSFORM: Function<fn(JsString) -> JsString>;
  #[wasm_bindgen(thread_local_v2, js_name = "numberAttrTransform")]
  static NUMBER_ATTR_TRANSFORM: Function<fn(JsString) -> Number>;
  #[wasm_bindgen(thread_local_v2, js_name = "booleanAttrTransform")]
  static BOOLEAN_ATTR_TRANSFORM: Function<fn(JsString) -> Boolean>;
  #[wasm_bindgen(thread_local_v2, js_name = "jsonAttrTransform")]
  static JSON_ATTR_TRANSFORM: Function<fn(JsString) -> Object>;

  #[wasm_bindgen(js_name = "createProp")]
  fn create_prop(
    name: Option<&JsString>,
    attr_name: Option<&JsString>,
    attr_transform: Option<&Function<fn(JsString) -> JsValue>>,
    unobserved: bool,
  ) -> JsValue;
}

pub trait JsConversion: Sized + 'static {
  type JsType: JsCast + JsGeneric;

  fn from_js(value: Self::JsType) -> Result<Self, Self::JsType>;

  fn to_js(&self) -> Self::JsType;
}

impl JsConversion for JsValue {
  type JsType = Self;

  fn from_js(value: Self) -> Result<Self, Self> {
    Ok(value)
  }

  fn to_js(&self) -> Self {
    self.clone()
  }
}

pub trait AttributeType: JsCast + JsGeneric {
  fn attr_transform() -> Function<fn(JsString) -> Self>;
}

macro_rules! impl_for_js_cast {
  ($($T:path: $F:expr $(,)?)*) => {
    $(
      impl JsConversion for $T {
        type JsType = Self;

        fn from_js(value: Self) -> Result<Self, Self> {
          Ok(value)
        }

        fn to_js(&self) -> Self {
          self.clone()
        }
      }

      impl AttributeType for $T {
        fn attr_transform() -> Function<fn(JsString) -> Self> {
          $F.with(|x| x.clone())
        }
      }
    )*
  }
}

impl_for_js_cast! {
  JsString: STRING_ATTR_TRANSFORM,
  Boolean: BOOLEAN_ATTR_TRANSFORM,
  Number: NUMBER_ATTR_TRANSFORM,
  Object: JSON_ATTR_TRANSFORM,
}

impl JsConversion for String {
  type JsType = JsString;

  fn from_js(value: Self::JsType) -> Result<Self, Self::JsType> {
    value.as_string().ok_or(value)
  }

  fn to_js(&self) -> Self::JsType {
    self.clone().into()
  }
}

impl JsConversion for bool {
  type JsType = Boolean;

  fn from_js(value: Self::JsType) -> Result<Self, Self::JsType> {
    value.as_bool().ok_or(value)
  }

  fn to_js(&self) -> Self::JsType {
    (*self).into()
  }
}

macro_rules! impl_for_numbers {
  ($($T:ty $(,)?)*) => {
    $(
      impl JsConversion for $T {
        type JsType = Number;

        fn from_js(value: Number) -> Result<Self, Number> {
          value.as_f64().map(|n| n as $T).ok_or(value)
        }

        fn to_js(&self) -> Number {
          (*self).into()
        }
      }
    )*
  }
}

impl_for_numbers! { f32, f64, i8, u8, i16, u16, i32, u32 }

impl<T> JsConversion for Option<T>
where
  T: JsConversion,
{
  type JsType = JsNullable<T::JsType>;

  fn from_js(value: Self::JsType) -> Result<Self, Self::JsType> {
    match value.into_option() {
      Some(js) => Ok(Some(T::from_js(js).map_err(JsNullable::wrap)?)),
      None => Ok(None),
    }
  }

  fn to_js(&self) -> Self::JsType {
    match self {
      Some(value) => JsNullable::wrap(value.to_js()),
      None => JsNullable::new(),
    }
  }
}

impl<T> AttributeType for JsNullable<T>
where
  T: AttributeType,
{
  fn attr_transform() -> Function<fn(JsString) -> Self> {
    T::attr_transform().dyn_into().expect_throw("type mismatch")
  }
}

pub struct PropAttribute<T, J = ()> {
  pub(super) name: Option<JsString>,
  pub(super) transform: Function<fn(JsString) -> JsValue>,
  pub(super) unobserved: bool,
  phantom: PhantomData<(T, J)>,
}

impl<T, J> PropAttribute<T, J>
where
  J: JsGeneric,
{
  pub fn new(f: Function<fn(JsString) -> J>) -> Self {
    Self {
      name: None,
      unobserved: false,
      transform: f.dyn_into().unwrap_throw(),
      phantom: PhantomData,
    }
  }

  pub fn name(mut self, name: impl Into<JsString>) -> Self {
    self.name = Some(name.into());
    self
  }

  pub fn unobserved(mut self) -> Self {
    self.unobserved = true;
    self
  }

  fn type_erased(self) -> PropAttribute<T> {
    PropAttribute {
      name: self.name,
      transform: self.transform,
      unobserved: self.unobserved,
      phantom: PhantomData,
    }
  }
}

impl<T, J> Debug for PropAttribute<T, J> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("PropAttribute")
      .field("name", &self.name)
      .field("transform", &self.transform)
      .field("unobserved", &self.unobserved)
      .finish()
  }
}

pub struct Prop<T, J = ()> {
  pub(super) js_name: RefSignal<Option<JsString>>,
  pub(super) default_value: RefSignal<T>,
  pub(super) value: RefSignal<T>,
  pub(super) from_js:
    RefSignal<Option<Box<dyn Fn(JsValue) -> Result<T, JsValue>>>>,
  pub(super) to_js: RefSignal<Option<Box<dyn Fn(&T) -> JsValue>>>,
  pub(super) attr: (
    Signal<Option<PropAttribute<T>>>,
    SignalSetter<Option<PropAttribute<T>>>,
  ),
  phantom: PhantomData<J>,
}

impl<T> Prop<T>
where
  T: 'static,
{
  pub fn new(default_value: T) -> Self {
    let default_value = use_ref(Source::new(default_value));

    Self {
      default_value,
      value: use_ref(default_value),
      js_name: use_ref(None::<JsString>),
      from_js: use_ref::<Option<Box<dyn Fn(JsValue) -> Result<T, JsValue>>>>(
        Source::new(None),
      ),
      to_js: use_ref::<Option<Box<dyn Fn(&T) -> JsValue>>>(Source::new(None)),
      attr: use_signal(None),
      phantom: PhantomData,
    }
  }

  pub fn default_js_conversion(self) -> Prop<T, T::JsType>
  where
    T: JsConversion,
  {
    self.from_js.set(Source::new(Some(Box::new(|x: JsValue| {
      T::from_js(x.clone().dyn_into::<T::JsType>()?).map_err(|_| x)
    })
      as Box<dyn Fn(JsValue) -> Result<T, JsValue>>)));
    self.to_js.set(Source::new(Some(
      Box::new(|x: &T| x.to_js().into()) as Box<dyn Fn(&T) -> JsValue>
    )));

    Prop {
      default_value: self.default_value,
      value: self.value,
      js_name: self.js_name,
      from_js: self.from_js,
      to_js: self.to_js,
      attr: self.attr,
      phantom: PhantomData,
    }
  }

  pub fn js_conversion<J>(
    self,
    from_js: impl Fn(J) -> Result<T, J> + 'static,
    to_js: impl Fn(&T) -> J + 'static,
  ) -> Prop<T, J>
  where
    J: JsGeneric,
  {
    self
      .from_js
      .set(Source::new(Some(Box::new(move |x: JsValue| {
        from_js(x.clone().dyn_into::<J>()?).map_err(|_| x)
      })
        as Box<dyn Fn(JsValue) -> Result<T, JsValue>>)));
    self.to_js.set(Source::new(Some(
      Box::new(move |x: &T| to_js(x).into()) as Box<dyn Fn(&T) -> JsValue>
    )));

    Prop {
      default_value: self.default_value,
      value: self.value,
      js_name: self.js_name,
      from_js: self.from_js,
      to_js: self.to_js,
      attr: self.attr,
      phantom: PhantomData,
    }
  }

  pub fn set(&self, value: impl IntoSignalLike<Target = T> + 'static) {
    let value = value.into_signal_like();
    self.value.force_set(value);
  }

  pub fn set_default(&self) {
    self.value.force_set(self.default_value);
  }
}

impl<T, J> Prop<T, J> {
  pub fn js_name(self, name: impl Into<JsString>) -> Self {
    self.js_name.set(Some(name.into()));
    self
  }

  pub fn finish(self) -> Prop<T> {
    Prop {
      default_value: self.default_value,
      value: self.value,
      js_name: self.js_name,
      from_js: self.from_js,
      to_js: self.to_js,
      attr: self.attr,
      phantom: PhantomData,
    }
  }
}

impl<T, J> Prop<T, J>
where
  T: 'static,
  J: JsGeneric,
{
  pub fn default_attribute(self) -> Self
  where
    J: AttributeType,
  {
    let attr = PropAttribute::new(J::attr_transform());
    self.attr.1.set(Some(attr.type_erased()));
    self
  }

  pub fn attribute(
    self,
    name: impl Into<JsString>,
    mut attr: PropAttribute<T, J>,
  ) -> Self {
    attr.name = Some(name.into());
    self.attr.1.set(Some(attr.type_erased()));
    self
  }
}

impl<T> SignalLike for Prop<T>
where
  T: 'static,
{
  type Target = <RefSignal<T> as SignalLike>::Target;

  fn get(&self) -> SignalRef<Self::Target> {
    self.value.get()
  }
}

impl<T> From<Prop<T>> for JsValue
where
  T: 'static,
{
  fn from(prop: Prop<T>) -> Self {
    create_prop(
      prop.js_name.get().as_ref(),
      prop
        .attr
        .0
        .get()
        .as_ref()
        .and_then(|attr| attr.name.as_ref()),
      prop.attr.0.get().as_ref().map(|attr| &attr.transform),
      prop
        .attr
        .0
        .get()
        .as_ref()
        .map(|attr| attr.unobserved)
        .unwrap_or_default(),
    )
  }
}

impl<T, J> Debug for Prop<T, J> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Prop")
      .field("signal", &self.value)
      .field("name", &self.js_name)
      .field("from_js", &self.from_js)
      .field("to_js", &self.to_js)
      .field("attr", &self.attr)
      .finish()
  }
}

impl<T, J> Clone for Prop<T, J> {
  fn clone(&self) -> Self {
    Self {
      default_value: self.default_value.clone(),
      value: self.value.clone(),
      js_name: self.js_name.clone(),
      from_js: self.from_js.clone(),
      to_js: self.to_js.clone(),
      attr: self.attr.clone(),
      phantom: PhantomData,
    }
  }
}

impl<T> Default for Prop<T>
where
  T: Default + 'static,
{
  fn default() -> Self {
    Self::new(T::default())
  }
}

impl<T, J> Copy for Prop<T, J> {}

pub trait Props: Default + Copy + 'static {
  fn struct_name() -> &'static str;

  fn describe(&self) -> Vec<Box<dyn Setup>>;

  fn setup(&self, html_element: &HtmlElement) {
    for entry in self.describe() {
      entry.setup(html_element);
    }
  }
}
