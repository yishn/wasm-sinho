use crate::{IntoSignalLike, SignalLike, Source, scope::SignalRef};

/// A value that can contribute CSS class names.
pub trait Classname {
  /// Appends this value's class names to `string`.
  fn append_to(&self, string: &mut String);
}

impl Classname for &str {
  fn append_to(&self, string: &mut String) {
    string.push_str(self);
  }
}

impl Classname for String {
  fn append_to(&self, string: &mut String) {
    (&**self).append_to(string);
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

/// A reactive collection of CSS class names.
#[derive(Default)]
pub struct Classnames {
  values: Vec<Box<dyn Fn(&mut String)>>,
}

impl Classnames {
  /// Adds a class-name value to this collection.
  pub fn push<T>(&mut self, value: impl IntoSignalLike<Target = T> + 'static)
  where
    T: Classname + 'static,
  {
    let value = value.into_signal_like();
    self
      .values
      .push(Box::new(move |string| value.get().append_to(string)));
  }
}

impl Classname for Classnames {
  fn append_to(&self, string: &mut String) {
    string.push_str(&self.get());
  }
}

impl SignalLike for Classnames {
  type Target = String;

  fn get(&self) -> SignalRef<Self::Target> {
    let mut result = String::new();

    for (i, f) in self.values.iter().enumerate() {
      if i > 0 {
        result.push(' ');
      }
      f(&mut result);
    }

    Source::new(result).get()
  }
}

/// Builds a reactive collection of CSS class names.
#[macro_export]
macro_rules! classnames {
  (@single $result:ident <<) => {};

  (@single $result:ident << ($str:literal, $expr:expr)) => {
    $crate::classnames!(@single $result << ($str, $expr),)
  };
  (@single $result:ident << ($str:literal, $expr:expr), $( $tail:tt )*) => {
    $result.push(move || $crate::SignalLike::get(&$expr).then(|| $str));
    $crate::classnames!(@single $result << $( $tail )*)
  };

  (@single $result:ident << $expr:expr) => {
    $crate::classnames!(@single $result << $expr,)
  };
  (@single $result:ident << $expr:expr, $( $tail:tt )*) => {
    $result.push($expr);
    $crate::classnames!(@single $result << $( $tail )*)
  };

  () => {
    $crate::template::Classnames::default()
  };
  ($( $tt:tt )*) => {
    {
      let mut result = $crate::template::Classnames::default();
      $crate::classnames![@single result << $( $tt )*];
      result
    }
  };
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::scope::{use_signal, use_subscope};

  #[test]
  fn classnames_macro_supports_no_classes() {
    let classes = classnames!();

    assert_eq!(&*classes.get(), "");
  }

  #[test]
  fn classnames_macro_combines_direct_and_optional_classes() {
    let classes = classnames!("button", Some("primary"), None::<&str>);

    assert_eq!(&*classes.get(), "button primary ");
  }

  #[test]
  fn classnames_macro_combines_nested_classnames() {
    let classes =
      classnames!("button", classnames!("primary", "rounded"), "large",);

    assert_eq!(&*classes.get(), "button primary rounded large");
  }

  #[test]
  fn classnames_macro_updates_conditional_classes() {
    let (_, handle) = use_subscope(|| {
      let (is_active, set_active) = use_signal(false);
      let classes = classnames!("button", ("active", is_active), "rounded");

      assert_eq!(&*classes.get(), "button  rounded");

      set_active.set(true);

      assert_eq!(&*classes.get(), "button active rounded");
    });

    drop(handle);
  }
}
