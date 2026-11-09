use super::{Effect, GLOBAL_STATE, Scope, use_batch, use_priority_effect};
use generational_box::{GenerationalBox, GenerationalRef};
use js_sys::JsString;
use std::{
  any::Any,
  cell::Ref,
  fmt::{Debug, Display},
  marker::PhantomData,
  ops::Deref,
  rc::Rc,
};
use wasm_bindgen::{JsValue, UnwrapThrowExt};

/// A borrowed value read from a [`SignalLike`] source.
#[non_exhaustive]
pub enum SignalRef<T>
where
  T: ?Sized + 'static,
{
  /// A value owned by a reference-counted source.
  Owned(Rc<dyn Any>, Box<dyn Fn(&dyn Any) -> &T>),
  /// A value borrowed from a signal.
  GenRef(GenerationalRef<Ref<'static, T>>),
}

impl<T> Deref for SignalRef<T>
where
  T: ?Sized + 'static,
{
  type Target = T;

  fn deref(&self) -> &Self::Target {
    match self {
      SignalRef::Owned(source, f) => f(&**source),
      SignalRef::GenRef(gen_ref) => &gen_ref,
    }
  }
}

impl<T> Display for SignalRef<T>
where
  T: ?Sized + Display + 'static,
{
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    self.deref().fmt(f)
  }
}

impl<T> Debug for SignalRef<T>
where
  T: ?Sized + Debug + 'static,
{
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    self.deref().fmt(f)
  }
}

/// A readable reactive value.
///
/// Calling [`get`](Self::get) while an effect runs records this source as an
/// automatic dependency.
pub trait SignalLike {
  /// The value exposed by this source.
  type Target: ?Sized + 'static;

  /// Reads the current value and tracks it for the current effect.
  fn get(&self) -> SignalRef<Self::Target>;

  /// Reads the current value without recording an effect dependency.
  fn peek(&self) -> SignalRef<Self::Target> {
    let prev_untracked = GLOBAL_STATE
      .with_borrow_mut(|s| std::mem::replace(&mut s.curr_untracked, true));

    let result = self.get();

    GLOBAL_STATE.with_borrow_mut(|s| {
      s.curr_untracked = prev_untracked;
    });

    result
  }

  /// Maps to a [`SignalLike`] by applying a function to the contained value.
  fn map<F, T>(self, f: F) -> SignalMap<Self, F>
  where
    Self: Sized,
    F: Fn(&Self::Target) -> T,
    T: 'static,
  {
    SignalMap { source: self, f }
  }

  /// A [`SignalLike`] that returns a reference derived from a [`SignalLike`] source
  fn map_ref<F, T>(self, f: F) -> SignalMapRef<Self, F>
  where
    Self: Sized,
    F: Fn(&Self::Target) -> &T + Copy,
    T: ?Sized,
  {
    SignalMapRef { source: self, f }
  }

  /// Chains this source through another signal-like value.
  fn flat_map<F, R, T>(self, f: F) -> SignalFlatMap<Self, F>
  where
    Self: Sized,
    F: Fn(&Self::Target) -> R,
    R: SignalLike<Target = T>,
    T: ?Sized,
  {
    SignalFlatMap { source: self, f }
  }

  /// Flattens a nested signal-like value.
  fn flatten(self) -> SignalFlatten<Self>
  where
    Self: Sized,
    Self::Target: SignalLike,
  {
    SignalFlatten { source: self }
  }
}

impl<F, T> SignalLike for F
where
  T: 'static,
  F: Fn() -> T,
{
  type Target = T;

  fn get(&self) -> SignalRef<Self::Target> {
    SignalRef::Owned(
      Rc::new(self()),
      Box::new(|x| x.downcast_ref::<T>().unwrap_throw()),
    )
  }
}

/// A type-erased signal-like value.
pub struct GenericSignalLike<T>(Rc<dyn SignalLike<Target = T>>)
where
  T: ?Sized;

