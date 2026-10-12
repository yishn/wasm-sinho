use proc_macro::TokenStream;
use quote::quote;
use syn::{
  Attribute, Data, DeriveInput, Expr, ExprLit, Fields, Lit, Meta,
  parse_macro_input,
};

fn jsdoc_from_attributes(attributes: &[Attribute]) -> String {
  let lines = attributes.iter().filter_map(|attribute| {
    if !attribute.path().is_ident("doc") {
      return None;
    }

    let Meta::NameValue(doc) = &attribute.meta else {
      return None;
    };
    let Expr::Lit(ExprLit {
      lit: Lit::Str(value),
      ..
    }) = &doc.value
    else {
      return None;
    };

    Some(value.value().trim().replace("*/", "* /"))
  });

  let comment = lines.map(|line| format!(" * {line}")).collect::<Vec<_>>();
  if comment.is_empty() {
    String::new()
  } else {
    format!("/**\n{}\n */", comment.join("\n"))
  }
}

pub fn derive_props(tokens: TokenStream) -> TokenStream {
  let input = parse_macro_input!(tokens as DeriveInput);
  let name = &input.ident;

  if !input.generics.params.is_empty() {
    return syn::Error::new_spanned(
      &input.generics,
      "Props cannot be derived for structs with generics",
    )
    .into_compile_error()
    .into();
  }

  let (impl_generics, type_generics, where_clause) =
    input.generics.split_for_impl();

  let fields = match &input.data {
    Data::Struct(data) => match &data.fields {
      Fields::Named(fields) => Some(fields),
      Fields::Unit => None,
      Fields::Unnamed(_) => {
        return syn::Error::new_spanned(
          name,
          "Props can only be derived for structs with named fields",
        )
        .into_compile_error()
        .into();
      }
    },
    Data::Enum(_) | Data::Union(_) => {
      return syn::Error::new_spanned(
        name,
        "Props can only be derived for structs with named fields",
      )
      .into_compile_error()
      .into();
    }
  };

  let setters = fields
    .map(|fields| {
      fields.named.iter().map(|field| {
        let field_name = field.ident.as_ref().unwrap();
        let field_type = &field.ty;
        let docs = field
          .attrs
          .iter()
          .filter(|attribute| attribute.path().is_ident("doc"));

        let is_event = field_name.to_string().starts_with("on_");

        if !is_event {
          quote! {
            #(#docs)*
            pub fn #field_name(
              self,
              value: impl ::sinho::scope::IntoSignalLike<
                Target = <#field_type as ::sinho::scope::SignalLike>::Target
              > + 'static
            ) -> Self {
              self.#field_name.set(value);
              self
            }
          }
        } else {
          quote! {
            #(#docs)*
            pub fn #field_name(
              self,
              f: impl Fn(
                &::sinho::component::RustEvent<
                  <#field_type as ::sinho::component::EventPropGeneric>::Generic
                >
              ) + 'static
            ) -> Self {
              self.#field_name.set(f);
              self
            }
          }
        }
      })
    })
    .into_iter()
    .flatten();

  let setups = fields
    .map(|fields| {
      fields.named.iter().map(|field| {
        let field_name = field.ident.as_ref().unwrap();
        let rust_name = field_name.to_string();

        quote! {
          {
            let setup = Box::new(self.#field_name);
            ::sinho::component::Setup::set_default_name(
              setup.as_ref(),
              &From::from(#rust_name),
            );
            setup
          }
        }
      })
    })
    .into_iter()
    .flatten();

  let export_name = name.to_string();
  let jsdoc = jsdoc_from_attributes(&input.attrs);
  let start_name =
    syn::Ident::new(&format!("__sinho_component_export_{name}"), name.span());

  let types = format!(
    r#"
      export namespace components {{
        {jsdoc}
        export class {export_name} extends HTMLElement {{}}
      }}
    "#
  );

  quote! {
    impl #impl_generics #name #type_generics #where_clause {
      #(#setters)*
    }

    impl #impl_generics ::sinho::component::Props for #name #type_generics #where_clause {
      fn struct_name() -> &'static str {
        #export_name
      }

      fn describe(&self) -> Vec<Box<dyn ::sinho::component::Setup>> {
        vec![#(#setups),*]
      }
    }

    #[doc(hidden)]
    #[allow(non_snake_case)]
    mod #start_name {
      #[wasm_bindgen::prelude::wasm_bindgen(typescript_custom_section)]
      const TYPES: &'static str = #types;

      #[wasm_bindgen::prelude::wasm_bindgen(start, skip_typescript)]
      #[allow(non_snake_case)]
      fn #start_name() {
        ::sinho::component::export_component::<super::#name>(#export_name);
      }
    }
  }
  .into()
}

#[cfg(test)]
mod tests {
  use super::jsdoc_from_attributes;
  use syn::{DeriveInput, parse_quote};

  #[test]
  fn converts_struct_docs_to_jsdoc() {
    let input: DeriveInput = parse_quote! {
      /// A counter component.
      ///
      /// Used to display a changing value.
      struct Counter;
    };

    assert_eq!(
      jsdoc_from_attributes(&input.attrs),
      "/**\n * A counter component.\n * \n * Used to display a changing value.\n */\n"
    );
  }
}
