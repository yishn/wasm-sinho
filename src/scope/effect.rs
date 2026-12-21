use super::{
  GLOBAL_STATE, Scope, ScopeId, Signal, SignalLike, Unknown, use_batch,
};
use generational_box::GenerationalBox;
use std::fmt::Debug;

/// A collection of reactive values that an effect explicitly tracks.
pub trait Deps {
  /// Reads every dependency so changes to them rerun the current effect.
  fn track(&self);
}

impl Deps for () {
  fn track(&self) {
    // No dependencies
  }
}

macro_rules! impl_deps_for_tuples {
  (@impl) => {};
  (@impl $( $A:ident ),+) => {
    #[allow(non_snake_case)]
    impl<$( $A, )+> Deps for ($( $A, )+)
    where
      $( $A: SignalLike, )+
    {
      fn track(&self) {
        let ($( $A, )+) = self;
        $( $A.get(); )+
      }
    }

    impl_deps_for_tuples!(@next $( $A ),+);
  };
  (@next $first:ident) => {};
  (@next $first:ident, $( $tt:tt )*) => {
    impl_deps_for_tuples!(@impl $( $tt )*);
  };
  ($( $A:ident ),*) => {
    impl_deps_for_tuples!(@impl $( $A ),*);
  }
}

impl_deps_for_tuples!(
  A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z
);

pub(super) struct EffectInner {
  pub clean: Option<Box<dyn FnOnce()>>,
  pub run: Option<Box<dyn FnMut() -> Option<Box<dyn FnOnce()>>>>,
  pub deps: Vec<Signal<Unknown>>,
}

impl Debug for EffectInner {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("EffectInner")
      .field("clean", &self.clean.as_ref().map(|_| ()))
      .field("run", &self.run.as_ref().map(|_| ()))
      .field("deps", &self.deps.len())
      .finish()
  }
}

#[derive(Clone, Copy)]
pub(super) struct Effect {
  pub scope: ScopeId,
  pub priority: bool,
  pub fixed_deps: bool,
  pub inner: GenerationalBox<EffectInner>,
}

impl Effect {
  pub fn new<F, C>(
    scope: &mut Scope,
    priority: bool,
    fixed_deps: bool,
    mut f: F,
  ) -> Self
  where
    F: FnMut() -> C + 'static,
    C: Cleanup + 'static,
  {
    let result = Self {
      scope: scope.id,
      priority,
      fixed_deps,
      inner: scope.owner.insert(EffectInner {
        clean: None,
        run: Some(Box::new(move || {
          let cleanup = f();
          cleanup.into_closure()
        })),
        deps: vec![],
      }),
    };

    scope.effects.push(result);
    result
  }

  pub fn clean(&self) {
    if let Some(clean) = self
      .inner
      .try_write()
      .ok()
      .and_then(|mut inner| inner.clean.take())
    {
      Scope::run(self.scope, || use_batch(clean));
    }
  }

  pub fn unsubscribe(&self) {
    let mut inner = self.inner.write();

    for source in inner.deps.drain(..) {
      if let Ok(mut effects) = source.effects.try_write() {
        effects.retain(|effect| effect != self);
      }
    }
  }

  pub fn run<D>(&self, deps: Option<D>)
  where
    D: Deps,
  {
    let Some(mut f) = self
      .inner
      .try_write()
      .ok()
      .and_then(|mut inner| inner.run.take())
    else {
      return;
    };

    let untracked = self.fixed_deps;

    let (prev_effect, prev_untracked) = GLOBAL_STATE.with_borrow_mut(|s| {
      (
        std::mem::replace(&mut s.curr_effect, Some(*self)),
        s.curr_untracked,
      )
    });

    if !self.fixed_deps
      && let Ok(mut effect_inner) = self.inner.try_write()
    {
      // Clean up dependencies and listeners

      for &source in &effect_inner.deps {
        source
          .effects
          .try_write()
          .ok()
          .map(|mut effects| effects.retain(|effect| effect != self));
      }

      effect_inner.deps.clear();
    }

    // Track specified dependencies

    if let Some(deps) = deps {
      GLOBAL_STATE.with_borrow_mut(|s| s.curr_untracked = false);
      deps.track();
    }

    // Run effect

    GLOBAL_STATE.with_borrow_mut(|s| s.curr_untracked = untracked);
    self.clean();

    let cleanup = Scope::run(self.scope, || use_batch(&mut f)).flatten();

    self.inner.write().run = Some(f);
    self.inner.write().clean = cleanup;

    // Restore scope state

    GLOBAL_STATE.with_borrow_mut(|s| {
      s.curr_effect = prev_effect;
      s.curr_untracked = prev_untracked;
    });
  }
}