impl<T> GenericSignalLike<T>
where
  T: ?Sized + 'static,
{
  /// Creates a type-erased signal from a value.
  pub fn source(value: T) -> Self
  where
    T: Sized,
  {
    Self::from(Source::new(value))
  }

  /// Creates a type-erased signal from a signal-like source.
  pub fn from(value: impl SignalLike<Target = T> + 'static) -> Self {
    Self(Rc::new(value))
  }
}

impl<T> Clone for GenericSignalLike<T>
where
  T: ?Sized,
{
  fn clone(&self) -> Self {
    Self(self.0.clone())
  }
}

impl<T> SignalLike for GenericSignalLike<T>
where
  T: ?Sized + 'static,
{
  type Target = T;

  fn get(&self) -> SignalRef<Self::Target> {
    self.0.get()
  }
}

/// Converts a value into a signal-like value.
pub trait IntoSignalLike {
  type Target: ?Sized + 'static;

  /// Converts this value into a signal-like source.
  fn into_signal_like(self)
  -> impl SignalLike<Target = Self::Target> + 'static;

  /// Converts this value into a type-erased signal-like source.
  fn into_generic_signal_like(self) -> GenericSignalLike<Self::Target>
  where
    Self: Sized,
  {
    GenericSignalLike::from(self.into_signal_like())
  }
}

impl IntoSignalLike for &str {
  type Target = String;

  fn into_signal_like(self) -> impl SignalLike<Target = String> + 'static {
    Source::new(self.to_owned())
  }
}

impl<S> IntoSignalLike for S
where
  S: SignalLike + 'static,
{
  type Target = S::Target;

  fn into_signal_like(
    self,
  ) -> impl SignalLike<Target = Self::Target> + 'static {
    self
  }
}

macro_rules! impl_into_signal_like_for_clone {
  ($( $T:ty ),* $(,)?) => {
    $(
      impl IntoSignalLike for $T {
        type Target = $T;

        fn into_signal_like(self) -> impl SignalLike<Target = $T> + 'static {
          Source::new(self.clone())
        }
      }
    )*
  };
}

impl_into_signal_like_for_clone! {
  String, JsString, char,
  JsValue,
  bool,
  f32, f64,
  i8, i16, i32, i64, i128, isize,
  u8, u16, u32, u64, u128, usize,
}

impl<T> IntoSignalLike for Option<T>
where
  T: IntoSignalLike,
  T::Target: Sized + Clone + 'static,
{
  type Target = Option<T::Target>;

  fn into_signal_like(
    self,
  ) -> impl SignalLike<Target = Self::Target> + 'static {
    let signal = self.map(|x| x.into_signal_like());
    move || signal.as_ref().map(|signal| signal.get().clone())
  }
}

/// A [`SignalLike`] produced by mapping another signal.
///
/// This struct is created by [`SignalLike::map`].
#[derive(Debug, Clone, Copy)]
pub struct SignalMap<S, F> {
  source: S,
  f: F,
}

impl<S, T, F, U> SignalLike for SignalMap<S, F>
where
  S: SignalLike<Target = T>,
  T: ?Sized + 'static,
  F: Fn(&T) -> U + 'static,
  U: 'static,
{
  type Target = U;

  fn get(&self) -> SignalRef<Self::Target> {
    let result = (self.f)(&self.source.get());
    Source::new(result).get()
  }
}

/// A [`SignalLike`] produced by mapping through a reference-preserving function.
///
/// This struct is created by [`SignalLike::map_ref`].
#[derive(Debug, Clone, Copy)]
pub struct SignalMapRef<S, F> {
  source: S,
  f: F,
}

impl<S, T, F, U> SignalLike for SignalMapRef<S, F>
where
  S: SignalLike<Target = T>,
  T: ?Sized + 'static,
  F: Fn(&T) -> &U + Copy + 'static,
  U: ?Sized + 'static,
{
  type Target = U;

  fn get(&self) -> SignalRef<Self::Target> {
    match self.source.get() {
      SignalRef::Owned(x, g) => {
        let f = self.f;
        SignalRef::Owned(x, Box::new(move |x| f(g(x))))
      }
      SignalRef::GenRef(gen_ref) => SignalRef::GenRef(
        gen_ref.map(|r| Ref::map(r, |inner| (&self.f)(&inner))),
      ),
    }
  }
}

