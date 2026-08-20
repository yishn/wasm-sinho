use crate::{
  signals::{RefSignal, Signal, SignalLike, SignalRef, SignalSetter},
  use_effect, use_ref, use_signal,
};
use js_sys::{
  Boolean, Function, JsGeneric, JsNullable, JsString, Number, Object, Undefined,
};
use std::{fmt::Debug, marker::PhantomData};
use wasm_bindgen::{JsCast, JsValue, UnwrapThrowExt, prelude::wasm_bindgen};
use web_sys::console;

pub trait JsPropType: Sized + 'static {
  type JsType: JsCast + JsGeneric;

  fn from_js(value: Self::JsType) -> Result<Self, Self::JsType>;

  fn to_js(&self) -> Self::JsType;
}

pub trait AttributeJsType: JsCast + JsGeneric {
  fn attr_transform() -> Function<fn(JsString) -> Self>;
}

impl JsPropType for JsValue {
  type JsType = Self;

  fn from_js(value: Self) -> Result<Self, Self> {
    Ok(value)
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

        fn from_js(value: Self) -> Result<Self, Self> {
          Ok(value)
        }

        fn to_js(&self) -> Self {
          self.clone()
        }
      }

      impl AttributeJsType for $T {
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
  Object: JSON_ATTR_TRANSFORM,
}

impl JsPropType for String {
  type JsType = JsString;

  fn from_js(value: Self::JsType) -> Result<Self, Self::JsType> {
    value.as_string().ok_or(value)
  }

  fn to_js(&self) -> Self::JsType {
    self.clone().into()
  }
}

impl JsPropType for bool {
  type JsType = Boolean;

  fn from_js(value: Self::JsType) -> Result<Self, Self::JsType> {
    value.as_bool().ok_or(value)
  }

