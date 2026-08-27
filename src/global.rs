use std::{cell::RefCell, thread::LocalKey};

pub struct Global;

impl Global {
  pub fn with<T, U>(
    var: &'static LocalKey<RefCell<T>>,
    f: impl FnOnce(&T) -> U,
  ) -> U {
    var.with(|state| {
      let state = state.borrow();
      f(&state)
    })
  }

  pub fn with_mut<T, U>(
    var: &'static LocalKey<RefCell<T>>,
    f: impl FnOnce(&mut T) -> U,
  ) -> U {
    var.with(|state| {
      let mut state = state.borrow_mut();
      f(&mut state)
    })
  }
}