/// A [`SignalLike`] produced by mapping another signal and flattening nested structure.
///
/// This struct is created by [`SignalLike::flat_map`].
#[derive(Debug, Clone, Copy)]
pub struct SignalFlatMap<S, F> {
  source: S,
  f: F,
}

impl<S, T, F, R, U> SignalLike for SignalFlatMap<S, F>
where
  S: SignalLike<Target = T>,
  T: ?Sized + 'static,
  F: Fn(&T) -> R,
  R: SignalLike<Target = U>,
  U: ?Sized + 'static,
{
  type Target = U;

  fn get(&self) -> SignalRef<Self::Target> {
    let result = (self.f)(&self.source.get());
    result.get()
  }
}

#[derive(Debug, Clone, Copy)]
pub struct SignalFlatten<S> {
  source: S,
}

impl<S> SignalLike for SignalFlatten<S>
where
  S: SignalLike,
  S::Target: SignalLike,
{
  type Target = <S::Target as SignalLike>::Target;

  fn get(&self) -> SignalRef<Self::Target> {
    self.source.get().get()
  }
}

#[derive(Debug, Clone, Copy, Default, Hash)]
pub(super) struct Unknown;

/// A reactive value owned by the current scope.
///
/// Read it through [`SignalLike::get`] or [`SignalLike::peek`], and mutate it
/// through the paired [`SignalSetter`] returned by [`use_signal`].
/// A reactive value that notifies dependents when it changes.
pub struct Signal<T> {
  pub(super) effects: GenerationalBox<Vec<Effect>>,
  pub(super) value: GenerationalBox<Box<dyn Any>>,
  phantom: PhantomData<T>,
}

impl<T> Signal<T>
where
  T: 'static,
{
  pub(super) fn new(scope: &Scope, value: T) -> Self {
    Self {
      effects: scope.owner.insert(vec![]),
      value: scope.owner.insert(Box::new(value)),
      phantom: PhantomData,
    }
  }

  pub(crate) fn transmute<U>(&self) -> Signal<U> {
    Signal {
      effects: self.effects,
      value: self.value,
      phantom: PhantomData,
    }
  }
}

impl<T> SignalLike for Signal<T>
where
  T: 'static,
{
  type Target = T;

  fn get(&self) -> SignalRef<Self::Target> {
    GLOBAL_STATE.with_borrow(|s| {
      if let Some(curr_effect) = s.curr_effect
        && !s.curr_untracked
      {
        curr_effect.inner.write().deps.push(self.transmute());
        self.effects.write().push(curr_effect);
      }
    });

    SignalRef::GenRef(
      self
        .value
        .read()
        .map(|r| Ref::map(r, |value| value.downcast_ref::<T>().unwrap_throw())),
    )
  }
}

impl<T> Debug for Signal<T> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Signal")
      .field("effects", &self.effects.read())
      .field("value", &self.value.read())
      .finish()
  }
}

impl<T> PartialEq for Signal<T> {
  fn eq(&self, other: &Self) -> bool {
    GenerationalBox::ptr_eq(&self.value, &other.value)
  }
}

impl<T> Eq for Signal<T> {}

impl<T> Clone for Signal<T> {
  fn clone(&self) -> Self {
    Self {
      effects: self.effects.clone(),
      value: self.value.clone(),
      phantom: PhantomData,
    }
  }
}

impl<T> Copy for Signal<T> {}

/// The write handle paired with a [`Signal`].
pub struct SignalSetter<T>(pub(super) Signal<T>);

