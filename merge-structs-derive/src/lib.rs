//! Derive macros for the [`merge-structs`](https://docs.rs/merge-structs) crate.
//!
//! These are re-exported by `merge_structs` behind its `derive` feature; depend on
//! that crate with `features = ["derive"]` rather than using this one directly.

use proc_macro::TokenStream;
use quote::quote;
use syn::punctuated::Punctuated;
use syn::token::Comma;
use syn::{
    Attribute, Data, DeriveInput, Fields, Ident, Index, LitStr, Member, Path, WherePredicate,
    parse_macro_input, parse_quote,
};

/// A struct field plus its optional `#[merge(with = "...")]` override module.
struct FieldSpec {
    member: Member,
    with: Option<Path>,
}

/// Parsed `#[merge(...)]` inputs for a derive: the fields and the optional
/// container-level `#[merge(bound = "...")]` predicate override.
struct Input {
    fields: Vec<FieldSpec>,
    bound: Option<Punctuated<WherePredicate, Comma>>,
}

/// Derive `merge_structs::Merge`, merging each field in place.
///
/// Works on named, tuple, and unit structs. Generic parameters are bounded by `Merge`
/// unless overridden with `#[merge(bound = "...")]`. Fields whose type does not
/// implement `Merge` can supply `#[merge(with = "module")]`, where `module::merge`
/// has signature `fn(&mut T, &T)`.
///
/// ```ignore
/// #[derive(merge_structs::Merge)]
/// struct Config {
///     name: String,
///     #[merge(with = "keep_latest")]
///     stamp: Foreign,
/// }
/// ```
#[proc_macro_derive(Merge, attributes(merge))]
pub fn merge_derive(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let parsed = match collect(&input) {
        Ok(p) => p,
        Err(e) => return e.to_compile_error().into(),
    };

    let name = &input.ident;
    let mut generics = input.generics.clone();
    apply_bounds(
        &mut generics,
        parse_quote!(merge_structs::Merge),
        parsed.bound,
    );
    let (impl_g, ty_g, where_c) = generics.split_for_impl();

    let merges = parsed.fields.iter().map(|f| {
        let m = &f.member;
        match &f.with {
            Some(path) => quote!( #path::merge(&mut self.#m, &other.#m); ),
            None => quote!( merge_structs::Merge::merge(&mut self.#m, &other.#m); ),
        }
    });

    quote! {
        impl #impl_g merge_structs::Merge for #name #ty_g #where_c {
            fn merge(&mut self, other: &Self) {
                #( #merges )*
            }
        }
    }
    .into()
}

/// Derive `merge_structs::MergeOwned`, consuming both values and rebuilding the
/// struct from each field's merge.
///
/// The by-value counterpart of [`macro@Merge`], with the same struct shapes, generics,
/// and attributes. For `#[merge(with = "module")]`, `module::merge_into` has signature
/// `fn(T, T) -> T`.
#[proc_macro_derive(MergeOwned, attributes(merge))]
pub fn merge_owned_derive(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let parsed = match collect(&input) {
        Ok(p) => p,
        Err(e) => return e.to_compile_error().into(),
    };

    let name = &input.ident;
    let mut generics = input.generics.clone();
    apply_bounds(
        &mut generics,
        parse_quote!(merge_structs::MergeOwned),
        parsed.bound,
    );
    let (impl_g, ty_g, where_c) = generics.split_for_impl();

    let inits = parsed.fields.iter().map(|f| {
        let m = &f.member;
        match &f.with {
            Some(path) => quote!( #m: #path::merge_into(self.#m, other.#m), ),
            None => quote!( #m: merge_structs::MergeOwned::merge_into(self.#m, other.#m), ),
        }
    });

    // `Self { 0: .. }` is valid for tuple structs and `Self {}` for unit structs, so this
    // one reconstruction form covers named, tuple, and unit alike.
    quote! {
        impl #impl_g merge_structs::MergeOwned for #name #ty_g #where_c {
            fn merge_into(self, other: Self) -> Self {
                Self { #( #inits )* }
            }
        }
    }
    .into()
}

/// Collect the struct's fields (with any `with` overrides) and container `bound`.
fn collect(input: &DeriveInput) -> syn::Result<Input> {
    let fields = match &input.data {
        Data::Struct(s) => match &s.fields {
            Fields::Unit => Vec::new(),
            Fields::Named(_) | Fields::Unnamed(_) => s
                .fields
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    Ok(FieldSpec {
                        member: match &f.ident {
                            Some(id) => Member::Named(id.clone()),
                            None => Member::Unnamed(Index::from(i)),
                        },
                        with: parse_with(&f.attrs)?,
                    })
                })
                .collect::<syn::Result<_>>()?,
        },
        _ => {
            return Err(syn::Error::new_spanned(
                &input.ident,
                "Merge/MergeOwned can only be derived for structs",
            ));
        }
    };
    Ok(Input {
        fields,
        bound: parse_bound(&input.attrs)?,
    })
}

/// Parse a field's `#[merge(with = "path")]` into the target module path.
fn parse_with(attrs: &[Attribute]) -> syn::Result<Option<Path>> {
    let mut with = None;
    for attr in attrs {
        if !attr.path().is_ident("merge") {
            continue;
        }
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("with") {
                let s: LitStr = meta.value()?.parse()?;
                with = Some(s.parse()?);
                Ok(())
            } else {
                Err(meta.error("unknown `merge` field attribute; expected `with`"))
            }
        })?;
    }
    Ok(with)
}

/// Parse the container's `#[merge(bound = "...")]` into where-clause predicates.
fn parse_bound(attrs: &[Attribute]) -> syn::Result<Option<Punctuated<WherePredicate, Comma>>> {
    let mut bound = None;
    for attr in attrs {
        if !attr.path().is_ident("merge") {
            continue;
        }
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("bound") {
                let s: LitStr = meta.value()?.parse()?;
                bound = Some(s.parse_with(Punctuated::<WherePredicate, Comma>::parse_terminated)?);
                Ok(())
            } else {
                Err(meta.error("unknown `merge` container attribute; expected `bound`"))
            }
        })?;
    }
    Ok(bound)
}

/// Build the impl's `where` clause. A container `bound` *replaces* the default
/// per-type-param bounds entirely (serde semantics); otherwise every type param is
/// bound by `trait_path`. `bound = ""` yields no bounds at all.
fn apply_bounds(
    generics: &mut syn::Generics,
    trait_path: Path,
    custom: Option<Punctuated<WherePredicate, Comma>>,
) {
    match custom {
        Some(preds) => {
            if !preds.is_empty() {
                generics.make_where_clause().predicates.extend(preds);
            }
        }
        None => {
            let params: Vec<Ident> = generics.type_params().map(|p| p.ident.clone()).collect();
            if !params.is_empty() {
                let where_clause = generics.make_where_clause();
                for id in params {
                    where_clause.predicates.push(parse_quote!(#id: #trait_path));
                }
            }
        }
    }
}
