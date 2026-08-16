use super::{Effect, GlobalState, use_batch};
use generational_box::{GenerationalBox, GenerationalRef};
use std::{any::Any, cell::Ref, fmt::Debug, marker::PhantomData, ops::Deref};

#[non_exhaustive]
pub enum SignalLikeRef<T> {
  #[doc(hidden)]
  Owned(T),
  #[doc(hidden)]
  #[allow(private_interfaces)]
  Signal(GenerationalRef<Ref<'static, SignalInner>>),
}

impl<T> Deref for SignalLikeRef<T>
where
  T: 'static,
{
  type Target = T;

  fn deref(&self) -> &Self::Target {
    match self {
      SignalLikeRef::Owned(val) => val,
      SignalLikeRef::Signal(gen_ref) => gen_ref
        .value
        .downcast_ref::<T>()
        .expect("value has wrong type"),
    }
  }
}

pub trait SignalLike<T> {
  fn get(&self) -> SignalLikeRef<T>;
}

impl<T, F> SignalLike<T> for F
where
  F: Fn() -> T,
{
  fn get(&self) -> SignalLikeRef<T> {
    SignalLikeRef::Owned(self())
  }
}

pub(super) struct SignalInner {
  pub(super) effects: Vec<Effect>,
  pub(super) value: Box<dyn Any>,
}

pub(super) struct Unknown;

#[derive(Debug)]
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
      inner: GlobalState::with(|s| {
        s.curr_scope.read().owner.insert(SignalInner {
          value: Box::new(value),
          effects: vec![],
        })
      }),
      phantom: PhantomData,
    }
  }

  pub fn peek(&self) -> SignalLikeRef<T> {
    SignalLikeRef::Signal(self.inner.read())
  }

  pub(super) fn erase_type(&self) -> Signal<Unknown> {
    Signal {
      inner: self.inner,
      phantom: PhantomData,
    }
  }
}

impl<T> SignalLike<T> for Signal<T>
where
  T: 'static,
{
  fn get(&self) -> SignalLikeRef<T> {
    GlobalState::with(|s| {
      if let Some(curr_effect) = s.curr_effect
        && !s.curr_untracked
      {
        curr_effect.inner.write().deps.push(self.erase_type());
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
        s.curr_batch_setters
          .push((self.0.erase_type(), Box::new(value)));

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
