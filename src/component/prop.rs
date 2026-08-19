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

  fn from_js(value: Self::JsType) -> Result<Self, Self::JsType>;

  fn to_js(&self) -> Self::JsType;
}

pub trait AttributeJsPropType: JsPropType {
  fn attr_transform() -> Function<fn(JsString) -> Self::JsType>;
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

      impl AttributeJsPropType for $T {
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

  fn from_js(value: Self::JsType) -> Result<Self, Self::JsType> {
    value.as_string().ok_or(value)
  }

  fn to_js(&self) -> Self::JsType {
    self.clone().into()
  }
}

impl AttributeJsPropType for String {
  fn attr_transform() -> Function<fn(JsString) -> Self::JsType> {
    STRING_ATTR_TRANSFORM.with(|x| x.clone())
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

impl AttributeJsPropType for bool {
  fn attr_transform() -> Function<fn(JsString) -> Boolean> {
    BOOLEAN_ATTR_TRANSFORM.with(|x| x.clone())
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

      impl AttributeJsPropType for $T {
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

impl<T> AttributeJsPropType for Option<T>
where
  T: AttributeJsPropType,
{
  fn attr_transform() -> Function<fn(JsString) -> JsNullable<T::JsType>> {
    T::attr_transform().dyn_into().expect_throw("type mismatch")
  }
}

#[doc(hidden)]
pub struct JsPropFinalized;

#[doc(hidden)]
pub struct JsPropAttributePending;

#[doc(hidden)]
pub struct JsPropAttributeFinalized;

pub struct JsProp<T, C = (), A = ()> {
  name: JsString,
  on_change: Option<Function<fn(JsValue) -> Undefined>>,
  conversion: C,
  from_js: Option<Box<dyn Fn(JsValue) -> Result<T, JsValue>>>,
  to_js: Option<Box<dyn Fn(&T) -> JsValue>>,
  attr: bool,
  attr_name: JsString,
  attr_static: bool,
  attr_transform: Option<Function<fn(JsString) -> JsValue>>,
  phantom: PhantomData<(T, A)>,
}

impl<T> JsProp<T> {
  pub fn new(name: impl Into<JsString>) -> Self {
    let name = name.into();

    Self {
      attr: false,
      attr_name: camel_case_to_kebab_case(&name),
      attr_static: false,
      attr_transform: None,
      name,
      on_change: None,
      conversion: (),
      from_js: None,
      to_js: None,
      phantom: PhantomData,
    }
  }
}

impl<T, C, A> JsProp<T, C, A> {
  pub fn set_conversion<J>(
    self,
    from_js: impl Fn(J) -> Result<T, J> + 'static,
    to_js: impl Fn(&T) -> J + 'static,
  ) -> JsProp<T, JsPropFinalized, A>
  where
    J: JsGeneric,
  {
    JsProp::<T, JsPropFinalized, A> {
      name: self.name,
      on_change: self.on_change,
      conversion: JsPropFinalized,
      from_js: Some(Box::new(move |value| {
        from_js(value.clone().dyn_into()?).map_err(move |_| value)
      })),
      to_js: Some(Box::new(move |value| to_js(value).into())),
      attr: self.attr,
      attr_name: self.attr_name,
      attr_static: self.attr_static,
      attr_transform: self.attr_transform,
      phantom: PhantomData,
    }
  }
}

impl<T, C> JsProp<T, C> {
  pub fn with_attr(self) -> JsProp<T, C, JsPropAttributePending> {
    JsProp {
      name: self.name,
      on_change: self.on_change,
      conversion: self.conversion,
      from_js: self.from_js,
      to_js: self.to_js,
      attr: true,
      attr_name: self.attr_name,
      attr_static: self.attr_static,
      attr_transform: None,
      phantom: PhantomData,
    }
  }

  pub fn with_static_attr(self) -> JsProp<T, C, JsPropAttributePending> {
    let mut result = self.with_attr();
    result.attr_static = true;
    result
  }
}

impl<T, C> JsProp<T, C, JsPropAttributePending> {
  pub fn set_attr_name(mut self, name: impl Into<JsString>) -> Self {
    self.attr_name = name.into();
    self
  }

  pub fn set_attr_transform(
    self,
    transform: Function<fn(JsString) -> JsValue>,
  ) -> JsProp<T, C, JsPropAttributeFinalized> {
    JsProp::<T, C, JsPropAttributeFinalized> {
      name: self.name,
      on_change: self.on_change,
      conversion: self.conversion,
      from_js: self.from_js,
      to_js: self.to_js,
      attr: self.attr,
      attr_name: self.attr_name,
      attr_static: self.attr_static,
      attr_transform: Some(transform),
      phantom: PhantomData,
    }
  }
}

impl<T> From<JsProp<T>> for JsProp<T, JsPropFinalized, JsPropAttributeFinalized>
where
  T: JsPropType,
{
  fn from(value: JsProp<T>) -> Self {
    let value = value.set_conversion(T::from_js, T::to_js);

    Self {
      name: value.name,
      on_change: value.on_change,
      conversion: value.conversion,
      from_js: value.from_js,
      to_js: value.to_js,
      attr: value.attr,
      attr_name: value.attr_name,
      attr_static: value.attr_static,
      attr_transform: value.attr_transform,
      phantom: PhantomData,
    }
  }
}

impl<T> From<JsProp<T, (), JsPropAttributeFinalized>>
  for JsProp<T, JsPropFinalized, JsPropAttributeFinalized>
where
  T: JsPropType,
{
  fn from(value: JsProp<T, (), JsPropAttributeFinalized>) -> Self {
    value.set_conversion(T::from_js, T::to_js)
  }
}

impl<T> From<JsProp<T, (), JsPropAttributePending>>
  for JsProp<T, JsPropFinalized, JsPropAttributeFinalized>
where
  T: AttributeJsPropType,
{
  fn from(value: JsProp<T, (), JsPropAttributePending>) -> Self {
    value
      .set_conversion(T::from_js, T::to_js)
      .set_attr_transform(T::attr_transform().dyn_into().unwrap_throw())
  }
}

impl<T> From<JsProp<T, JsPropFinalized, ()>>
  for JsProp<T, JsPropFinalized, JsPropAttributeFinalized>
{
  fn from(value: JsProp<T, JsPropFinalized, ()>) -> Self {
    Self {
      name: value.name,
      on_change: value.on_change,
      conversion: value.conversion,
      from_js: value.from_js,
      to_js: value.to_js,
      attr: value.attr,
      attr_name: value.attr_name,
      attr_static: value.attr_static,
      attr_transform: value.attr_transform,
      phantom: PhantomData,
    }
  }
}

impl<T> From<JsProp<T, JsPropFinalized, JsPropAttributePending>>
  for JsProp<T, JsPropFinalized, JsPropAttributeFinalized>
where
  T: AttributeJsPropType,
{
  fn from(value: JsProp<T, JsPropFinalized, JsPropAttributePending>) -> Self {
    value.set_attr_transform(T::attr_transform().dyn_into().unwrap_throw())
  }
}

impl<T, M, A> Debug for JsProp<T, M, A> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("JsPropOpts")
      .field("name", &self.name)
      .field("on_change", &self.on_change)
      .field("attr", &self.attr)
      .field("attr_name", &self.attr_name)
      .field("attr_static", &self.attr_static)
      .field("attr_transform", &self.attr_transform)
      .finish()
  }
}

pub struct Prop<T> {
  signal: RefSignal<T>,
  js_opts: Option<Signal<JsProp<T, JsPropFinalized, JsPropAttributeFinalized>>>,
  js_opts_setter:
    Option<SignalSetter<JsProp<T, JsPropFinalized, JsPropAttributeFinalized>>>,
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

  pub fn with_js_prop(
    mut self,
    opts: impl Into<JsProp<T, JsPropFinalized, JsPropAttributeFinalized>>,
  ) -> Self {
    let opts = opts.into();
    let (js_opts, js_opts_setter) = use_signal(opts.into());

    self.js_opts = Some(js_opts);
    self.js_opts_setter = Some(js_opts_setter);

    use_effect(move || {
      js_opts.get().on_change.as_ref().map(|on_change| {
        on_change
          .call(
            &JsValue::UNDEFINED,
            (&(js_opts.get().to_js.as_ref().unwrap_throw())(&self.get()),),
          )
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
          .with_js_prop(JsProp::new("greeting")),
        count: Prop::new((0, 0)).with_js_prop(
          JsProp::new("count").set_conversion::<Number>(
            |value| value.clone().as_f64().map(|x| (x as i32, 0)).ok_or(value),
            |value| (value.0 - value.1).into(),
          ),
        ),
      }
    }
  }

  let counter = Counter::default();

  console::log_1(&format!("{:#?}", counter).into());
}
