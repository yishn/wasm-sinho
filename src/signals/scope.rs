use super::{Cleanup, Effect, Signal, SignalInner, SignalSetter, Unknown};
use generational_box::{GenerationalBox, Owner};
use std::{
  any::Any, cell::RefCell, collections::HashMap, marker::PhantomData, ops::Add,
};

#[derive(Debug, Default, Clone, Copy, Hash, PartialEq, Eq)]
pub(super) struct ScopeId(usize);

impl Add<usize> for ScopeId {
  type Output = ScopeId;

  fn add(self, rhs: usize) -> Self::Output {
    ScopeId(self.0 + rhs)
  }
}

pub(super) struct GlobalState {
  pub scopes: HashMap<ScopeId, Scope>,
  pub curr_scope_id: ScopeId,
  pub curr_scope: ScopeId,
  pub curr_untracked: bool,
  pub curr_effect: Option<Effect>,
  pub curr_batch: bool,
  pub curr_batch_updaters: Vec<Box<dyn FnOnce()>>,
  pub curr_batch_effects: Vec<Effect>,
  pub curr_batch_pure_effects: Vec<Effect>,
}

impl Default for GlobalState {
  fn default() -> Self {
    let mut scopes = HashMap::new();
    scopes.insert(ScopeId(0), Scope::default());

    Self {
      scopes,
      curr_scope_id: ScopeId(0),
      curr_scope: ScopeId(0),
      curr_untracked: false,
      curr_effect: None,
      curr_batch: false,
      curr_batch_updaters: vec![],
      curr_batch_effects: vec![],
      curr_batch_pure_effects: vec![],
    }
  }
}

impl GlobalState {
  pub fn scope(&self, id: ScopeId) -> Option<&Scope> {
    self.scopes.get(&id)
  }

  pub fn scope_mut(&mut self, id: ScopeId) -> Option<&mut Scope> {
    self.scopes.get_mut(&id)
  }

  pub fn current_scope(&self) -> &Scope {
    self.scope(self.curr_scope).unwrap()
  }

  pub fn current_scope_mut(&mut self) -> &mut Scope {
    self.scope_mut(self.curr_scope).unwrap()
  }
}

thread_local! {
  static GLOBAL_STATE: RefCell<GlobalState> = RefCell::new(GlobalState::default());
}

impl GlobalState {
  pub(super) fn with<F, T>(f: F) -> T
  where
    F: FnOnce(&GlobalState) -> T,
  {
    GLOBAL_STATE.with(|state| {
      let state = state.borrow();
      f(&state)
    })
  }

  pub(super) fn with_mut<F, T>(f: F) -> T
  where
    F: FnOnce(&mut GlobalState) -> T,
  {
    GLOBAL_STATE.with(|state| {
      let mut state = state.borrow_mut();
      f(&mut state)
    })
  }
}

#[derive(Default)]
pub struct Scope {
  pub(super) owner: Owner,
  pub(super) parent: Option<GenerationalBox<Scope>>,
  pub(super) subscopes: Vec<GenerationalBox<Scope>>,
  pub(super) effects: Vec<Effect>,
}

impl Scope {
  pub fn clean(&mut self) {
    for subscope in self.subscopes.drain(..).rev() {
      subscope.write().clean();
    }

    for effect in self.effects.drain(..).rev() {
      effect.clean();
    }

    if let Some(parent) = &mut self.parent {
      parent
        .write()
        .subscopes
        .retain(|&s| &s.read().owner as *const _ != &self.owner as *const _);
    }
  }
}

pub fn use_signal<T>(value: T) -> (Signal<T>, SignalSetter<T>)
where
  T: 'static,
{
  GlobalState::with(|s| {
    let signal = Signal::new(value);
    (signal, SignalSetter(signal))
  })
}

pub fn use_effect<F, C>(mut f: F)
where
  F: FnMut() -> C + 'static,
  C: Cleanup + 'static,
{
  let effect = Effect::new(f, false, None);

  effect.run();

  let effect_inner = effect.inner.read();
  if !effect_inner.deps.is_empty() && effect_inner.clean.is_none() {
    // Optimization: Destroy effect since there's no cleanup and this effect
    // won't be called again

    GlobalState::with_mut(|s| {
      s.current_scope_mut().effects.retain(|&e| e != effect);
    });
  }
}

pub fn flush_batch() {
  while GlobalState::with(|s| {
    s.curr_batch
      && s.curr_batch_updaters.len()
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

      for updater in s.curr_batch_updaters.drain(0..) {
        updater();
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
    s.curr_batch_updaters = vec![];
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