impl<T> SignalSetter<T>
where
  T: 'static,
{
  fn queue<F>(&self, f: Option<F>)
  where
    F: FnOnce() + 'static,
  {
    if GLOBAL_STATE.with_borrow(|s| s.curr_batch) {
      GLOBAL_STATE.with_borrow_mut(|s| {
        if let Some(f) = f {
          s.curr_batch_updaters.push(Box::new(f));
        }

        for &effect in self.0.effects.read().iter() {
          if effect.priority {
            s.curr_batch_priority_effects.push(effect);
          } else {
            s.curr_batch_effects.push(effect);
          }
        }
      });
    } else {
      use_batch(|| self.queue(f));
    }
  }

  /// Replaces the value immediately and notifies dependent effects.
  pub fn force_set(&self, value: T) {
    self.set_silently(value);
    self.queue(None::<fn()>);
  }

  /// Queues replacement of the value and notifies dependent effects.
  pub fn set(&self, value: T) {
    let signal = self.0;
    self.queue(Some(move || *signal.value.write() = Box::new(value)));
  }

  /// Replaces the value without notifying dependent effects.
  pub fn set_silently(&self, value: T) {
    *self.0.value.write() = Box::new(value);
  }

  /// Replaces the value, notifying dependents only when it differs.
  pub fn set_eq(&self, value: T)
  where
    T: PartialEq,
  {
    let eq = {
      let current_value_ref = self.0.value.read();
      let current_value = current_value_ref.downcast_ref::<T>().unwrap_throw();

      &value == current_value
    };

    if !eq {
      self.set(value);
    } else {
      self.set_silently(value);
    }
  }

  /// Mutates the value in place and notifies dependent effects.
  pub fn update_mut(&self, f: impl FnOnce(&mut T) + 'static) {
    self.update_mut_silently(f);
    self.queue(None::<fn()>);
  }

  /// Mutates the value in place without notifying dependent effects.
  pub fn update_mut_silently(&self, f: impl FnOnce(&mut T) + 'static) {
    f(self.0.value.write().downcast_mut().unwrap_throw());
  }

  /// Replaces the value with the result of `f` and notifies dependents.
  pub fn update(&self, f: impl FnOnce(&T) -> T + 'static) {
    let value = f(self.0.value.read().downcast_ref().unwrap_throw());
    self.set(value);
  }

  /// Replaces the value with the result of `f` without notifying dependents.
  pub fn update_silently(&self, f: impl FnOnce(&T) -> T + 'static) {
    let value = f(self.0.value.read().downcast_ref().unwrap_throw());
    self.set_silently(value);
  }

  /// Replaces the value with the result of `f`, notifying only on a change.
  pub fn update_eq(&self, f: impl FnOnce(&T) -> T + 'static)
  where
    T: PartialEq,
  {
    let value = f(self.0.value.read().downcast_ref().unwrap_throw());
    self.set_eq(value);
  }

  pub(crate) fn transmute<U>(&self) -> SignalSetter<U> {
    SignalSetter(self.0.transmute())
  }
}

impl<T> Debug for SignalSetter<T> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_tuple("SignalSetter").field(&self.0).finish()
  }
}

impl<T> Clone for SignalSetter<T> {
  fn clone(&self) -> Self {
    Self(self.0.clone())
  }
}

impl<T> Copy for SignalSetter<T> {}

/// A non-reactive signal-like source.
#[derive(Debug)]
pub struct Source<T>(Rc<T>);

impl<T> Source<T> {
  /// Creates a non-reactive signal-like source.
  pub fn new(value: T) -> Self {
    Self(Rc::new(value))
  }
}

impl<T> Clone for Source<T> {
  fn clone(&self) -> Self {
    Self(self.0.clone())
  }
}

impl<T> SignalLike for Source<T>
where
  T: 'static,
{
  type Target = T;

  fn get(&self) -> SignalRef<Self::Target> {
    SignalRef::Owned(
      self.0.clone(),
      Box::new(|x| x.downcast_ref().unwrap_throw()),
    )
  }
}

/// A signal whose source can be replaced with another [`SignalLike`] value.
pub struct RefSignal<T>(
  Signal<GenericSignalLike<T>>,
  SignalSetter<GenericSignalLike<T>>,
);

