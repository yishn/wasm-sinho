use super::{Cleanup, Effect, EffectInner, Signal, SignalInner, SignalSetter};
use generational_box::{GenerationalBox, Owner};
use std::{any::Any, cell::RefCell, marker::PhantomData};

pub(super) struct GlobalState {
  pub _root_owner: Owner,
  pub curr_scope: GenerationalBox<Scope>,
  pub curr_untracked: bool,
  pub curr_effect: Option<Effect>,
  pub curr_batch: bool,
  pub curr_batch_setters: Vec<(GenerationalBox<SignalInner>, Box<dyn Any>)>,
  pub curr_batch_effects: Vec<Effect>,
  pub curr_batch_pure_effects: Vec<Effect>,
  pub pure_effect_flag: bool,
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
  owner: Owner,
  parent: Option<GenerationalBox<Scope>>,
  subscopes: Vec<GenerationalBox<Scope>>,
  effects: Vec<Effect>,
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
