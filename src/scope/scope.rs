use super::{
  Context, Effect, IntoSignalLike, RefSignal, use_effect_once, use_ref,
  use_ref_from_signal,
};
use crate::global::Global;
use generational_box::Owner;
use std::{
  any::{Any, TypeId},
  cell::RefCell,
  collections::HashMap,
  fmt::Debug,
  mem::ManuallyDrop,
  thread::LocalKey,
};
use wasm_bindgen::UnwrapThrowExt;

#[derive(Debug, Default, Clone, Copy, Hash, PartialEq, Eq)]
pub(crate) struct ScopeId(usize);

impl ScopeId {
  fn root() -> Self {
    ScopeId::default()
  }
}

pub(super) struct GlobalState {
  pub scope_id_counter: ScopeId,
  pub curr_scope: ScopeId,
  pub curr_untracked: bool,
  pub curr_effect: Option<Effect>,
  pub curr_batch: bool,
  pub curr_batch_updaters: Vec<Box<dyn FnOnce()>>,
  pub curr_batch_effects: Vec<Effect>,
  pub curr_batch_priority_effects: Vec<Effect>,
}

impl Debug for GlobalState {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("GlobalState")
      .field("scope_id_counter", &self.scope_id_counter)
      .field("curr_scope", &self.curr_scope)
      .field("curr_untracked", &self.curr_untracked)
      .field("curr_effect", &self.curr_effect)
      .field("curr_batch", &self.curr_batch)
      .field("curr_batch_effects", &self.curr_batch_effects)
      .field(
        "curr_batch_priority_effects",
        &self.curr_batch_priority_effects,
      )
      .finish()
  }
}

impl Default for GlobalState {
  fn default() -> Self {
    let root_id = ScopeId::root();

    Global::with_mut(SCOPES, |scopes| {
      scopes.insert(root_id, Scope::new(root_id, None));
    });

    Self {
      scope_id_counter: root_id,
      curr_scope: root_id,
      curr_untracked: false,
      curr_effect: None,
      curr_batch: false,
      curr_batch_updaters: vec![],
      curr_batch_effects: vec![],
      curr_batch_priority_effects: vec![],
    }
  }
}

thread_local! {
  static _SCOPES: RefCell<HashMap<ScopeId, Scope>> = RefCell::new(HashMap::new());
  static _GLOBAL_STATE: RefCell<GlobalState> = RefCell::new(GlobalState::default());
}

pub(super) static SCOPES: &'static LocalKey<RefCell<HashMap<ScopeId, Scope>>> =
  &_SCOPES;
pub(super) static GLOBAL_STATE: &'static LocalKey<RefCell<GlobalState>> =
  &_GLOBAL_STATE;

pub(crate) struct Scope {
  pub(crate) id: ScopeId,
  pub(super) owner: ManuallyDrop<Owner>,
  pub(super) parent: Option<ScopeId>,
  pub(super) subscopes: Vec<ScopeId>,
  pub(super) contexts: HashMap<TypeId, Box<dyn Any>>,
  pub(super) effects: Vec<Effect>,
}

impl Debug for Scope {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Scope")
      .field("id", &self.id)
      .field("parent", &self.parent)
      .field("subscopes", &self.subscopes)
      .field("contexts", &self.contexts)
      .field("effects", &self.effects)
      .finish()
  }
}

impl Scope {
  fn new(id: ScopeId, parent: Option<ScopeId>) -> Scope {
    Self {
      id,
      owner: ManuallyDrop::new(Owner::default()),
      parent,
      subscopes: vec![],
      contexts: HashMap::new(),
      effects: vec![],
    }
  }

  pub(super) fn with_scope<T>(
    id: ScopeId,
    f: impl FnOnce(Option<&Scope>) -> T,
  ) -> T {
    Global::with(SCOPES, |scopes| f(scopes.get(&id)))
  }

  pub(super) fn with_scope_mut<T>(
    id: ScopeId,
    f: impl FnOnce(Option<&mut Scope>) -> T,
  ) -> T {
    Global::with_mut(SCOPES, |scopes| f(scopes.get_mut(&id)))
  }

