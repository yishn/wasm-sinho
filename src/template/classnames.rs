use crate::{SignalLike, Source, scope::SignalRef};

pub trait Classname {
  fn append_to(&self, string: &mut String);
}

impl Classname for &str {
  fn append_to(&self, string: &mut String) {
    string.push_str(self);
    string.push(' ');
  }
}

impl Classname for String {
  fn append_to(&self, string: &mut String) {
    (&**self).append_to(string);
  }
}

impl<S> Classname for (&str, S)
where
  S: SignalLike<Target = bool>,
{
  fn append_to(&self, string: &mut String) {
    self.1.get().then(|| self.0).append_to(string);
  }
}

impl<T> Classname for Option<T>
where
  T: Classname,
{
  fn append_to(&self, string: &mut String) {
    if let Some(value) = self {
      value.append_to(string);
    }
  }
}

impl<S> Classname for S
where
  S: SignalLike,
  S::Target: Classname,
{
  fn append_to(&self, string: &mut String) {
    self.get().append_to(string);
  }
}

#[derive(Default)]
pub struct Classnames {
  values: Vec<Box<dyn Classname>>,
}

impl Classnames {
  pub fn push<T>(&mut self, value: T)
  where
    T: Classname + 'static,
  {
    self.values.push(Box::new(value));
  }
}

impl SignalLike for Classnames {
  type Target = str;

  fn get(&self) -> SignalRef<Self::Target> {
    let mut result = String::new();

    for value in &self.values {
      value.append_to(&mut result);
    }

    Source(result).map(|string| &**string).get()
  }
}

#[macro_export]
macro_rules! classnames {
  (@single $result:ident <<) => {};
  (@single $result:ident << $expr:expr) => {
    $crate::classnames!(@single $result << $expr,)
  };
  (@single $result:ident << $expr:expr, $( $tail:tt )*) => {
    $result.push($expr);
    $crate::classnames!(@single $result << $( $tail )*)
  };

  () => {
    $crate::template::Classnames::default();
  };
  ($( $tt:tt )*) => {
    {
      let mut result = $crate::template::Classnames::default();
      $crate::classnames![@single result << $( $tt )*];
      result
    }
  };
}
