use crate::scope;
use generational_box::{GenerationalBox, GenerationalRef, Owner};
use std::{
  any::Any,
  cell::{Ref, RefCell},
  fmt::{Debug, Display},
  marker::PhantomData,
  ops::Deref,
  rc::Rc,
};

struct SignalInner {
  effects: Vec<Effect>,
  value: Box<dyn Any>,
  scope_state: Rc<RefCell<ScopeState>>,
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
      .expect("Signal value has wrong type")
  }
}

impl<T> Debug for SignalRef<T>
where
  T: 'static + Debug,
{
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    Debug::fmt(&self, f)
  }
}

impl<T> Display for SignalRef<T>
where
  T: 'static + Display,
{
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    Display::fmt(&self, f)
  }
}

#[derive(Debug)]
pub struct Signal<T> {
  inner: GenerationalBox<SignalInner>,
  phantom: PhantomData<T>,
}

impl<T> Signal<T>
where
  T: 'static,
{
  fn scope_state(&self) -> Rc<RefCell<ScopeState>> {
    self.inner.read().scope_state.clone()
  }

  pub fn get(&self) -> SignalRef<T> {
    let scope_state = self.scope_state();
    let scope_state = scope_state.borrow();

    if let Some(curr_effect) = scope_state.effect
      && !scope_state.untracked
    {
      curr_effect.inner.write().deps.push(self.inner);
      self.inner.write().effects.push(curr_effect);
    }

    self.peek()
  }

  pub fn peek(&self) -> SignalRef<T> {
    SignalRef {
      gen_ref: self.inner.read(),
      phantom: PhantomData,
    }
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
    let scope_state = self.0.scope_state();
    let mut scope_state = scope_state.borrow_mut();

    if scope_state.batch {
      scope_state
        .batch_setters
        .push((self.0.inner, Box::new(value)));

      for &effect in &self.0.inner.read().effects {
        if effect.inner.read().pure {
          scope_state.batch_pure_effects.push(effect);
        } else {
          scope_state.batch_effects.push(effect);
        }
      }
    } else {
      // TODO: start batch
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
  run: Box<dyn FnMut() -> Box<dyn FnOnce()>>,
  deps: Vec<GenerationalBox<SignalInner>>,
  fixed_deps: bool,
  scope_state: Rc<RefCell<ScopeState>>,
}

#[derive(Debug, Clone, Copy)]
struct Effect {
  inner: GenerationalBox<EffectInner>,
}

impl Effect {
  fn scope_state(&self) -> Rc<RefCell<ScopeState>> {
    self.inner.read().scope_state.clone()
  }

  fn clean(&mut self) {
    self.inner.write().clean.take().map(|clean| clean());
  }

  fn run(&mut self) {
    let scope_state = self.scope_state();
    let mut scope_state = scope_state.borrow_mut();

    let prev_effect = scope_state.effect.replace(*self);
    let prev_untracked = scope_state.untracked;

    let mut effect_inner = self.inner.write();

    if !effect_inner.fixed_deps {
      // Clean up dependencies and listeners

      for &dep in &effect_inner.deps {
        dep.write().effects.retain(|&effect| {
          !GenerationalBox::ptr_eq(&effect.inner, &self.inner)
        });
      }
      effect_inner.deps.clear();
    }

    scope_state.untracked = effect_inner.fixed_deps;

    drop((effect_inner, scope_state));

    // Run effect

    self.clean();

    let cleanup = (self.inner.write().run)();

    self.inner.write().clean = Some(cleanup);

    // Restore scope state

    let scope_state = self.scope_state();
    let mut scope_state = scope_state.borrow_mut();

    scope_state.effect = prev_effect;
    scope_state.untracked = prev_untracked;
  }
}

#[derive(Default)]
struct ScopeState {
  untracked: bool,
  effect: Option<Effect>,
  batch: bool,
  batch_setters: Vec<(GenerationalBox<SignalInner>, Box<dyn Any>)>,
  batch_effects: Vec<Effect>,
  batch_pure_effects: Vec<Effect>,
}

pub trait Cleanup {
  fn run(self);
}

impl Cleanup for () {
  fn run(self) {
    // No cleanup
  }
}

impl<F> Cleanup for F
where
  F: FnOnce(),
{
  fn run(self) {
    self();
  }
}

#[derive(Default)]
pub struct Scope {
  owner: Owner,
  effects: Vec<Effect>,
  subscopes: Vec<Scope>,

  curr_state: Rc<RefCell<ScopeState>>,
}

impl Scope {
  pub fn new() -> Self {
    Self::default()
  }

  pub fn use_signal<T>(&mut self, value: T) -> (Signal<T>, SignalSetter<T>)
  where
    T: 'static,
  {
    let signal = Signal {
      inner: self.owner.insert(SignalInner {
        effects: Default::default(),
        value: Box::new(value),
        scope_state: self.curr_state.clone(),
      }),
      phantom: PhantomData,
    };

    (signal, SignalSetter(signal))
  }

  pub fn use_effect<F, C>(&mut self, mut f: F)
  where
    F: FnMut() -> C + 'static,
    C: Cleanup + 'static,
  {
    let mut effect = Effect {
      inner: self.owner.insert(EffectInner {
        pure: false,
        clean: None,
        run: Box::new(move || {
          let cleanup = f();
          Box::new(|| cleanup.run())
        }),
        deps: vec![],
        fixed_deps: false,
        scope_state: self.curr_state.clone(),
      }),
    };

    self.effects.push(effect);
    effect.run();

    let effect_inner = effect.inner.read();
    if !effect_inner.deps.is_empty() && effect_inner.clean.is_none() {
      // Optimization: Destroy effect since there's no cleanup and this effect
      // won't be called again

      self
        .effects
        .retain(|&e| !GenerationalBox::ptr_eq(&e.inner, &effect.inner));
    }
  }

  pub fn flush_batch(&mut self) {
    while {
      let curr_state = self.curr_state.borrow();
      curr_state.batch
        && curr_state.batch_setters.len()
          + curr_state.batch_effects.len()
          + curr_state.batch_pure_effects.len()
          > 0
    } {
      // Clean effect subscope

      let mut curr_state = self.curr_state.borrow_mut();

      for effect in &mut curr_state.batch_effects {
        effect.clean();
      }

      // Run signal updates

      for (signal, value) in curr_state.batch_setters.drain(0..) {
        signal.write().value = value;
      }

      // Run next effect

      let mut effect = curr_state.batch_pure_effects.drain(0..1).next();

      if effect.is_none() {
        effect = curr_state.batch_effects.drain(0..1).next();
      }

      drop(curr_state);

      if let Some(mut effect) = effect {
        effect.run();
      }
    }
  }

  pub fn use_batch<F, T>(&mut self, f: F) -> T
  where
    F: FnOnce() -> T,
  {
    let mut curr_state = self.curr_state.borrow_mut();

    if curr_state.batch {
      return f();
    }

    curr_state.batch = true;
    curr_state.batch_setters = vec![];
    curr_state.batch_effects = vec![];
    curr_state.batch_pure_effects = vec![];

    drop(curr_state);

    let result = f();
    self.flush_batch();

    self.curr_state.borrow_mut().batch = false;
    result
  }
}
