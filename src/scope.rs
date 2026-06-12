use generational_box::{GenerationalBox, GenerationalRef, Owner};
use std::{
  any::Any,
  cell::{Ref, RefCell},
  fmt::{Debug, Display},
  marker::PhantomData,
  ops::Deref,
  rc::Rc,
};

struct SignalInner {
  effects: Vec<Effect>,
  value: Box<dyn Any>,
  scope_state: Rc<RefCell<ScopeState>>,
}

pub struct SignalRef<T> {
  gen_ref: GenerationalRef<Ref<'static, SignalInner>>,
  phantom: PhantomData<T>,
}

impl<T> Deref for SignalRef<T>
where
  T: 'static,
{
  type Target = T;

  fn deref(&self) -> &Self::Target {
    self
      .gen_ref
      .value
      .downcast_ref::<T>()
      .expect("Signal value has wrong type")
  }
}

impl<T> Debug for SignalRef<T>
where
  T: 'static + Debug,
{
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    Debug::fmt(&self, f)
  }
}

impl<T> Display for SignalRef<T>
where
  T: 'static + Display,
{
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    Display::fmt(&self, f)
  }
}

#[derive(Debug)]
pub struct Signal<T> {
  gen_box: GenerationalBox<SignalInner>,
  phantom: PhantomData<T>,
}

impl<T> Signal<T>
where
  T: 'static,
{
  fn scope_state(&self) -> Rc<RefCell<ScopeState>> {
    self.gen_box.read().scope_state.clone()
  }

  pub fn get(&self) -> SignalRef<T> {
    let scope_state = self.scope_state();
    let scope_state = scope_state.borrow();

    if let Some(curr_effect) = scope_state.effect
      && !scope_state.untracked
    {
      curr_effect.gen_box.write().deps.push(self.gen_box);
      self.gen_box.write().effects.push(curr_effect);
    }

    self.peek()
  }

  pub fn peek(&self) -> SignalRef<T> {
    SignalRef {
      gen_ref: self.gen_box.read(),
      phantom: PhantomData,
    }
  }
}

impl<T> Clone for Signal<T> {
  fn clone(&self) -> Self {
    Self {
      gen_box: self.gen_box.clone(),
      phantom: PhantomData,
    }
  }
}

impl<T> Copy for Signal<T> {}

pub struct SignalSetter<T>(Signal<T>);

impl<T> SignalSetter<T>
where
  T: 'static,
{
  pub fn set(&self, value: T) {
    let scope_state = self.0.scope_state();
    let mut scope_state = scope_state.borrow_mut();

    if scope_state.batch {
      scope_state
        .batch_setters
        .push((self.0.gen_box, Box::new(value)));

      for &effect in &self.0.gen_box.write().effects {
        if effect.gen_box.read().pure {
          scope_state.batch_pure_effects.push(effect);
        } else {
          scope_state.batch_effects.push(effect);
        }
      }
    } else {
      // TODO: start batch
    }
  }
}

impl<T> Clone for SignalSetter<T> {
  fn clone(&self) -> Self {
    Self(self.0.clone())
  }
}

impl<T> Copy for SignalSetter<T> {}

struct EffectInner {
  pure: bool,
  clean: Option<Box<dyn FnOnce()>>,
  run: Box<dyn FnMut()>,
  deps: Vec<GenerationalBox<SignalInner>>,
}

#[derive(Debug, Clone, Copy)]
struct Effect {
  gen_box: GenerationalBox<EffectInner>,
}

#[derive(Default)]
struct ScopeState {
  untracked: bool,
  effect: Option<Effect>,
  batch: bool,
  batch_setters: Vec<(GenerationalBox<SignalInner>, Box<dyn Any>)>,
  batch_effects: Vec<Effect>,
  batch_pure_effects: Vec<Effect>,
}

#[derive(Default)]
pub struct Scope {
  owner: Owner,
  effects: Vec<Effect>,
  subscopes: Vec<Scope>,

  curr_state: Rc<RefCell<ScopeState>>,
}

impl Scope {
  pub fn new() -> Self {
    Self::default()
  }

  pub fn use_signal<T>(&mut self, value: T) -> (Signal<T>, SignalSetter<T>)
  where
    T: 'static,
  {
    let signal = Signal {
      gen_box: self.owner.insert(SignalInner {
        effects: Default::default(),
        value: Box::new(value),
        scope_state: self.curr_state.clone(),
      }),
      phantom: PhantomData,
    };

    (signal, SignalSetter(signal))
  }
}