impl Debug for Effect {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Effect")
      .field("scope", &self.scope)
      .field("priority", &self.priority)
      .field("fixed_deps", &self.fixed_deps)
      .field("inner", &self.inner.read())
      .finish()
  }
}

impl PartialEq for Effect {
  fn eq(&self, other: &Self) -> bool {
    GenerationalBox::ptr_eq(&self.inner, &other.inner)
  }
}

impl Eq for Effect {}

/// A value returned by an effect to describe its cleanup action.
///
/// Effects may return `()` when no cleanup is needed, a closure to run before
/// the next execution and when the owning scope is dropped, or an `Option` of
/// either form.
pub trait Cleanup {
  /// Converts this value into the cleanup closure managed by the runtime.
  fn into_closure(self) -> Option<Box<dyn FnOnce()>>;
}

impl Cleanup for () {
  fn into_closure(self) -> Option<Box<dyn FnOnce()>> {
    None
  }
}

impl<T> Cleanup for Option<T>
where
  T: Cleanup,
{
  fn into_closure(self) -> Option<Box<dyn FnOnce()>> {
    self.and_then(|f| f.into_closure())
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

fn use_effect_inner<C, D>(
  f: impl FnMut() -> C + 'static,
  priority: bool,
  deps: Option<D>,
) where
  C: Cleanup + 'static,
  D: Deps,
{
  let effect = Scope::with_current_scope_mut(|scope| {
    Effect::new(scope, priority, deps.is_some(), f)
  });

  effect.run(deps);

  let effect_inner = effect.inner.read();
  if effect_inner.deps.is_empty() && effect_inner.clean.is_none() {
    // Optimization: Destroy effect since there's no cleanup and this effect
    // won't be called again

    Scope::with_current_scope_mut(|scope| {
      scope.effects.retain(|&e| e != effect);
    });
  }
}

/// Registers an effect that automatically tracks signals read by `f`.
///
/// The effect runs immediately, reruns after any tracked signal changes, and
/// is disposed with its owning scope. Its return value can provide cleanup via
/// [`Cleanup`].
pub fn use_effect<C>(f: impl FnMut() -> C + 'static)
where
  C: Cleanup + 'static,
{
  use_effect_inner(f, false, None::<()>);
}

pub(crate) fn use_priority_effect<C>(f: impl FnMut() -> C + 'static)
where
  C: Cleanup + 'static,
{
  use_effect_inner(f, true, None::<()>);
}

pub(crate) fn use_priority_effect_with_deps<C>(
  f: impl FnMut() -> C + 'static,
  deps: impl Deps,
) where
  C: Cleanup + 'static,
{
  use_effect_inner(f, true, Some(deps));
}

/// Registers an effect with an explicit set of tracked dependencies.
///
/// Unlike [`use_effect`], signal reads inside `f` are not tracked. Dependencies
/// supplied through `deps` determine when the effect reruns.
pub fn use_effect_with_deps<C>(f: impl FnMut() -> C + 'static, deps: impl Deps)
where
  C: Cleanup + 'static,
{
  use_effect_inner(f, false, Some(deps));
}

/// Registers an effect that runs only once.
///
/// The effect runs immediately and is disposed with its owning scope. Its return value can provide cleanup via [`Cleanup`].
pub fn use_effect_once<C>(f: impl FnOnce() -> C)
where
  C: Cleanup + 'static,
{
  let mut cleanup = Some(f());
  use_effect_inner(move || cleanup.take(), false, Some(()));
}
