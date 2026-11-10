use super::{Context, JsConversion, Setup};
use crate::{
  IntoSignalLike, Source,
  scope::{
    RefSignal, Signal, SignalLike, SignalRef, SignalSetter, use_ref,
    use_ref_from_signal, use_signal,
  },
};
use js_sys::{
  Boolean, Function, JsGeneric, JsNullable, JsString, Number, Object,
};
use std::{fmt::Debug, marker::PhantomData, thread::LocalKey};
use wasm_bindgen::{JsCast, JsValue, prelude::wasm_bindgen};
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

/// The JavaScript attribute type used when exporting a property.
pub trait AttributeType: JsCast + JsGeneric {
  /// Returns the function that converts attribute text into this type.
  fn attr_transform() -> Function<fn(JsString) -> Self>;
}

macro_rules! impl_for_js_cast {
  ($($T:path: $F:expr $(,)?)*) => {
    $(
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

impl<T> AttributeType for JsNullable<T>
where
  T: AttributeType,
{
  fn attr_transform() -> Function<fn(JsString) -> Self> {
    T::attr_transform().unchecked_into()
  }
}

/// Metadata describing a component property attribute.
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
  /// Creates attribute metadata with the supplied text conversion.
  pub fn new(f: Function<fn(JsString) -> J>) -> Self {
    Self {
      name: None,
      unobserved: false,
      transform: f.unchecked_into(),
      phantom: PhantomData,
    }
  }

  /// Sets the HTML attribute name.
  pub fn name(mut self, name: impl Into<JsString>) -> Self {
    self.name = Some(name.into());
    self
  }

  /// Prevents changes to the attribute from updating the property.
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

/// A configurable component property.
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
  /// Creates a property with its default value.
  pub fn new(default_value: T) -> Self {
    let default_value = use_ref(default_value);

    Self {
      default_value,
      value: use_ref_from_signal(default_value),
      js_name: use_ref(None::<JsString>),
      from_js: use_ref::<Option<Box<dyn Fn(JsValue) -> Result<T, JsValue>>>>(
        None,
      ),
      to_js: use_ref::<Option<Box<dyn Fn(&T) -> JsValue>>>(None),
      attr: use_signal(None),
      phantom: PhantomData,
    }
  }

  /// Configures the property's default JavaScript conversion.
  pub fn default_js_conversion(self) -> Prop<T, T::JsType>
  where
    T: JsConversion,
  {
    self.from_js.set(Source::new(Some(Box::new(|x: JsValue| {
      T::from_js(x.clone().unchecked_into::<T::JsType>()).map_err(|_| x)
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

  /// Configures custom JavaScript conversions for this property.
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
        from_js(x.clone().unchecked_into::<J>()).map_err(|_| x)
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

  /// Replaces this property's reactive value.
  pub fn set(&self, value: impl IntoSignalLike<Target = T> + 'static) {
    let value = value.into_signal_like();
    self.value.force_set(value);
  }

  /// Restores this property's default value.
  pub fn set_default(&self) {
    self.value.force_set(self.default_value);
  }
}

impl<T, J> Prop<T, J> {
  /// Sets the JavaScript property name.
  pub fn js_name(self, name: impl Into<JsString>) -> Self {
    self.js_name.set(Some(name.into()));
    self
  }

  /// Completes property configuration.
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
  /// Configures the default attribute conversion for this property.
  pub fn default_attribute(self) -> Self
  where
    J: AttributeType,
  {
    let attr = PropAttribute::new(J::attr_transform());
    self.attr.1.set(Some(attr.type_erased()));
    self
  }

  /// Configures custom attribute metadata for this property.
  pub fn attribute(self, attr: PropAttribute<T, J>) -> Self {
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

/// A component property backed by context.
pub struct ContextProp<T, J = ()>
where
  T: 'static,
{
  pub(super) context: &'static LocalKey<Context<T>>,
  pub(super) prop: Prop<Option<T>, J>,
}

impl<T> ContextProp<T>
where
  T: Default + 'static,
{
  /// Creates a context-backed property.
  pub fn new(context: &'static LocalKey<Context<T>>) -> Self {
    Self {
      context,
      prop: Prop::new(None),
    }
  }

  /// Configures the property's default JavaScript conversion.
  pub fn default_js_conversion(
    self,
  ) -> ContextProp<T, <Option<T> as JsConversion>::JsType>
  where
    Option<T>: JsConversion,
  {
    ContextProp {
      context: self.context,
      prop: self.prop.default_js_conversion(),
    }
  }

  /// Configures custom JavaScript conversions for this property.
  pub fn js_conversion<J>(
    self,
    from_js: impl Fn(J) -> Result<Option<T>, J> + 'static,
    to_js: impl Fn(&Option<T>) -> J + 'static,
  ) -> ContextProp<T, J>
  where
    J: JsGeneric,
  {
    ContextProp {
      context: self.context,
      prop: self.prop.js_conversion(from_js, to_js),
    }
  }

  /// Replaces this property's reactive value.
  pub fn set(&self, value: impl IntoSignalLike<Target = Option<T>> + 'static) {
    self.prop.set(value);
  }

  /// Restores this property's default value.
  pub fn set_default(&self) {
    self.prop.set_default();
  }
}

impl<T, J> ContextProp<T, J> {
  /// Sets the JavaScript property name.
  pub fn js_name(self, name: impl Into<JsString>) -> Self {
    Self {
      context: self.context,
      prop: self.prop.js_name(name),
    }
  }

  /// Completes property configuration.
  pub fn finish(self) -> ContextProp<T> {
    ContextProp {
      context: self.context,
      prop: self.prop.finish(),
    }
  }
}

impl<T, J> ContextProp<T, J>
where
  T: 'static,
  J: JsGeneric,
{
  /// Configures the default attribute conversion for this property.
  pub fn default_attribute(self) -> Self
  where
    J: AttributeType,
  {
    Self {
      context: self.context,
      prop: self.prop.default_attribute(),
    }
  }

  /// Configures custom attribute metadata for this property.
  pub fn attribute(self, attr: PropAttribute<Option<T>, J>) -> Self {
    Self {
      context: self.context,
      prop: self.prop.attribute(attr),
    }
  }
}

impl<T> SignalLike for ContextProp<T>
where
  T: 'static,
{
  type Target = <Prop<Option<T>> as SignalLike>::Target;

  fn get(&self) -> SignalRef<Self::Target> {
    self.prop.get()
  }
}

impl<T> From<ContextProp<T>> for JsValue
where
  T: 'static,
{
  fn from(prop: ContextProp<T>) -> Self {
    prop.prop.into()
  }
}

impl<T, J> Debug for ContextProp<T, J> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_tuple("ContextProp").field(&self.prop).finish()
  }
}

impl<T, J> Clone for ContextProp<T, J> {
  fn clone(&self) -> Self {
    Self {
      context: self.context,
      prop: self.prop.clone(),
    }
  }
}

impl<T, J> Copy for ContextProp<T, J> {}

/// Describes the properties accepted by a component.
pub trait Props: Default + Copy + 'static {
  /// Returns the Rust struct name for this property collection.
  fn struct_name() -> &'static str;

  /// Returns setup entries for every property.
  fn describe(&self) -> Vec<Box<dyn Setup>>;

  /// Configures every property on the component host element.
  fn setup(&self, html_element: &HtmlElement) {
    for entry in self.describe() {
      entry.setup(html_element);
    }
  }
}
