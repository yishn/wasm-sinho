use super::{Effect, GlobalState, use_batch, use_effect};
use generational_box::{GenerationalBox, GenerationalRef};
use std::{any::Any, cell::Ref, fmt::Debug, marker::PhantomData, ops::Deref};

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

pub trait SignalLike {
  type Target;

  fn get(&self) -> SignalRef<Self::Target>;
}

impl<T, F> SignalLike for F
where
  F: Fn() -> T,
{
  type Target = T;

  fn get(&self) -> SignalRef<T> {
    SignalRef::Owned(self())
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

pub(super) struct Unknown;

pub struct Signal<T> {
  pub(super) inner: GenerationalBox<SignalInner>,
  phantom: PhantomData<T>,
}

impl<T> Debug for Signal<T>
where
  T: Debug,
{
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Signal")
      .field("inner", &self.inner.read())
      .finish()
  }
}

impl<T> Signal<T>
where
  T: 'static,
{
  pub(super) fn new(value: T) -> Self {
    Self {
      inner: GlobalState::with(|s| {
        s.current_scope().owner.insert(SignalInner {
          value: Box::new(value),
          effects: vec![],
        })
      }),
      phantom: PhantomData,
    }
  }

  pub fn get(&self) -> SignalRef<T> {
    GlobalState::with(|s| {
      if let Some(curr_effect) = s.curr_effect
        && !s.curr_untracked
      {
        curr_effect.inner.write().deps.push(self.type_erased());
        self.inner.write().effects.push(curr_effect);
      }

      self.peek()
    })
  }

  pub fn peek(&self) -> SignalRef<T> {
    SignalRef::Signal(self.inner.read())
  }

  pub(super) fn type_erased(&self) -> Signal<Unknown> {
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

  fn get(&self) -> SignalRef<T> {
    Signal::get(self)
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
  fn queue(&self, f: impl FnOnce() + 'static) {
    if GlobalState::with(|s| s.curr_batch) {
      GlobalState::with_mut(|s| {
        s.curr_batch_updaters.push(Box::new({
          let signal = self.0;
          move || signal.inner.write().value = Box::new(f)
        }));

        for &effect in &self.0.inner.read().effects {
          if effect.inner.read().pure {
            s.curr_batch_pure_effects.push(effect);
          } else {
            s.curr_batch_effects.push(effect);
          }
        }
      });
    } else {
      use_batch(|| self.queue(f));
    }
  }

  pub fn set(&self, value: T) {
    let signal = self.0;

    self.queue(move || signal.inner.write().value = Box::new(value));
  }

  pub fn update(&self, f: impl FnOnce(&mut T) + 'static) {
    let signal = self.0;

    self.queue(move || {
      f(&mut signal
        .inner
        .write()
        .value
        .downcast_mut()
        .expect("value has wrong type"))
    });
  }
}

impl<T> Clone for SignalSetter<T> {
  fn clone(&self) -> Self {
    Self(self.0.clone())
  }
}

impl<T> Copy for SignalSetter<T> {}

pub fn use_signal<T>(value: T) -> (Signal<T>, SignalSetter<T>)
where
  T: 'static,
{
  let signal = Signal::new(value);
  (signal, SignalSetter(signal))
}

pub fn use_memo<T>(mut f: impl FnMut() -> T + 'static) -> Signal<T>
where
  T: 'static,
{
  let (memo, set_memo) = use_signal(None);
  let mut first_time = true;

  use_effect(move || {
    set_memo.set(Some(f()));
    first_time = false;
  });

  todo!();
}
