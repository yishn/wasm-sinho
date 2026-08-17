use super::{
  Effect, GLOBAL_STATE, Global, Scope, use_batch, use_priority_effect,
};
use generational_box::{GenerationalBox, GenerationalRef};
use std::{any::Any, cell::Ref, fmt::Debug, marker::PhantomData, ops::Deref};

#[non_exhaustive]
pub enum SignalRef<T>
where
  T: 'static,
{
  Owned(T),
  #[allow(private_interfaces)]
  Signal(GenerationalRef<Ref<'static, SignalInner>>),
  Computed(GenerationalRef<Ref<'static, (Box<dyn FnMut() -> T>, Option<T>)>>),
  #[allow(private_interfaces)]
  ComputedRef(
    GenerationalRef<Ref<'static, SignalInner>>,
    GenerationalRef<Ref<'static, Box<dyn Fn(&dyn Any) -> &T>>>,
  ),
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
      SignalRef::Computed(gen_ref) => &gen_ref.1.as_ref().unwrap(),
      SignalRef::ComputedRef(source_ref, gen_ref) => {
        let source = &source_ref.value;
        gen_ref(source)
      }
    }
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

  pub(super) fn transmute<U>(&self) -> Signal<U> {
    Signal {
      inner: self.inner,
      phantom: PhantomData,
    }
  }

  pub(super) fn type_erased(&self) -> Signal<Unknown> {
    self.transmute::<Unknown>()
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
        curr_effect.inner.write().sources.push(self.type_erased());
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
  fn queue(&self, f: impl FnOnce() + 'static) {
    if Global::with(GLOBAL_STATE, |s| s.curr_batch) {
      Global::with_mut(GLOBAL_STATE, |s| {
        s.curr_batch_updaters.push(Box::new(f));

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
    self.queue(move || ());
  }

  pub fn set(&self, value: T) {
    let this = *self;
    self.queue(move || this.force_set(value));
  }

  pub fn update_mut(&self, f: impl FnOnce(&mut T) + 'static) {
    f(self
      .0
      .inner
      .write()
      .value
      .downcast_mut::<T>()
      .expect("value has wrong type"));

    self.queue(move || ());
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
}

impl<T> Clone for SignalSetter<T> {
  fn clone(&self) -> Self {
    Self(self.0.clone())
  }
}

impl<T> Copy for SignalSetter<T> {}

pub struct ComputedSignal<T> {
  inner: GenerationalBox<(Box<dyn FnMut() -> T>, Option<T>)>,
}

impl<T> ComputedSignal<T>
where
  T: 'static,
{
  fn new(f: impl FnMut() -> T + 'static) -> Self {
    Self {
      inner: Scope::with_current_scope(|scope| {
        scope
          .owner
          .insert((Box::new(f) as Box<dyn FnMut() -> T>, None))
      }),
    }
  }
}

impl<T> SignalLike for ComputedSignal<T>
where
  T: 'static,
{
  type Target = T;
  type Ref = SignalRef<T>;

  fn get(&self) -> Self::Ref {
    let mut inner = self.inner.write();
    let value = (inner.0)();

    inner.1 = Some(value);
    drop(inner);

    SignalRef::Computed(self.inner.read())
  }
}

impl<T> PartialEq for ComputedSignal<T> {
  fn eq(&self, other: &Self) -> bool {
    GenerationalBox::ptr_eq(&self.inner, &other.inner)
  }
}

impl<T> Eq for ComputedSignal<T> {}

impl<T> Clone for ComputedSignal<T> {
  fn clone(&self) -> Self {
    Self {
      inner: self.inner.clone(),
    }
  }
}

impl<T> Copy for ComputedSignal<T> {}

pub struct ComputedRefSignal<T> {
  source: Signal<Unknown>,
  inner: GenerationalBox<Box<dyn Fn(&dyn Any) -> &T>>,
}

impl<T> ComputedRefSignal<T>
where
  T: 'static,
{
  fn new<S>(source: Signal<S>, f: impl Fn(&S) -> &T + 'static) -> Self
  where
    S: 'static,
  {
    fn annotate<T, F>(f: F) -> F
    where
      F: Fn(&dyn Any) -> &T,
    {
      f
    }

    Self {
      source: source.type_erased(),
      inner: Scope::with_current_scope(|scope| {
        scope.owner.insert(Box::new(annotate(move |x| {
          f(x.downcast_ref::<S>().expect("value has wrong type"))
        })) as Box<dyn Fn(&dyn Any) -> &T>)
      }),
    }
  }
}

impl<T> SignalLike for ComputedRefSignal<T>
where
  T: 'static,
{
  type Target = T;
  type Ref = SignalRef<T>;

  fn get(&self) -> Self::Ref {
    SignalRef::ComputedRef(self.source.inner.read(), self.inner.read())
  }
}

impl<T> PartialEq for ComputedRefSignal<T> {
  fn eq(&self, other: &Self) -> bool {
    GenerationalBox::ptr_eq(&self.inner, &other.inner)
  }
}

impl<T> Eq for ComputedRefSignal<T> {}

impl<T> Clone for ComputedRefSignal<T> {
  fn clone(&self) -> Self {
    Self {
      source: self.source.clone(),
      inner: self.inner.clone(),
    }
  }
}

impl<T> Copy for ComputedRefSignal<T> {}

pub fn use_signal<T>(value: T) -> (Signal<T>, SignalSetter<T>)
where
  T: 'static,
{
  let signal = Signal::new(value);
  (signal, SignalSetter(signal))
}

pub fn use_computed<T>(f: impl FnMut() -> T + 'static) -> ComputedSignal<T>
where
  T: 'static,
{
  ComputedSignal::new(f)
}

pub fn use_computed_ref<S, T, F>(
  source: Signal<S>,
  f: F,
) -> ComputedRefSignal<T>
where
  S: 'static,
  T: 'static,
  F: Fn(&S) -> &T + 'static,
{
  ComputedRefSignal::new(source, f)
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