impl<T> RefSignal<T>
where
  T: 'static,
{
  /// Replaces the source immediately and notifies dependent effects.
  pub fn force_set(&self, value: impl IntoSignalLike<Target = T> + 'static) {
    self.1.force_set(value.into_generic_signal_like());
  }

  /// Queues replacement of the source and notifies dependent effects.
  pub fn set(&self, value: impl IntoSignalLike<Target = T> + 'static) {
    self.1.set(value.into_generic_signal_like());
  }

  /// Replaces the source without notifying dependent effects.
  pub fn set_silently(&self, value: impl IntoSignalLike<Target = T> + 'static) {
    self.1.set_silently(value.into_generic_signal_like());
  }
}

impl<T> SignalLike for RefSignal<T>
where
  T: 'static,
{
  type Target = T;

  fn get(&self) -> SignalRef<Self::Target> {
    self.0.get().get()
  }
}

impl<T> Debug for RefSignal<T> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_tuple("RefSignal").field(&self.0).finish()
  }
}

impl<T> Default for RefSignal<T>
where
  T: Default + 'static,
{
  fn default() -> Self {
    use_ref(T::default())
  }
}

impl<T> PartialEq for RefSignal<T> {
  fn eq(&self, other: &Self) -> bool {
    self.0 == other.0
  }
}

impl<T> Eq for RefSignal<T> {}

impl<T> Clone for RefSignal<T> {
  fn clone(&self) -> Self {
    Self(self.0.clone(), self.1.clone())
  }
}

impl<T> Copy for RefSignal<T> {}

pub struct Context<T>(pub(super) RefSignal<T>);

impl<T> SignalLike for Context<T>
where
  T: 'static,
{
  type Target = T;

  fn get(&self) -> SignalRef<Self::Target> {
    self.0.get()
  }
}

impl<T> Debug for Context<T> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_tuple("Context").field(&self.0).finish()
  }
}

impl<T> PartialEq for Context<T> {
  fn eq(&self, other: &Self) -> bool {
    self.0 == other.0
  }
}

impl<T> Eq for Context<T> {}

impl<T> Clone for Context<T> {
  fn clone(&self) -> Self {
    Self(self.0.clone())
  }
}

impl<T> Copy for Context<T> {}

/// Creates a reactive signal and its setter in the current scope.
pub fn use_signal<T>(value: T) -> (Signal<T>, SignalSetter<T>)
where
  T: 'static,
{
  let signal = Scope::with_current_scope(|scope| Signal::new(scope, value));
  (signal, SignalSetter(signal))
}

/// Creates a signal whose source can be replaced with another [`SignalLike`] value.
pub fn use_ref<T>(value: T) -> RefSignal<T>
where
  T: 'static,
{
  use_ref_from_signal(Source::new(value))
}

/// Creates a reactive reference from an existing signal.
pub fn use_ref_from_signal<T>(
  signal: impl SignalLike<Target = T> + 'static,
) -> RefSignal<T>
where
  T: 'static,
{
  let signal = GenericSignalLike::from(signal);
  let (signal, signal_setter) = use_signal(signal);
  RefSignal(signal, signal_setter)
}

/// Memoizes a value using an equality comparison.
pub fn use_memo_eq<T>(
  mut f: impl FnMut() -> T + 'static,
) -> impl SignalLike<Target = T> + Copy + 'static
where
  T: PartialEq + 'static,
{
  let (memo, memo_setter) = use_signal(None::<T>);
  let (memo, memo_setter) =
    (memo.transmute::<T>(), memo_setter.transmute::<T>());

  let mut first_time = true;

  use_priority_effect(move || {
    if first_time {
      memo_setter.force_set(f());
    } else {
      memo_setter.set_eq(f());
    }

    first_time = false;
  });

  memo
}

struct NotEq<T>(T);

impl<T> PartialEq for NotEq<T> {
  fn eq(&self, _: &Self) -> bool {
    false
  }
}

/// Creates a derived signal that updates when values read by `f` change.
pub fn use_memo<T>(
  mut f: impl FnMut() -> T + 'static,
) -> impl SignalLike<Target = T> + Copy + 'static
where
  T: 'static,
{
  use_memo_eq(move || NotEq(f())).map_ref(|x| &x.0)
}
