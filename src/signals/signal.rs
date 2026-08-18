use super::{
  Effect, GLOBAL_STATE, Global, Scope, use_batch, use_priority_effect,
};
use generational_box::{GenerationalBox, GenerationalRef};
use std::{
  any::Any,
  cell::Ref,
  fmt::{Debug, Display},
  marker::PhantomData,
  ops::Deref,
};

#[non_exhaustive]
pub enum SignalRef<T> {
  Owned(T),
  #[allow(private_interfaces)]
  Signal(GenerationalRef<Ref<'static, SignalInner>>),
}

impl<T> Deref for SignalRef<T>
where
  T: 'static,
{
  type Target = T;

  fn deref(&self) -> &Self::Target {
    match self {
      SignalRef::Owned(val) => val,
      SignalRef::Signal(gen_ref) => gen_ref
        .value
        .downcast_ref::<T>()
        .expect("value has wrong type"),
    }
  }
}

impl<T> Display for SignalRef<T>
where
  T: Display + 'static,
{
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    self.deref().fmt(f)
  }
}

impl<T> Debug for SignalRef<T>
where
  T: Debug + 'static,
{
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    self.deref().fmt(f)
  }
}

pub trait SignalLike {
  type Target;
  type Ref: Deref<Target = Self::Target>;

  fn get(&self) -> Self::Ref;

  fn peek(&self) -> Self::Ref {
    let prev_untracked = Global::with_mut(GLOBAL_STATE, |s| {
      let prev_untracked = s.curr_untracked;
      s.curr_untracked = false;

      prev_untracked
    });

    let result = self.get();

    Global::with_mut(GLOBAL_STATE, |s| {
      s.curr_untracked = prev_untracked;
    });

    result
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
  pub(super) fn new(value: T) -> Self {
    Self {
      inner: Scope::with_current_scope(|scope| {
        scope.owner.insert(SignalInner {
          value: Box::new(value),
          effects: vec![],
        })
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
  type Ref = SignalRef<T>;

  fn get(&self) -> Self::Ref {
    Global::with(GLOBAL_STATE, |s| {
      if let Some(curr_effect) = s.curr_effect
        && !s.curr_untracked
      {
        curr_effect.inner.write().deps.push(self.transmute());
        self.inner.write().effects.push(curr_effect);
      }
    });

    SignalRef::Signal(self.inner.read())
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
    self.0.inner.write().value = Box::new(value);
    self.queue(None::<fn()>);
  }

  pub fn set(&self, value: T) {
    let signal = self.0;
    self.queue(Some(move || signal.inner.write().value = Box::new(value)));
  }

  pub(crate) fn set_box(&self, value: Box<dyn Any>) {
    let signal = self.0;
    self.queue(Some(move || signal.inner.write().value = value));
  }

  pub fn update_mut(&self, f: impl FnOnce(&mut T) + 'static) {
    f(self
      .0
      .inner
      .write()
      .value
      .downcast_mut::<T>()
      .expect("value has wrong type"));

    self.queue(None::<fn()>);
  }

  pub fn update(&self, f: impl FnOnce(&T) -> T + 'static) {
    let value = f(self
      .0
      .inner
      .write()
      .value
      .downcast_mut::<T>()
      .expect("value has wrong type"));

    self.set(value);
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

impl<F, T> SignalLike for F
where
  T: 'static,
  F: Fn() -> T,
{
  type Target = T;
  type Ref = SignalRef<T>;

  fn get(&self) -> Self::Ref {
    SignalRef::Owned(self())
  }
}

pub struct RefSignal<T>(SignalSetter<T>);

impl<T> RefSignal<T>
where
  T: 'static,
{
  pub(crate) fn transmute<U>(&self) -> RefSignal<U> {
    RefSignal(self.0.transmute())
  }
}

impl<T> SignalLike for RefSignal<T>
where
  T: 'static,
{
  type Target = T;
  type Ref = SignalRef<T>;

  fn get(&self) -> Self::Ref {
    self.0.0.get()
  }
}

impl<T> Deref for RefSignal<T> {
  type Target = SignalSetter<T>;

  fn deref(&self) -> &Self::Target {
    &self.0
  }
}

impl<T> Debug for RefSignal<T> {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_tuple("RefSignal").field(&self.0).finish()
  }
}

impl<T> PartialEq for RefSignal<T> {
  fn eq(&self, other: &Self) -> bool {
    self.0.0 == other.0.0
  }
}

impl<T> Eq for RefSignal<T> {}

impl<T> Clone for RefSignal<T> {
  fn clone(&self) -> Self {
    Self(self.0.clone())
  }
}

impl<T> Copy for RefSignal<T> {}

impl<T> From<RefSignal<T>> for Signal<T> {
  fn from(value: RefSignal<T>) -> Self {
    value.0.0
  }
}

pub fn use_signal<T>(value: T) -> (Signal<T>, SignalSetter<T>)
where
  T: 'static,
{
  let signal = Signal::new(value);
  (signal, SignalSetter(signal))
}

pub fn use_ref<T>(value: T) -> RefSignal<T>
where
  T: 'static,
{
  RefSignal(use_signal(value).1)
}

pub fn use_memo<T>(mut f: impl FnMut() -> T + 'static) -> Signal<T>
where
  T: 'static,
{
  let memo = Signal::new(None::<T>);
  let memo = memo.transmute::<T>();
  let set_memo = SignalSetter(memo);

  let mut first_time = true;

  use_priority_effect(move || {
    if first_time {
      set_memo.force_set(f());
    } else {
      set_memo.set(f());
    }

    first_time = false;
  });

  memo
}
