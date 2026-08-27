use crate::scope::SignalLike;
use std::{cell::RefCell, thread::LocalKey};
use web_sys::HtmlElement;

#[derive(Default)]
pub(super) struct GlobalState {
  component: Option<HtmlElement>,
  svg: bool,
  if_condition: Vec<Box<dyn SignalLike<Target = bool>>>,
}

thread_local! {
  static _GLOBAL_STATE: RefCell<GlobalState> = RefCell::new(GlobalState::default());
}

pub(super) static GLOBAL_STATE: &'static LocalKey<RefCell<GlobalState>> =
  &_GLOBAL_STATE;
