use generational_box::{GenerationalBox, GenerationalRef, Owner};
use std::{
  any::Any,
  cell::{Ref, RefCell},
  fmt::{Debug, Display},
  marker::PhantomData,
  ops::Deref,
};

pub trait SignalLike<T> {
  type Ref: Deref<Target = T>;

  fn get(&self) -> Self::Ref;
  fn peek(&self) -> Self::Ref;
}

impl<T, F> SignalLike<T> for F
where
  F: Fn() -> T,
{
  type Ref = Box<T>;

  fn get(&self) -> Self::Ref {
    Box::new(self())
  }

  fn peek(&self) -> Self::Ref {
    Box::new(self())
  }
}

struct SignalInner {
  effects: Vec<Effect>,
  value: Box<dyn Any>,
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
  inner: GenerationalBox<SignalInner>,
  phantom: PhantomData<T>,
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

  fn peek(&self) -> Self::Ref {
    SignalRef {
      gen_ref: self.inner.read(),
      phantom: PhantomData,
    }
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

pub struct SignalSetter<T>(Signal<T>);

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

struct EffectInner {
  pure: bool,
  clean: Option<Box<dyn FnOnce()>>,
  run: Box<dyn FnMut() -> Option<Box<dyn FnOnce()>>>,
  deps: Vec<GenerationalBox<SignalInner>>,
  fixed_deps: bool,
}

#[derive(Debug, Clone, Copy)]
struct Effect {
  inner: GenerationalBox<EffectInner>,
}

impl Effect {
  fn clean(&self) {
    self.inner.write().clean.take().map(|clean| clean());
  }

  fn run(&self) {
    let mut effect_inner = self.inner.write();

    let (prev_effect, prev_untracked) = GlobalState::with_mut(|s| {
      let result = (s.curr_effect, s.curr_untracked);

      s.curr_effect = Some(*self);
      s.curr_untracked = effect_inner.fixed_deps;
      result
    });

    if !effect_inner.fixed_deps {
      // Clean up dependencies and listeners

      for &dep in &effect_inner.deps {
        dep.write().effects.retain(|effect| effect != self);
      }
      effect_inner.deps.clear();
    }

    drop(effect_inner);

    // Run effect

    self.clean();

    let cleanup = (self.inner.write().run)();
    self.inner.write().clean = cleanup;

    // Restore scope state

    GlobalState::with_mut(|s| {
      s.curr_effect = prev_effect;
      s.curr_untracked = prev_untracked;
    });
  }
}

impl PartialEq for Effect {
  fn eq(&self, other: &Self) -> bool {
    GenerationalBox::ptr_eq(&self.inner, &other.inner)
  }
}

struct GlobalState {
  _root_owner: Owner,
  curr_scope: GenerationalBox<Scope>,
  curr_untracked: bool,
  curr_effect: Option<Effect>,
  curr_batch: bool,
  curr_batch_setters: Vec<(GenerationalBox<SignalInner>, Box<dyn Any>)>,
  curr_batch_effects: Vec<Effect>,
  curr_batch_pure_effects: Vec<Effect>,
  pure_effect_flag: bool,
}

impl Default for GlobalState {
  fn default() -> Self {
    let root_owner = Owner::default();
    let curr_scope = root_owner.insert(Scope::default());

    Self {
      _root_owner: root_owner,
      curr_scope,
      curr_untracked: false,
      curr_effect: None,
      curr_batch: false,
      curr_batch_setters: vec![],
      curr_batch_effects: vec![],
      curr_batch_pure_effects: vec![],
      pure_effect_flag: false,
    }
  }
}

thread_local! {
  static GLOBAL_STATE: RefCell<GlobalState> = RefCell::new(GlobalState::default());
}

impl GlobalState {
  fn with<F, T>(f: F) -> T
  where
    F: FnOnce(&GlobalState) -> T,
  {
    GLOBAL_STATE.with(|state| {
      let state = state.borrow();
      f(&state)
    })
  }

  fn with_mut<F, T>(f: F) -> T
  where
    F: FnOnce(&mut GlobalState) -> T,
  {
    GLOBAL_STATE.with(|state| {
      let mut state = state.borrow_mut();
      f(&mut state)
    })
  }
}

pub trait Cleanup {
  fn into_closure(self) -> Option<Box<dyn FnOnce()>>;
}

impl Cleanup for () {
  fn into_closure(self) -> Option<Box<dyn FnOnce()>> {
    None
  }
}

impl<F> Cleanup for F
where
  F: FnOnce() + 'static,
{
  fn into_closure(self) -> Option<Box<dyn FnOnce()>> {
    Some(Box::new(self))
  }
}

#[derive(Default)]
pub struct Scope {
  owner: Owner,
  parent: Option<GenerationalBox<Scope>>,
  subscopes: Vec<GenerationalBox<Scope>>,
  effects: Vec<Effect>,
}

pub fn use_signal<T>(value: T) -> (Signal<T>, SignalSetter<T>)
where
  T: 'static,
{
  GlobalState::with(|s| {
    let signal = Signal {
      inner: s.curr_scope.read().owner.insert(SignalInner {
        effects: Default::default(),
        value: Box::new(value),
      }),
      phantom: PhantomData,
    };

    (signal, SignalSetter(signal))
  })
}

pub fn use_effect<F, C>(mut f: F)
where
  F: FnMut() -> C + 'static,
  C: Cleanup + 'static,
{
  let effect = GlobalState::with_mut(|s| {
    let scope = &mut s.curr_scope;
    let effect = Effect {
      inner: scope.read().owner.insert(EffectInner {
        pure: s.pure_effect_flag,
        clean: None,
        run: Box::new(move || {
          let cleanup = f();
          cleanup.into_closure()
        }),
        deps: vec![],
        fixed_deps: false,
      }),
    };

    scope.write().effects.push(effect);
    effect
  });

  effect.run();

  let effect_inner = effect.inner.read();
  if !effect_inner.deps.is_empty() && effect_inner.clean.is_none() {
    // Optimization: Destroy effect since there's no cleanup and this effect
    // won't be called again

    GlobalState::with_mut(|s| {
      s.curr_scope.write().effects.retain(|&e| e != effect);
    });
  }
}

pub fn flush_batch() {
  while GlobalState::with(|s| {
    s.curr_batch
      && s.curr_batch_setters.len()
        + s.curr_batch_effects.len()
        + s.curr_batch_pure_effects.len()
        > 0
  }) {
    let next_effect = GlobalState::with_mut(|s| {
      // Clean effect subscope

      for effect in &mut s.curr_batch_effects {
        effect.clean();
      }

      // Run signal updates

      for (signal, value) in s.curr_batch_setters.drain(0..) {
        signal.write().value = value;
      }

      // Run next effect

      let next_effect = s
        .curr_batch_pure_effects
        .drain(0..1)
        .next()
        .or_else(|| s.curr_batch_effects.drain(0..1).next());

      next_effect
    });

    if let Some(next_effect) = next_effect {
      next_effect.run();
    }
  }
}

pub fn use_batch<F, T>(f: F) -> T
where
  F: FnOnce() -> T,
{
  if GlobalState::with(|s| s.curr_batch) {
    return f();
  }

  GlobalState::with_mut(|s| {
    s.curr_batch = true;
    s.curr_batch_setters = vec![];
    s.curr_batch_effects = vec![];
    s.curr_batch_pure_effects = vec![];
  });

  let result = f();
  flush_batch();

  GlobalState::with_mut(|s| {
    s.curr_batch = false;
  });

  result
}