  pub(crate) fn with_current_scope<T>(f: impl FnOnce(&Scope) -> T) -> T {
    let id = Global::with(GLOBAL_STATE, |s| s.curr_scope);
    Scope::with_scope(id, |x| f(x.unwrap_throw()))
  }

  pub(super) fn with_current_scope_mut<T>(
    f: impl FnOnce(&mut Scope) -> T,
  ) -> T {
    let id = Global::with(GLOBAL_STATE, |s| s.curr_scope);
    Scope::with_scope_mut(id, |x| f(x.unwrap_throw()))
  }

  pub(crate) fn run<T>(id: ScopeId, f: impl FnOnce() -> T) -> Option<T> {
    let prev_scope = Global::with_mut(GLOBAL_STATE, |s| {
      std::mem::replace(&mut s.curr_scope, id)
    });

    let result = f();

    Global::with_mut(GLOBAL_STATE, |s| {
      s.curr_scope = prev_scope;
    });

    Some(result)
  }
}

impl Drop for Scope {
  fn drop(&mut self) {
    if self.id == ScopeId::root() {
      return;
    }

    for id in self.subscopes.drain(..).rev() {
      let scope = Global::with_mut(SCOPES, |scopes| scopes.remove(&id));
      drop(scope);
    }

    for effect in self.effects.drain(..).rev() {
      effect.clean();
    }

    if let Some(id) = self.parent {
      Scope::with_scope_mut(id, |parent| {
        parent.map(|parent| {
          parent.subscopes.retain(|&id| id != self.id);
        })
      });
    }

    unsafe {
      // SAFETY: self.owner cannot be accessed anymore since self is being
      // dropped here
      ManuallyDrop::drop(&mut self.owner);
    }
  }
}

/// A handle that keeps a child reactive scope alive.
///
/// Dropping the handle disposes the scope, its child scopes, and its effects.
#[derive(Debug, PartialEq, Eq)]
pub struct ScopeHandle(ScopeId);

impl Drop for ScopeHandle {
  fn drop(&mut self) {
    Global::with_mut(SCOPES, |scopes| scopes.remove(&self.0));
  }
}

/// Flushes queued signal updates and effects in the active batch.
///
/// This is normally called automatically at the end of [`use_batch`].
pub fn flush_batch() {
  while Global::with(GLOBAL_STATE, |s| {
    s.curr_batch
      && s.curr_batch_updaters.len()
        + s.curr_batch_effects.len()
        + s.curr_batch_priority_effects.len()
        > 0
  }) {
    // Clean effects

    for effect in
      &mut Global::with(GLOBAL_STATE, |s| s.curr_batch_effects.clone())
    {
      effect.clean();
    }

    // Run signal updates

    for updater in Global::with_mut(GLOBAL_STATE, |s| {
      std::mem::take(&mut s.curr_batch_updaters)
    })
    .drain(..)
    {
      updater();
    }

    // Run next effect

    let next_effect = Global::with_mut(GLOBAL_STATE, |s| {
      let next_effect = s
        .curr_batch_priority_effects
        .drain(0..1.min(s.curr_batch_priority_effects.len()))
        .next()
        .or_else(|| {
          s.curr_batch_effects
            .drain(0..1.min(s.curr_batch_effects.len()))
            .next()
        });

      next_effect
    });

    if let Some(next_effect) = next_effect {
      next_effect.run(None::<()>);

      Global::with_mut(GLOBAL_STATE, |s| {
        s.curr_batch_priority_effects.retain(|&e| e != next_effect);
        s.curr_batch_effects.retain(|&e| e != next_effect);
      });
    }
  }
}

