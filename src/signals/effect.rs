use super::{
  GlobalState, ScopeId, Signal, SignalInner, SignalLike, Unknown, use_batch,
};
use generational_box::GenerationalBox;

pub(super) struct EffectInner {
  pub scope: ScopeId,
  pub pure: bool,
  pub clean: Option<Box<dyn FnOnce()>>,
  pub run: Box<dyn FnMut() -> Option<Box<dyn FnOnce()>>>,
  pub deps: Vec<Signal<Unknown>>,
  pub fixed_deps: bool,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Effect {
  pub inner: GenerationalBox<EffectInner>,
}

impl Effect {
  pub fn new<F, C>(
    mut f: F,
    pure: bool,
    deps: Option<Vec<Signal<Unknown>>>,
  ) -> Self
  where
    F: FnMut() -> C + 'static,
    C: Cleanup + 'static,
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
          fixed_deps: deps.is_some(),
          deps: deps.unwrap_or_default(),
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
      s.curr_untracked = effect_inner.fixed_deps;
      result
    });

    if !effect_inner.fixed_deps {
      // Clean up dependencies and listeners

      for &dep in &effect_inner.deps {
        dep.inner.write().effects.retain(|effect| effect != self);
      }
      effect_inner.deps.clear();
    } else {
      // Track specified dependencies

      for &dep in &effect_inner.deps {
        dep.get();
      }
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
