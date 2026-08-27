use super::{Effect, GLOBAL_STATE, Scope, use_batch, use_priority_effect};
use crate::global::Global;
use generational_box::{GenerationalBox, GenerationalRef};
use std::{
  any::Any,
  cell::Ref,
  fmt::{Debug, Display},
  marker::PhantomData,
  ops::Deref,
  rc::Rc,
};
use wasm_bindgen::UnwrapThrowExt;

#[non_exhaustive]
pub enum SignalRef<T>
where
  T: ?Sized + 'static,
{
  Owned(Rc<dyn Any>, Box<dyn Fn(&dyn Any) -> &T>),
  GenRef(GenerationalRef<Ref<'static, T>>),
}

impl<T> Deref for SignalRef<T>
where
  T: ?Sized + 'static,
{
  type Target = T;

  fn deref(&self) -> &Self::Target {
    match self {
      SignalRef::Owned(source, f) => f(source),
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

pub trait SignalLike {
  type Target: ?Sized + 'static;

  fn get(&self) -> SignalRef<Self::Target>;

  fn peek(&self) -> SignalRef<Self::Target> {
    let prev_untracked = Global::with_mut(GLOBAL_STATE, |s| {
      std::mem::replace(&mut s.curr_untracked, true)
    });

    let result = self.get();

    Global::with_mut(GLOBAL_STATE, |s| {
      s.curr_untracked = prev_untracked;
    });

    result
  }

  fn map<F, T>(self, f: F) -> SignalMap<Self, F>
  where
    Self: Sized,
    F: Fn(&Self::Target) -> &T,
    T: ?Sized,
  {
    SignalMap { source: self, f }
  }
}

impl<T> SignalLike for Rc<T>
where
  T: 'static,
{
  type Target = T;

  fn get(&self) -> SignalRef<Self::Target> {
    SignalRef::Owned(
      self.clone(),
      Box::new(|x| x.downcast_ref().unwrap_throw()),
    )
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

#[derive(Debug, Clone, Copy)]
pub struct SignalMap<S, F> {
  source: S,
  f: F,
}

impl<S, T, F, U> SignalLike for SignalMap<S, F>
where
  S: SignalLike<Target = T>,
  T: 'static,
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

pub(super) struct SignalInner {
  pub(super) effects: Vec<Effect>,
  pub(super) value: Box<dyn Any>,
}

impl Debug for SignalInner {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("SignalInner")
      .field("effects", &self.effects)
      .field("value", &self.value)
      .finish()
  }
}

#[derive(Debug, Clone, Copy, Default, Hash)]
pub(super) struct Unknown;

pub struct Signal<T> {
  pub(super) inner: GenerationalBox<SignalInner>,
  phantom: PhantomData<T>,
}

impl<T> Signal<T>
where
  T: 'static,
{
  pub(super) fn new(scope: &Scope, value: T) -> Self {
    Self {
      inner: scope.owner.insert(SignalInner {
        value: Box::new(value),
        effects: vec![],
      }),
      phantom: PhantomData,
    }
  }

  pub(crate) fn transmute<U>(&self) -> Signal<U> {
    Signal {
      inner: self.inner,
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
    Global::with(GLOBAL_STATE, |s| {
      if let Some(curr_effect) = s.curr_effect
        && !s.curr_untracked
      {
        curr_effect.inner.write().deps.push(self.transmute());
        self.inner.write().effects.push(curr_effect);
      }
    });

    SignalRef::GenRef(self.inner.read().map(|r| {
      Ref::map(r, |inner| inner.value.downcast_ref::<T>().unwrap_throw())
    }))
  }
}

impl<T> Debug for Signal<T> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Signal")
      .field("inner", &self.inner.read())
      .finish()
  }
}

impl<T> PartialEq for Signal<T> {
  fn eq(&self, other: &Self) -> bool {
    GenerationalBox::ptr_eq(&self.inner, &other.inner)
  }
}

impl<T> Eq for Signal<T> {}

impl<T> Clone for Signal<T> {
  fn clone(&self) -> Self {
    Self {
      inner: self.inner.clone(),
      phantom: PhantomData,
    }
  }
}

impl<T> Copy for Signal<T> {}

pub struct SignalSetter<T>(pub(super) Signal<T>);

impl<T> SignalSetter<T>
where
  T: 'static,
{
  fn queue<F>(&self, f: Option<F>)
  where
    F: FnOnce() + 'static,
  {
    if Global::with(GLOBAL_STATE, |s| s.curr_batch) {
      Global::with_mut(GLOBAL_STATE, |s| {
        if let Some(f) = f {
          s.curr_batch_updaters.push(Box::new(f));
        }

        for &effect in &self.0.inner.read().effects {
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

  pub fn force_set(&self, value: T) {
    self.set_silently(value);
    self.queue(None::<fn()>);
  }

  pub fn set(&self, value: T) {
    let signal = self.0;
    self.queue(Some(move || signal.inner.write().value = Box::new(value)));
  }

  pub fn set_silently(&self, value: T) {
    self.0.inner.write().value = Box::new(value);
  }

  pub fn set_eq(&self, value: T)
  where
    T: PartialEq,
  {
    let signal_ref = self.0.inner.read();
    let current_value = signal_ref.value.downcast_ref::<T>().unwrap_throw();

    if &value != current_value {
      self.set(value);
    } else {
      self.set_silently(value);
    }
  }

  pub fn update_mut(&self, f: impl FnOnce(&mut T) + 'static) {
    self.update_mut_silently(f);
    self.queue(None::<fn()>);
  }

  pub fn update_mut_silently(&self, f: impl FnOnce(&mut T) + 'static) {
    f(self
      .0
      .inner
      .write()
      .value
      .downcast_mut::<T>()
      .unwrap_throw());
  }

  pub fn update(&self, f: impl FnOnce(&T) -> T + 'static) {
    let value = f(self.0.inner.read().value.downcast_ref::<T>().unwrap_throw());
    self.set(value);
  }

  pub fn update_silently(&self, f: impl FnOnce(&T) -> T + 'static) {
    let value = f(self.0.inner.read().value.downcast_ref::<T>().unwrap_throw());
    self.set_silently(value);
  }

  pub fn update_eq(&self, f: impl FnOnce(&T) -> T + 'static)
  where
    T: PartialEq,
  {
    let value = f(self.0.inner.read().value.downcast_ref::<T>().unwrap_throw());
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

pub enum MaybeSignal<T> {
  Source(T),
  Signal(Box<dyn SignalLike<Target = T>>),
}

impl<T> Debug for MaybeSignal<T>
where
  T: Debug + 'static,
{
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      Self::Source(x) => f.debug_tuple("Source").field(x).finish(),
      Self::Signal(x) => f.debug_tuple("Signal").field(&*x.get()).finish(),
    }
  }
}

impl<T> PartialEq for MaybeSignal<T>
where
  T: PartialEq + 'static,
{
  fn eq(&self, other: &Self) -> bool {
    match (self, other) {
      (Self::Source(x), Self::Source(y)) => x == y,
      (Self::Signal(x), Self::Signal(y)) => &*x.get() == &*y.get(),
      _ => false,
    }
  }
}

impl<S, T> From<S> for MaybeSignal<T>
where
  S: SignalLike<Target = T> + 'static,
{
  fn from(value: S) -> Self {
    Self::Signal(Box::new(value))
  }
}

#[derive(Debug, Clone, Copy, Default, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Source<T>(pub T);

impl<T> From<Source<T>> for MaybeSignal<T> {
  fn from(value: Source<T>) -> Self {
    Self::Source(value.0)
  }
}

pub struct RefSignal<T>(Signal<MaybeSignal<T>>, SignalSetter<MaybeSignal<T>>);

impl<T> RefSignal<T>
where
  T: 'static,
{
  pub fn force_set(&self, value: impl Into<MaybeSignal<T>>) {
    self.1.force_set(value.into());
  }

  pub fn set(&self, value: impl Into<MaybeSignal<T>>) {
    self.1.set(value.into());
  }

  pub fn set_silently(&self, value: impl Into<MaybeSignal<T>>) {
    self.1.set_silently(value.into());
  }

  pub fn set_eq(&self, value: impl Into<MaybeSignal<T>>)
  where
    T: PartialEq,
  {
    self.1.set_eq(value.into());
  }
}

impl<T> SignalLike for RefSignal<T>
where
  T: 'static,
{
  type Target = T;

  fn get(&self) -> SignalRef<Self::Target> {
    match &*self.0.get() {
      MaybeSignal::Signal(signal_like) => signal_like.get(),
      MaybeSignal::Source(_) => {
        SignalRef::GenRef(self.0.inner.read().map(|r| {
          Ref::map(r, |inner| {
            inner
              .value
              .downcast_ref::<MaybeSignal<T>>()
              .map(|value| match value {
                // Mbs::Source variant
                MaybeSignal::Source(value) => value,
                _ => unreachable!(),
              })
              .unwrap_throw()
          })
        }))
      }
    }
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
    use_ref(Source(T::default()))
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

pub fn use_signal<T>(value: T) -> (Signal<T>, SignalSetter<T>)
where
  T: 'static,
{
  let signal = Scope::with_current_scope(|scope| Signal::new(scope, value));
  (signal, SignalSetter(signal))
}

pub fn use_ref<T>(value: impl Into<MaybeSignal<T>>) -> RefSignal<T>
where
  T: 'static,
{
  let (signal, signal_setter) = use_signal(value.into());
  RefSignal(signal, signal_setter)
}

pub fn use_memo<T>(mut f: impl FnMut() -> T + 'static) -> Signal<T>
where
  T: 'static,
{
  let (memo, memo_setter) = use_signal(None::<T>);
  let (memo, memo_setter) =
    (memo.transmute::<T>(), memo_setter.transmute::<T>());

  let mut first_time = true;

  use_priority_effect(move || {
    if first_time {
      memo_setter.force_set(f());
    } else {
      memo_setter.set(f());
    }

    first_time = false;
  });

  memo
}
