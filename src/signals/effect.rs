use super::{
  GlobalState, ScopeId, Signal, SignalInner, SignalLike, Unknown, use_batch,
};
use generational_box::GenerationalBox;

pub trait Deps {
  fn track(&self);
}

impl Deps for () {
  fn track(&self) {}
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
  pub scope: ScopeId,
  pub pure: bool,
  pub clean: Option<Box<dyn FnOnce()>>,
  pub run: Box<dyn FnMut() -> Option<Box<dyn FnOnce()>>>,
  pub deps: Vec<Signal<Unknown>>,
  pub fixed_deps: Option<Box<dyn Deps>>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Effect {
  pub inner: GenerationalBox<EffectInner>,
}

impl Effect {
  pub fn new<F, C, D>(mut f: F, pure: bool, deps: Option<D>) -> Self
  where
    F: FnMut() -> C + 'static,
    C: Cleanup + 'static,
    D: Deps + 'static,
  {
    let result = Self {
      inner: GlobalState::with(|s| {
        s.current_scope().owner.insert(EffectInner {
          scope: s.curr_scope_id,
          pure,
          clean: None,
          run: Box::new(move || {
            let cleanup = f();
            cleanup.into_closure()
          }),
          deps: vec![],
          fixed_deps: deps.map(|deps| Box::new(deps) as Box<dyn Deps>),
        })
      }),
    };

    GlobalState::with_mut(|s| {
      s.current_scope_mut().effects.push(result);
    });

    result
  }

  pub fn clean(&self) {
    GlobalState::with(|s| {
      s.scope(self.inner.read().scope).and_then(|scope| {
        self
          .inner
          .write()
          .clean
          .take()
          .map(|clean| scope.run(|| use_batch(clean)))
      })
    });
  }

  pub fn run(&self) {
    let mut effect_inner = self.inner.write();

    let (prev_effect, prev_untracked) = GlobalState::with_mut(|s| {
      let result = (s.curr_effect, s.curr_untracked);

      s.curr_effect = Some(*self);
      s.curr_untracked = effect_inner.fixed_deps.is_some();
      result
    });

    // Clean up dependencies and listeners

    for &dep in &effect_inner.deps {
      dep.inner.write().effects.retain(|effect| effect != self);
    }

    effect_inner.deps.clear();

    if let Some(deps) = &effect_inner.fixed_deps {
      // Track specified dependencies
      deps.track();
    }

    drop(effect_inner);

    // Run effect

    self.clean();

    let f = &mut self.inner.write().run;
    let cleanup = GlobalState::with(|s| {
      s.scope(self.inner.read().scope)
        .and_then(|scope| scope.run(|| use_batch(f)))
    });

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

fn use_effect_inner<F, C, D>(mut f: F, pure: bool, deps: Option<D>)
where
  F: FnMut() -> C + 'static,
  C: Cleanup + 'static,
  D: Deps + 'static,
{
  let effect = Effect::new(f, pure, deps);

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

pub fn use_effect<F, C>(mut f: F)
where
  F: FnMut() -> C + 'static,
  C: Cleanup + 'static,
{
  use_effect_inner(f, false, None::<()>);
}

pub(super) fn use_pure_effect<F, C>(mut f: F)
where
  F: FnMut() -> C + 'static,
  C: Cleanup + 'static,
{
  use_effect_inner(f, true, None::<()>);
}

pub fn use_effect_with_deps<F, C, D>(mut f: F, deps: D)
where
  F: FnMut() -> C + 'static,
  C: Cleanup + 'static,
  D: Deps + 'static,
{
  use_effect_inner(f, false, Some(deps));
}
