use super::Effect;
use generational_box::Owner;
use std::{cell::RefCell, collections::HashMap, fmt::Debug};

#[derive(Debug, Default, Clone, Copy, Hash, PartialEq, Eq)]
pub(super) struct ScopeId(usize);

pub(super) struct GlobalState {
  pub scopes: HashMap<ScopeId, Scope>,
  pub curr_scope_id: ScopeId,
  pub curr_scope: ScopeId,
  pub curr_untracked: bool,
  pub curr_effect: Option<Effect>,
  pub curr_batch: bool,
  pub curr_batch_updaters: Vec<Box<dyn FnOnce()>>,
  pub curr_batch_effects: Vec<Effect>,
  pub curr_batch_priority_effects: Vec<Effect>,
}

impl Default for GlobalState {
  fn default() -> Self {
    let id = ScopeId(0);
    let mut scopes = HashMap::new();
    scopes.insert(id, Scope::new(id, None));

    Self {
      scopes,
      curr_scope_id: id,
      curr_scope: id,
      curr_untracked: false,
      curr_effect: None,
      curr_batch: false,
      curr_batch_updaters: vec![],
      curr_batch_effects: vec![],
      curr_batch_priority_effects: vec![],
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

pub(super) struct Scope {
  pub(super) id: ScopeId,
  pub(super) owner: Owner,
  pub(super) parent: Option<ScopeId>,
  pub(super) subscopes: Vec<ScopeId>,
  pub(super) effects: Vec<Effect>,
}

impl Debug for Scope {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Scope")
      .field("id", &self.id)
      .field("parent", &self.parent)
      .field("subscopes", &self.subscopes)
      .field("effects", &self.effects)
      .finish()
  }
}

impl Scope {
  fn new(id: ScopeId, parent: Option<ScopeId>) -> Scope {
    Self {
      id,
      owner: Owner::default(),
      parent,
      subscopes: vec![],
      effects: vec![],
    }
  }

  pub(super) fn run<T>(&self, f: impl FnOnce() -> T) -> T {
    let prev_scope =
      GlobalState::with_mut(|s| std::mem::replace(&mut s.curr_scope, self.id));

    let result = f();

    GlobalState::with_mut(|s| {
      s.curr_scope = prev_scope;
    });

    result
  }
}

impl Drop for Scope {
  fn drop(&mut self) {
    for id in self.subscopes.drain(..).rev() {
      if let Some(scope) = GlobalState::with_mut(|s| s.scopes.remove(&id)) {
        drop(scope);
      }
    }

    for effect in self.effects.drain(..).rev() {
      effect.clean();
    }

    GlobalState::with_mut(|s| {
      if let Some(parent) = self.parent.and_then(|id| s.scope_mut(id)) {
        parent.subscopes.retain(|&id| id != self.id);
      }
    });
  }
}

pub fn flush_batch() {
  while GlobalState::with(|s| {
    s.curr_batch
      && s.curr_batch_updaters.len()
        + s.curr_batch_effects.len()
        + s.curr_batch_priority_effects.len()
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
        .curr_batch_priority_effects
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
    s.curr_batch_priority_effects = vec![];
  });

  let result = f();
  flush_batch();

  GlobalState::with_mut(|s| {
    s.curr_batch = false;
  });

  result
}

pub fn use_subscope<T>(f: impl FnMut() -> T) -> (T, impl FnOnce()) {
  let (
    prev_batch,
    prev_batch_updaters,
    prev_batch_effects,
    prev_batch_priority_effects,
  ) = GlobalState::with_mut(|s| {
    (
      std::mem::replace(&mut s.curr_batch, false),
      std::mem::take(&mut s.curr_batch_updaters),
      std::mem::take(&mut s.curr_batch_effects),
      std::mem::take(&mut s.curr_batch_priority_effects),
    )
  });

  let scope = GlobalState::with_mut(|s| {
    let id = {
      s.curr_scope_id.0 += 1;
      s.curr_scope_id
    };
    let scope = Scope::new(id, Some(s.curr_scope));

    let parent = s.current_scope_mut();
    parent.subscopes.push(id);

    scope
  });

  let id = scope.id;
  let result = scope.run(f);

  GlobalState::with_mut(move |s| {
    s.scopes.insert(id, scope);

    s.curr_batch = prev_batch;
    s.curr_batch_updaters = prev_batch_updaters;
    s.curr_batch_effects = prev_batch_effects;
    s.curr_batch_priority_effects = prev_batch_priority_effects;
  });

  (result, move || {
    GlobalState::with_mut(|s| {
      s.scopes.remove(&id);
    })
  })
}
