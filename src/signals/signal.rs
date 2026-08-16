use super::Effect;
use super::{GlobalState, use_batch};
use generational_box::{GenerationalBox, GenerationalRef};
use std::{
  any::Any,
  cell::Ref,
  fmt::{Debug, Display},
  marker::PhantomData,
  ops::Deref,
};

pub trait SignalLike<T>
where
  T: ?Sized,
{
  type Ref: Deref<Target = T>;

  fn get(&self) -> Self::Ref;
}

impl<T, F> SignalLike<T> for F
where
  F: Fn() -> T,
{
  type Ref = Box<T>;

  fn get(&self) -> Self::Ref {
    Box::new(self())
  }
}

pub(super) struct SignalInner {
  pub effects: Vec<Effect>,
  pub value: Box<dyn Any>,
}

pub struct SignalRef<T> {
  gen_ref: GenerationalRef<Ref<'static, SignalInner>>,
  phantom: PhantomData<T>,
}

impl<T> Deref for SignalRef<T>
where
  T: 'static,
{
  type Target = T;

  fn deref(&self) -> &Self::Target {
    self
      .gen_ref
      .value
      .downcast_ref::<T>()
      .expect("value has wrong type")
  }
}

impl<T> Debug for SignalRef<T>
where
  T: 'static + Debug,
{
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    Debug::fmt(self.deref(), f)
  }
}

impl<T> Display for SignalRef<T>
where
  T: 'static + Display,
{
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    Display::fmt(self.deref(), f)
  }
}

#[derive(Debug)]
pub struct Signal<T> {
  pub(super) inner: GenerationalBox<SignalInner>,
  pub(super) phantom: PhantomData<T>,
}

impl<T> Signal<T>
where
  T: 'static,
{
  fn peek(&self) -> SignalRef<T> {
    SignalRef {
      gen_ref: self.inner.read(),
      phantom: PhantomData,
    }
  }
}

impl<T> SignalLike<T> for Signal<T>
where
  T: 'static,
{
  type Ref = SignalRef<T>;

  fn get(&self) -> Self::Ref {
    GlobalState::with(|s| {
      if let Some(curr_effect) = s.curr_effect
        && !s.curr_untracked
      {
        curr_effect.inner.write().deps.push(self.inner);
        self.inner.write().effects.push(curr_effect);
      }

      self.peek()
    })
  }
}

impl<T> PartialEq for Signal<T> {
  fn eq(&self, other: &Self) -> bool {
    GenerationalBox::ptr_eq(&self.inner, &other.inner)
  }
}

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
  pub fn set(&self, value: T) {
    if GlobalState::with(|s| s.curr_batch) {
      GlobalState::with_mut(|s| {
        s.curr_batch_setters.push((self.0.inner, Box::new(value)));

        for &effect in &self.0.inner.read().effects {
          if effect.inner.read().pure {
            s.curr_batch_pure_effects.push(effect);
          } else {
            s.curr_batch_effects.push(effect);
          }
        }
      });
    } else {
      use_batch(|| self.set(value));
    }
  }

  pub fn update(&self, f: impl FnOnce(&mut T)) {
    f(&mut self
      .0
      .inner
      .write()
      .value
      .downcast_mut()
      .expect("value has wrong type"));

    if GlobalState::with(|s| s.curr_batch) {
      GlobalState::with_mut(|s| {
        for &effect in &self.0.inner.read().effects {
          if effect.inner.read().pure {
            s.curr_batch_pure_effects.push(effect);
          } else {
            s.curr_batch_effects.push(effect);
          }
        }
      });
    }
  }
}

impl<T> Clone for SignalSetter<T> {
  fn clone(&self) -> Self {
    Self(self.0.clone())
  }
}

impl<T> Copy for SignalSetter<T> {}
