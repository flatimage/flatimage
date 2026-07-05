//! `#[derive(Materialize)]` — generates `pub fn materialize(&self) ->
//! anyhow::Result<()>` creating every `path_dir_*` field of a named-field
//! struct with `Fs::create_directories`, in field order.
//!
//! `#[materialize(exclude(a, b))]` names `path_dir_*` fields to leave out;
//! naming a field that is not a `path_dir_*` field of the struct is a
//! compile error, so a typo or a renamed field cannot silently re-include
//! an exclusion. The generated body calls
//! `crate::internal::fs::Fs::create_directories`, so the derive is usable
//! only inside the `fim` crate.

use proc_macro::TokenStream;
use quote::quote;
use syn::{parse_macro_input, Data, DeriveInput, Fields, Ident};

#[proc_macro_derive(Materialize, attributes(materialize))]
pub fn derive_materialize(input: TokenStream) -> TokenStream {
  let input = parse_macro_input!(input as DeriveInput);
  match expand(&input) {
    Ok(tokens) => tokens.into(),
    Err(error) => error.to_compile_error().into(),
  }
}

fn expand(input: &DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
  let name = &input.ident;
  let Data::Struct(data) = &input.data else {
    return Err(syn::Error::new_spanned(name, "Materialize derives only on structs"));
  };
  let Fields::Named(fields) = &data.fields else {
    return Err(syn::Error::new_spanned(name, "Materialize requires named fields"));
  };

  let excluded = exclusions(&input.attrs)?;
  let idents_dir: Vec<&Ident> = fields
    .named
    .iter()
    .filter_map(|field| field.ident.as_ref())
    .filter(|ident| ident.to_string().starts_with("path_dir_"))
    .collect();
  for entry in &excluded {
    if !idents_dir.contains(&entry) {
      return Err(syn::Error::new_spanned(
        entry,
        format!("excluded field `{entry}` is not a `path_dir_*` field of `{name}`"),
      ));
    }
  }
  let selected: Vec<&Ident> = idents_dir
    .iter()
    .copied()
    .filter(|ident| !excluded.contains(*ident))
    .collect();

  let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
  Ok(quote! {
      impl #impl_generics #name #ty_generics #where_clause {
          /// Create every `path_dir_*` directory of this struct, in field
          /// order; fields named by `#[materialize(exclude(...))]` are
          /// left out. Idempotent.
          pub fn materialize(&self) -> ::anyhow::Result<()> {
              #( crate::internal::fs::Fs::create_directories(&self.#selected)?; )*
              Ok(())
          }
      }
  })
}

/// The field names inside `#[materialize(exclude(...))]`; empty when the
/// attribute is absent.
fn exclusions(attrs: &[syn::Attribute]) -> syn::Result<Vec<Ident>> {
  let mut out = Vec::new();
  for attr in attrs {
    if !attr.path().is_ident("materialize") {
      continue;
    }
    attr.parse_nested_meta(|meta| {
      if !meta.path.is_ident("exclude") {
        return Err(meta.error("expected `exclude(...)`"));
      }
      meta.parse_nested_meta(|entry| match entry.path.get_ident() {
        Some(ident) => {
          out.push(ident.clone());
          Ok(())
        }
        None => Err(entry.error("expected a field name")),
      })
    })?;
  }
  Ok(out)
}
