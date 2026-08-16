use super::{GlobalState, SignalInner};
use generational_box::GenerationalBox;

pub(super) struct EffectInner {
  pub pure: bool,
  pub clean: Option<Box<dyn FnOnce()>>,
  pub run: Box<dyn FnMut() -> Option<Box<dyn FnOnce()>>>,
  pub deps: Vec<GenerationalBox<SignalInner>>,
  pub fixed_deps: bool,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Effect {
  pub inner: GenerationalBox<EffectInner>,
}

impl Effect {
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
        dep.write().effects.retain(|effect| effect != self);
      }
      effect_inner.deps.clear();
    }

    drop(effect_inner);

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
