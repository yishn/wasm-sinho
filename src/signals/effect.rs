use super::{
  GLOBAL_STATE, Global, Scope, ScopeId, Signal, SignalLike, Unknown, use_batch,
};
use generational_box::GenerationalBox;
use std::fmt::Debug;

pub trait Deps {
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
      $( $A: SignalLike + 'static, )+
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
  pub sources: Vec<Signal<Unknown>>,
  pub deps: Option<Box<dyn Deps>>,
}

impl Debug for EffectInner {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("EffectInner")
      .field("clean", &self.clean.as_ref().map(|_| ()))
      .field("run", &self.run.as_ref().map(|_| ()))
      .field("sources", &self.sources.len())
      .field("deps", &self.deps.as_ref().map(|_| ()))
      .finish()
  }
}

#[derive(Clone, Copy)]
pub(super) struct Effect {
  pub scope: ScopeId,
  pub priority: bool,
  pub inner: GenerationalBox<EffectInner>,
}

impl Effect {
  pub fn new<F, C, D>(mut f: F, priority: bool, deps: Option<D>) -> Self
  where
    F: FnMut() -> C + 'static,
    C: Cleanup + 'static,
    D: Deps + 'static,
  {
    let result = Scope::with_current_scope(|scope| Self {
      scope: scope.id,
      priority,
      inner: scope.owner.insert(EffectInner {
        clean: None,
        run: Some(Box::new(move || {
          let cleanup = f();
          cleanup.into_closure()
        })),
        sources: vec![],
        deps: deps.map(|deps| Box::new(deps) as Box<dyn Deps>),
      }),
    });

    Scope::with_current_scope_mut(|scope| {
      scope.effects.push(result);
    });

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

  pub fn run(&self) {
    let untracked = self
      .inner
      .try_read()
      .as_ref()
      .map(|inner| inner.deps.is_some())
      .unwrap_or_default();

    let (prev_effect, prev_untracked) = Global::with_mut(GLOBAL_STATE, |s| {
      (
        std::mem::replace(&mut s.curr_effect, Some(*self)),
        s.curr_untracked,
      )
    });

    if let Ok(mut effect_inner) = self.inner.try_write() {
      // Clean up dependencies and listeners

      for &source in &effect_inner.sources {
        source
          .inner
          .try_write()
          .ok()
          .map(|mut source| source.effects.retain(|effect| effect != self));
      }

      effect_inner.sources.clear();
    }

    // Track specified dependencies

    if let Some(deps) = self
      .inner
      .try_write()
      .ok()
      .and_then(|mut inner| inner.deps.take())
    {
      Global::with_mut(GLOBAL_STATE, |s| s.curr_untracked = false);
      deps.track();
      self.inner.write().deps = Some(deps);
    }

    // Run effect

    Global::with_mut(GLOBAL_STATE, |s| s.curr_untracked = untracked);
    self.clean();

    if let Some(mut f) = self
      .inner
      .try_write()
      .ok()
      .and_then(|mut inner| inner.run.take())
    {
      let cleanup = Scope::run(self.scope, || use_batch(&mut f)).flatten();

      self.inner.write().run = Some(f);
      self.inner.write().clean = cleanup;
    }

    // Restore scope state

    Global::with_mut(GLOBAL_STATE, |s| {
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

fn use_effect_inner<F, C, D>(f: F, priority: bool, deps: Option<D>)
where
  F: FnMut() -> C + 'static,
  C: Cleanup + 'static,
  D: Deps + 'static,
{
  let effect = Effect::new(f, priority, deps);

  effect.run();

  let effect_inner = effect.inner.read();
  if effect_inner.sources.is_empty() && effect_inner.clean.is_none() {
    // Optimization: Destroy effect since there's no cleanup and this effect
    // won't be called again

    Scope::with_current_scope_mut(|scope| {
      scope.effects.retain(|&e| e != effect);
    });
  }
}

pub fn use_effect<F, C>(f: F)
where
  F: FnMut() -> C + 'static,
  C: Cleanup + 'static,
{
  use_effect_inner(f, false, None::<()>);
}

pub(super) fn use_priority_effect<F, C>(f: F)
where
  F: FnMut() -> C + 'static,
  C: Cleanup + 'static,
{
  use_effect_inner(f, true, None::<()>);
}

pub fn use_effect_with_deps<F, C, D>(f: F, deps: D)
where
  F: FnMut() -> C + 'static,
  C: Cleanup + 'static,
  D: Deps + 'static,
{
  use_effect_inner(f, false, Some(deps));
}
