use super::{GlobalState, Signal, SignalInner, SignalLike, Unknown};
use generational_box::GenerationalBox;

pub(super) struct EffectInner {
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
        s.curr_scope.read().owner.insert(EffectInner {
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
      s.curr_scope.write().effects.push(result);
    });

    result
  }

  pub fn clean(&self) {
    self.inner.write().clean.take().map(|clean| clean());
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
    }

    drop(effect_inner);

    // Track specified dependencies

    for &dep in &self.inner.read().deps {
      dep.get();
    }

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