  fn to_js(&self) -> Self::JsType {
    (*self).into()
  }
}

macro_rules! impl_for_numbers {
  ($($T:ident $(,)?)*) => {
    $(
      impl JsPropType for $T {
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

impl<T> JsPropType for Option<T>
where
  T: JsPropType,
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

impl<T> AttributeJsType for JsNullable<T>
where
  T: AttributeJsType,
{
  fn attr_transform() -> Function<fn(JsString) -> Self> {
    T::attr_transform().dyn_into().expect_throw("type mismatch")
  }
}

pub struct JsProp<T, J = ()> {
  name: JsString,
  from_js: Box<dyn Fn(JsValue) -> Result<T, JsValue>>,
  to_js: Box<dyn Fn(&T) -> JsValue>,
  on_change: Option<Function<fn(JsValue) -> Undefined>>,
  attr: Option<JsPropAttribute<T, J>>,
  phantom: PhantomData<(T, J)>,
}

impl<T> JsProp<T, T::JsType>
where
  T: JsPropType,
{
  pub fn new(name: impl Into<JsString>) -> Self {
    Self::with_conversion(name, T::from_js, T::to_js)
  }
}

impl<T, J> JsProp<T, J>
where
  J: JsGeneric,
{
  pub fn with_conversion(
    name: impl Into<JsString>,
    from_js: impl Fn(J) -> Result<T, J> + 'static,
    to_js: impl Fn(&T) -> J + 'static,
  ) -> Self {
    Self {
      name: name.into(),
      from_js: Box::new(move |value| {
        from_js(value.clone().dyn_into()?).map_err(|err| err.into())
      }),
      to_js: Box::new(move |value| to_js(value).into()),
      on_change: None,
      attr: None,
      phantom: PhantomData,
    }
  }

  pub fn attr(mut self, mut attr: JsPropAttribute<T, J>) -> Self {
    if attr.name.is_none() {
      attr.name = Some(camel_case_to_kebab_case(&self.name));
    }

    self.attr = Some(attr);
    self
  }

  pub fn static_attr(mut self, mut attr: JsPropAttribute<T, J>) -> Self {
    attr.static_ = true;
    self.attr = Some(attr);
    self
  }
}

impl<T, J> Debug for JsProp<T, J> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("JsProp")
      .field("name", &self.name)
      .field("on_change", &self.on_change)
      .field("attr", &self.attr)
      .finish()
  }
}

pub struct JsPropAttribute<T, J = ()> {
  transform: Function<fn(JsString) -> JsValue>,
  name: Option<JsString>,
  static_: bool,
  phantom: PhantomData<(T, J)>,
}

impl<T, J> JsPropAttribute<T, J>
where
  J: AttributeJsType,
{
  pub fn new() -> Self {
    Self::with_transform(J::attr_transform())
  }
}

impl<T, J> JsPropAttribute<T, J>
where
  J: JsGeneric,
{
  pub fn with_transform(f: Function<fn(JsString) -> J>) -> Self {
    Self {
      name: None,
      static_: false,
      transform: f.dyn_into().unwrap_throw(),
      phantom: PhantomData,
    }
  }

  pub fn name(mut self, name: impl Into<JsString>) -> Self {
    self.name = Some(name.into());
    self
  }
}

impl<T, J> Debug for JsPropAttribute<T, J> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("JsPropAttribute")
      .field("transform", &self.transform)
      .field("name", &self.name)
      .field("static_", &self.static_)
      .finish()
  }
}

struct Finalized<T>(T);

impl<T, J> From<JsProp<T, J>> for Finalized<JsProp<T>> {
  fn from(value: JsProp<T, J>) -> Self {
    Finalized(JsProp {
      name: value.name,
      from_js: value.from_js,
      to_js: value.to_js,
      on_change: value.on_change,
      attr: value.attr.map(|attr| Finalized::from(attr).0),
      phantom: PhantomData,
    })
  }
}

impl<T, J> From<JsPropAttribute<T, J>> for Finalized<JsPropAttribute<T>> {
  fn from(value: JsPropAttribute<T, J>) -> Self {
    Finalized(JsPropAttribute {
      name: value.name,
      static_: value.static_,
      transform: value.transform,
      phantom: PhantomData,
    })
  }
}

pub struct Prop<T> {
  signal: RefSignal<T>,
  js_opts: Option<Signal<JsProp<T>>>,
  js_opts_setter: Option<SignalSetter<JsProp<T>>>,
}

impl<T> Prop<T>
where
  T: 'static,
{
  pub fn new(value: T) -> Self {
    Self {
      signal: use_ref(value),
      js_opts: None,
      js_opts_setter: None,
    }
  }

  #[allow(private_bounds)]
  pub fn with_js_prop(mut self, opts: impl Into<Finalized<JsProp<T>>>) -> Self {
    let opts = opts.into().0;
    let (js_opts, js_opts_setter) = use_signal(opts);

    self.js_opts = Some(js_opts);
    self.js_opts_setter = Some(js_opts_setter);

    use_effect(move || {
      js_opts.get().on_change.as_ref().map(|on_change| {
        on_change
          .call(&JsValue::UNDEFINED, (&(js_opts.get().to_js)(&self.get()),))
          .expect_throw("on_change error");
      });
    });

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
  T: 'static,
{
  type Target = <RefSignal<T> as SignalLike>::Target;

  fn get(&self) -> SignalRef<Self::Target> {
    self.signal.get()
  }
}

impl<T> Debug for Prop<T>
where
  T: 'static,
{
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Prop")
      .field("signal", &self.signal)
      .field("js", &self.js_opts.as_ref().map(|js_opts| js_opts.get()))
      .finish()
  }
}

impl<T> Clone for Prop<T> {
  fn clone(&self) -> Self {
    Self {
      signal: self.signal.clone(),
      js_opts: self.js_opts.clone(),
      js_opts_setter: self.js_opts_setter.clone(),
    }
  }
}

impl<T> Copy for Prop<T> {}

#[wasm_bindgen(start)]
pub fn start() {
  #[derive(Debug)]
  struct Counter {
    greeting: Prop<String>,
    count: Prop<(i32, i32)>,
  }

  impl Default for Counter {
    fn default() -> Self {
      Self {
        greeting: Prop::new("Hello".into())
          .with_js_prop(JsProp::new("greeting").attr(JsPropAttribute::new())),
        count: Prop::new((0, 0)).with_js_prop(
          JsProp::with_conversion(
            "count",
            |value: Number| {
              value.clone().as_f64().map(|x| (x as i32, 0)).ok_or(value)
            },
            |value| (value.0 - value.1).into(),
          )
          .attr(JsPropAttribute::with_transform(Number::attr_transform())),
        ),
      }
    }
  }

  let counter = Counter::default();

  console::log_1(&format!("{:#?}", counter).into());
}