/// Runs `f` as a batch, coalescing its signal updates and effect executions.
///
/// Nested batches participate in the enclosing batch.
pub fn use_batch<F, T>(f: F) -> T
where
  F: FnOnce() -> T,
{
  if Global::with(GLOBAL_STATE, |s| s.curr_batch) {
    return f();
  }

  Global::with_mut(GLOBAL_STATE, |s| {
    s.curr_batch = true;
    s.curr_batch_updaters = vec![];
    s.curr_batch_effects = vec![];
    s.curr_batch_priority_effects = vec![];
  });

  let result = f();
  flush_batch();

  Global::with_mut(GLOBAL_STATE, |s| {
    s.curr_batch = false;
    s.curr_batch_updaters = vec![];
    s.curr_batch_effects = vec![];
    s.curr_batch_priority_effects = vec![];
  });

  result
}

/// Runs `f` in a new child scope and returns its result and lifetime handle.
///
/// Drop the returned [`ScopeHandle`] to dispose effects, signals, and nested
/// scopes created while `f` runs.
pub fn use_subscope<T>(f: impl FnOnce() -> T) -> (T, ScopeHandle) {
  let (
    prev_batch,
    prev_batch_updaters,
    prev_batch_effects,
    prev_batch_priority_effects,
  ) = Global::with_mut(GLOBAL_STATE, |s| {
    (
      std::mem::replace(&mut s.curr_batch, false),
      std::mem::take(&mut s.curr_batch_updaters),
      std::mem::take(&mut s.curr_batch_effects),
      std::mem::take(&mut s.curr_batch_priority_effects),
    )
  });

  let scope = Global::with_mut(GLOBAL_STATE, |s| {
    Scope::new(
      {
        s.scope_id_counter.0 += 1;
        s.scope_id_counter
      },
      Some(s.curr_scope),
    )
  });
  let id = scope.id;

  Scope::with_current_scope_mut(|parent| parent.subscopes.push(id));
  Global::with_mut(SCOPES, |scopes| scopes.insert(id, scope));

  let result = Scope::run(id, f).unwrap_throw();

  Global::with_mut(GLOBAL_STATE, move |s| {
    s.curr_batch = prev_batch;
    s.curr_batch_updaters = prev_batch_updaters;
    s.curr_batch_effects = prev_batch_effects;
    s.curr_batch_priority_effects = prev_batch_priority_effects;
  });

  (result, ScopeHandle(id))
}

/// Makes a value of type `T` available to [`use_context`] in all descendant scopes.
pub fn provide_context<T, U>(
  value: impl IntoSignalLike<Target = T> + 'static,
  f: impl FnOnce() -> U,
) -> U
where
  T: 'static,
{
  let signal = use_ref_from_signal(value);

  let (result, handle) = use_subscope(|| {
    Scope::with_current_scope_mut(|scope| {
      scope.contexts.insert(TypeId::of::<T>(), Box::new(signal));
    });

    f()
  });

  use_effect_once(|| || drop(handle));

  result
}

/// Retrieves the nearest context value of type `T` provided by the nearest
/// [`provide_context`].
///
/// If no ancestor scope has provided a value, `T::default()` is returned.
pub fn use_context<T>() -> Context<T>
where
  T: Default + 'static,
{
  let mut scope_id = Global::with(GLOBAL_STATE, |s| s.curr_scope);

  let signal = loop {
    enum FoundSignal<T> {
      Found(RefSignal<T>),
      Continue,
      NotFound,
    }

    let found = Scope::with_scope(scope_id, |scope| {
      if let Some(scope) = scope {
        if let Some(inner) = scope.contexts.get(&TypeId::of::<T>()) {
          FoundSignal::Found(
            inner.downcast_ref::<RefSignal<T>>().unwrap_throw().clone(),
          )
        } else if let Some(parent) = scope.parent {
          scope_id = parent;
          FoundSignal::Continue
        } else {
          FoundSignal::NotFound
        }
      } else {
        FoundSignal::NotFound
      }
    });

    match found {
      FoundSignal::Found(signal) => break signal,
      FoundSignal::NotFound => break use_ref(T::default()),
      FoundSignal::Continue => continue,
    }
  };

  Scope::with_current_scope_mut(|scope| {
    scope.contexts.insert(TypeId::of::<T>(), Box::new(signal));
  });

  Context(signal)
}
