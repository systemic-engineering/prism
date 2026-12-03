//! Derive macros for prism-core.
//!
//! `#[derive(Prism)]` with `#[oid("@something")]` generates:
//! - `Addressable` impl (Oid from the `@name` string, deterministic)
//! - `Display` impl (prints the `@name`)
//!
//! Field-level optic annotations generate accessor structs:
//! - `#[lens]` — total, bidirectional. Generates `FieldNameLens` with `view`/`set`.
//! - `#[prism]` — partial access. Generates `FieldNamePrism` with `extract`/`review`.
//! - `#[traversal]` — multiple targets. Generates `FieldNameTraversal` with `traverse`/`traverse_mut`.
//! - `#[iso]` — round-trip lossless. Generates `FieldNameIso` with `forward`/`backward`.
//!
//! Also generates `optic_fields()` returning `&'static [FieldOptic]` metadata.

extern crate proc_macro;

use proc_macro::TokenStream;
use proc_macro2::Span;
use quote::{format_ident, quote};
use syn::{parse_macro_input, Data, DeriveInput, Expr, Fields, Lit, Meta, Type};

// T23 (2026-06-08): the macro-reception sub-prism. Realises
// `@code/rust/macro.shim_type` per
// `mirror/shards/code/rust/macro.mirror`. The function-like
// proc-macro `declaration!{}` reads a substrate `type` declaration
// and emits the Rust struct/enum that realises it. Round-trip OID
// witness: emission is a deterministic function of the substrate
// input (the `oid_function(shim_type)` law). Per the spec's §12
// implementation cascade, this tick lands `type` only; `prism`,
// `action`, `grammar` are next cascade ticks.
mod declaration;

/// `declaration!{}` — the @code/rust/macro reception entry point.
///
/// Realises the four shims declared at
/// `mirror/shards/code/metalogue.mirror` (universal ground; the
/// 34th-instance reframe lifted the contract from per-species
/// `@code/X/macro` to `@code/metalogue`) and bound to
/// `code/rust.ast` at `mirror/shards/code/rust/macro.mirror`. Reads
/// a substrate declaration (passed as token-tree input) and emits
/// the Rust item that realises it.
///
/// # Input grammar (T23 + T24 + T25 + T26)
///
/// ```ignore
/// // T23 — `type` declarations.
/// // Record shape:
/// declaration!{ type Foo { a: u32, b: u64 } }
/// // Sum shape (closed sum of unit variants):
/// declaration!{ type Color = red | green | blue }
/// // Sum shape with parametric variants:
/// declaration!{ type Result = ok(u32) | err(u32) }
///
/// // T24 — `prism` declarations.
/// // Bare path:
/// declaration!{ prism @parse }
/// // With five-op block:
/// declaration!{
///     prism @kernel {
///         focus kernel  project kernel  split kernel
///         shift kernel  settle kernel
///     }
/// }
///
/// // T25 — `action` declarations.
/// // Substrate `action name(args) -> ret { \ }` — emits `pub fn`.
/// // Rust-altitude call site: `{ }` (empty body) per the
/// // substrate-pull seam; the shim emits `todo!()`.
/// declaration!{ action increment(x: u32) -> u32 { } }
///
/// // T26 — `grammar` declarations.
/// // Substrate `grammar @path(ext1, ext2, ...) { body }` — emits a
/// // Rust unit struct with #[derive(prismqueer::DerivePrism)] +
/// // #[oid("@path")]. Same floor as `prism`; the path IS the
/// // runtime address. Extension list and body parsed-but-not-encoded.
/// declaration!{ grammar @mirror_spec("spec") { focus project } }
/// ```
///
/// # Four laws (per spec §5)
///
/// 1. Type-soundness: emitted Rust is well-typed when the substrate
///    declaration is well-typed.
/// 2. Round-trip identity: `syn::parse2::<Item>(emission)` succeeds
///    — emission is itself a valid Rust declaration.
/// 3. OID functionality: same substrate input → byte-identical Rust
///    emission → same OID. For `prism` declarations, the runtime
///    `Addressable::oid(&Path)` equals
///    `Oid::hash(&Scope::public(), "@path".as_bytes())`
///    — the substrate path IS the runtime address.
/// 4. Substrate-pull preservation: emission references only
///    primitive Rust types and constructs already at the
///    `@code/rust` altitude (`pub struct`, `pub enum`,
///    `#[derive(prismqueer::DerivePrism)]`, primitive integer
///    types).
///
/// `action` (T25) and `grammar` (T26) declarations are supported;
/// the four-shim cascade is now total at the Rust altitude.
#[proc_macro]
pub fn declaration(input: TokenStream) -> TokenStream {
    declaration::expand(input.into()).into()
}

/// Which optic annotation a field carries.
#[derive(Clone, Copy)]
enum FieldKind {
    Lens,
    Prism,
    Traversal,
    Iso,
}

/// A field with its optic annotation.
struct AnnotatedField {
    ident: syn::Ident,
    ty: Type,
    kind: FieldKind,
}

/// Derive `Addressable`, `Display`, optic accessors, and `optic_fields()`.
///
/// # Struct-level attributes
///
/// - `#[oid("@name")]` — required. The `@name` must start with `@`.
///
/// # Field-level attributes
///
/// - `#[lens]` — total, bidirectional access. Compile error on `Option<T>`.
/// - `#[prism]` — partial access. Typically on `Option<T>` or `Result<T, E>`.
/// - `#[traversal]` — multiple targets. Typically on `Vec<T>`.
/// - `#[iso]` — round-trip lossless conversion.
/// - `#[prism(inner)]` — delegation marker (recognized, no code generated yet).
///
/// # Example
///
/// ```ignore
/// #[derive(Prism)]
/// #[oid("@claims")]
/// struct ClaimProcessor {
///     #[lens]
///     adjuster_id: u64,
///     #[prism]
///     override_reason: Option<String>,
///     #[traversal]
///     history: Vec<Event>,
/// }
/// ```
#[proc_macro_derive(Prism, attributes(oid, prism, lens, traversal, iso))]
pub fn derive_prism(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    // Extract #[oid("@something")] from struct attributes
    let oid_name = extract_oid_name(&input, "Prism");

    // Extract annotated fields from struct body
    let annotated = extract_annotated_fields(&input);

    // Validate annotations
    validate_annotations(&annotated);

    // Generate accessor structs for each annotated field
    let accessor_structs = generate_accessors(name, &annotated);

    // Generate optic_fields() metadata
    let optic_fields_impl =
        generate_optic_fields(name, &annotated, &impl_generics, &ty_generics, where_clause);

    let expanded = quote! {
        impl #impl_generics prismqueer::Addressable for #name #ty_generics #where_clause {
            fn oid(&self) -> prismqueer::Oid {
                prismqueer::Oid::hash(&prismqueer::Scope::public(), #oid_name.as_bytes())
            }
        }

        impl #impl_generics ::std::fmt::Display for #name #ty_generics #where_clause {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                write!(f, "{}", #oid_name)
            }
        }

        #accessor_structs

        #optic_fields_impl
    };

    TokenStream::from(expanded)
}

/// Derive `Composable`, `LambdaImpl`, `Addressable`, and `Display` for a named lambda.
///
/// # Struct-level attributes
///
/// - `#[oid("@name")]` — required. The `@name` must start with `@`.
///
/// # Generated impls
///
/// - `Addressable` — Oid from the `@name` string
/// - `Display` — prints the `@name`
/// - `LambdaImpl` — default identity body (Abs(oid, Bind(oid)))
/// - `Composable` — `.then()` composition producing `Composed<T>`
///
/// # Example
///
/// ```ignore
/// #[derive(Lambda)]
/// #[oid("@parse")]
/// pub struct Parse;
/// ```
#[proc_macro_derive(Lambda, attributes(oid))]
// coverage: skip-start(feature: #[derive(Lambda)] expands to prismqueer::lambda, which only prismqueer's `lambda` feature builds, and coverage builds lapack,fate; its expansion is `lambda`, tested below)
pub fn derive_lambda(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    TokenStream::from(lambda(&input))
}
// coverage: skip-end

/// `#[derive(Lambda)]`'s expansion.
fn lambda(input: &DeriveInput) -> proc_macro2::TokenStream {
    let name = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    let oid_name = extract_oid_name(input, "Lambda");

    quote! {
        impl #impl_generics prismqueer::Addressable for #name #ty_generics #where_clause {
            fn oid(&self) -> prismqueer::Oid {
                prismqueer::Oid::hash(&prismqueer::Scope::public(), #oid_name.as_bytes())
            }
        }

        impl #impl_generics ::std::fmt::Display for #name #ty_generics #where_clause {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                write!(f, "{}", #oid_name)
            }
        }

        impl<__LambdaT: Clone + PartialEq> ::std::convert::From<#name> for prismqueer::lambda::Lambda<__LambdaT> {
            fn from(_: #name) -> prismqueer::lambda::Lambda<__LambdaT> {
                let oid = prismqueer::Oid::hash(&prismqueer::Scope::public(), #oid_name.as_bytes());
                prismqueer::lambda::Lambda::abs(oid.clone(), prismqueer::lambda::Lambda::bind(oid))
            }
        }

        impl<__LambdaT: Clone + PartialEq> prismqueer::lambda::Composable<__LambdaT> for #name #ty_generics #where_clause {}
    }
}

fn extract_oid_name(input: &DeriveInput, derive_name: &str) -> String {
    for attr in &input.attrs {
        if attr.path().is_ident("oid") {
            if let Meta::List(meta_list) = &attr.meta {
                let tokens = meta_list.tokens.clone();
                if let Ok(Expr::Lit(lit)) = syn::parse2::<Expr>(tokens) {
                    if let Lit::Str(s) = &lit.lit {
                        let val = s.value();
                        if !val.starts_with('@') {
                            panic!("#[oid(\"...\")] value must start with '@', got: {:?}", val);
                        }
                        return val;
                    }
                }
            }
        }
    }
    panic!(
        "#[derive({})] requires #[oid(\"@name\")] attribute",
        derive_name
    );
}

fn extract_annotated_fields(input: &DeriveInput) -> Vec<AnnotatedField> {
    let fields = match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(named) => &named.named,
            _ => return Vec::new(),
        },
        _ => return Vec::new(),
    };

    let mut annotated = Vec::new();

    for field in fields {
        let ident = match &field.ident {
            Some(id) => id.clone(),
            // coverage: skip(unreachable: every field of Fields::Named has an ident)
            None => continue,
        };

        let mut kind = None;

        for attr in &field.attrs {
            if attr.path().is_ident("lens") {
                kind = Some(FieldKind::Lens);
            } else if attr.path().is_ident("prism") {
                // Distinguish #[prism] (optic) from #[prism(inner)] (delegation)
                match &attr.meta {
                    Meta::Path(_) => {
                        kind = Some(FieldKind::Prism);
                    }
                    Meta::List(_) => {
                        // #[prism(inner)] — delegation marker, skip
                    }
                    _ => {}
                }
            } else if attr.path().is_ident("traversal") {
                kind = Some(FieldKind::Traversal);
            } else if attr.path().is_ident("iso") {
                kind = Some(FieldKind::Iso);
            }
        }

        if let Some(k) = kind {
            annotated.push(AnnotatedField {
                ident,
                ty: field.ty.clone(),
                kind: k,
            });
        }
    }

    annotated
}

/// Validate optic annotations against field types.
fn validate_annotations(fields: &[AnnotatedField]) {
    for field in fields {
        // #[lens] on Option<T> is a compile error
        if let FieldKind::Lens = field.kind {
            if is_option_type(&field.ty) {
                panic!(
                    "#[lens] on field `{}`: Lens is total, but Option<T> is partial. Use #[prism] instead.",
                    field.ident
                );
            }
        }
    }
}

/// Check if a type is `Option<T>`.
fn is_option_type(ty: &Type) -> bool {
    if let Type::Path(type_path) = ty {
        if let Some(segment) = type_path.path.segments.last() {
            return segment.ident == "Option";
            // coverage: skip(unreachable: a Type::Path syn parses has at least one segment)
        }
    }
    false
}

/// Check if a type is `Vec<T>`.
fn is_vec_type(ty: &Type) -> bool {
    if let Type::Path(type_path) = ty {
        if let Some(segment) = type_path.path.segments.last() {
            return segment.ident == "Vec";
            // coverage: skip(unreachable: a Type::Path syn parses has at least one segment)
        }
    }
    false
}

/// Extract the inner type from `Option<T>` or `Vec<T>`.
fn extract_inner_type(ty: &Type) -> Option<&Type> {
    if let Type::Path(type_path) = ty {
        if let Some(segment) = type_path.path.segments.last() {
            if let syn::PathArguments::AngleBracketed(args) = &segment.arguments {
                if let Some(syn::GenericArgument::Type(inner)) = args.args.first() {
                    return Some(inner);
                }
            }
            // coverage: skip(unreachable: a Type::Path syn parses has at least one segment)
        }
    }
    None
}

/// Convert a snake_case field name to PascalCase for the accessor struct name.
fn to_pascal_case(s: &str) -> String {
    s.split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(c) => c.to_uppercase().to_string() + chars.as_str(),
                // coverage: skip(unreachable: the filter above keeps non-empty parts only)
                None => String::new(),
            }
        })
        .collect()
}

fn generate_accessors(
    struct_name: &syn::Ident,
    fields: &[AnnotatedField],
) -> proc_macro2::TokenStream {
    let mut tokens = proc_macro2::TokenStream::new();

    for field in fields {
        let field_ident = &field.ident;
        let field_name = field.ident.to_string();
        let pascal = to_pascal_case(&field_name);

        match field.kind {
            FieldKind::Lens => {
                let accessor_name = format_ident!("{}Lens", pascal, span = Span::call_site());
                let field_ty = &field.ty;

                tokens.extend(quote! {
                    /// Lens accessor for field `#field_name`. Total, bidirectional.
                    pub struct #accessor_name;

                    impl #accessor_name {
                        /// Get a reference to the field value.
                        pub fn view(source: &#struct_name) -> &#field_ty {
                            &source.#field_ident
                        }

                        /// Set the field value.
                        pub fn set(source: &mut #struct_name, value: #field_ty) {
                            source.#field_ident = value;
                        }
                    }

                    impl prismqueer::Named<#accessor_name> {
                        /// Create a named lens for this field.
                        pub fn lens() -> prismqueer::Named<#accessor_name> {
                            prismqueer::Named(#field_name, #accessor_name)
                        }
                    }
                });
            }
            FieldKind::Prism => {
                let accessor_name = format_ident!("{}Prism", pascal, span = Span::call_site());
                let inner_ty = extract_inner_type(&field.ty);

                if let Some(inner) = inner_ty {
                    if is_option_type(&field.ty) {
                        tokens.extend(quote! {
                            /// Prism accessor for field `#field_name`. Partial access.
                            pub struct #accessor_name;

                            impl #accessor_name {
                                /// Extract the value if present.
                                pub fn extract(source: &#struct_name) -> Option<&#inner> {
                                    source.#field_ident.as_ref()
                                }

                                /// Set the value (wraps in Some).
                                pub fn review(source: &mut #struct_name, value: #inner) {
                                    source.#field_ident = Some(value);
                                }
                            }

                            impl prismqueer::Named<#accessor_name> {
                                /// Create a named prism for this field.
                                pub fn prism() -> prismqueer::Named<#accessor_name> {
                                    prismqueer::Named(#field_name, #accessor_name)
                                }
                            }
                        });
                    } else {
                        // Non-Option prism: direct access with Option wrapping
                        let field_ty = &field.ty;
                        tokens.extend(quote! {
                            /// Prism accessor for field `#field_name`. Partial access.
                            pub struct #accessor_name;

                            impl #accessor_name {
                                /// Extract the value (always Some for non-Option types).
                                pub fn extract(source: &#struct_name) -> Option<&#field_ty> {
                                    Some(&source.#field_ident)
                                }

                                /// Set the value.
                                pub fn review(source: &mut #struct_name, value: #field_ty) {
                                    source.#field_ident = value;
                                }
                            }
                        });
                    }
                } else {
                    // Fallback for non-generic types
                    let field_ty = &field.ty;
                    tokens.extend(quote! {
                        pub struct #accessor_name;

                        impl #accessor_name {
                            pub fn extract(source: &#struct_name) -> Option<&#field_ty> {
                                Some(&source.#field_ident)
                            }

                            pub fn review(source: &mut #struct_name, value: #field_ty) {
                                source.#field_ident = value;
                            }
                        }
                    });
                }
            }
            FieldKind::Traversal => {
                let accessor_name = format_ident!("{}Traversal", pascal, span = Span::call_site());
                let field_ty = &field.ty;

                if is_vec_type(&field.ty) {
                    if let Some(inner) = extract_inner_type(&field.ty) {
                        tokens.extend(quote! {
                            /// Traversal accessor for field `#field_name`. Multiple targets.
                            pub struct #accessor_name;

                            impl #accessor_name {
                                /// Get a slice of all elements.
                                pub fn traverse(source: &#struct_name) -> &[#inner] {
                                    &source.#field_ident
                                }

                                /// Get a mutable reference to the vec.
                                pub fn traverse_mut(source: &mut #struct_name) -> &mut Vec<#inner> {
                                    &mut source.#field_ident
                                }
                            }

                            impl prismqueer::Named<#accessor_name> {
                                /// Create a named traversal for this field.
                                pub fn traversal() -> prismqueer::Named<#accessor_name> {
                                    prismqueer::Named(#field_name, #accessor_name)
                                }
                            }
                        });
                    }
                } else {
                    // Non-Vec traversal: just expose the field
                    tokens.extend(quote! {
                        pub struct #accessor_name;

                        impl #accessor_name {
                            pub fn traverse(source: &#struct_name) -> &#field_ty {
                                &source.#field_ident
                            }

                            pub fn traverse_mut(source: &mut #struct_name) -> &mut #field_ty {
                                &mut source.#field_ident
                            }
                        }
                    });
                }
            }
            FieldKind::Iso => {
                let accessor_name = format_ident!("{}Iso", pascal, span = Span::call_site());
                let field_ty = &field.ty;

                tokens.extend(quote! {
                    /// Iso accessor for field `#field_name`. Round-trip lossless.
                    pub struct #accessor_name;

                    impl #accessor_name {
                        /// Forward: get the field value.
                        pub fn forward(source: &#struct_name) -> &#field_ty {
                            &source.#field_ident
                        }

                        /// Backward: set the field value.
                        pub fn backward(source: &mut #struct_name, value: #field_ty) {
                            source.#field_ident = value;
                        }
                    }
                });
            }
        }
    }

    tokens
}

fn generate_optic_fields(
    struct_name: &syn::Ident,
    fields: &[AnnotatedField],
    impl_generics: &syn::ImplGenerics,
    ty_generics: &syn::TypeGenerics,
    where_clause: Option<&syn::WhereClause>,
) -> proc_macro2::TokenStream {
    if fields.is_empty() {
        return quote! {};
    }

    let entries: Vec<proc_macro2::TokenStream> = fields
        .iter()
        .map(|f| {
            let field_name = f.ident.to_string();
            let kind = match f.kind {
                FieldKind::Iso => quote! { prismqueer::OpticKind::Iso },
                FieldKind::Lens => quote! { prismqueer::OpticKind::Lens },
                FieldKind::Prism => quote! { prismqueer::OpticKind::Prism },
                FieldKind::Traversal => quote! { prismqueer::OpticKind::Traversal },
            };
            quote! {
                prismqueer::FieldOptic {
                    name: #field_name,
                    kind: #kind,
                }
            }
        })
        .collect();

    let count = entries.len();

    quote! {
        impl #impl_generics #struct_name #ty_generics #where_clause {
            /// Returns metadata about all optic-annotated fields.
            pub fn optic_fields() -> &'static [prismqueer::FieldOptic] {
                static FIELDS: [prismqueer::FieldOptic; #count] = [
                    #(#entries),*
                ];
                &FIELDS
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use syn::parse_quote;

    fn annotated(input: &DeriveInput) -> Vec<(String, &'static str)> {
        extract_annotated_fields(input)
            .iter()
            .map(|f| {
                let kind = match f.kind {
                    FieldKind::Lens => "lens",
                    FieldKind::Prism => "prism",
                    FieldKind::Traversal => "traversal",
                    FieldKind::Iso => "iso",
                };
                (f.ident.to_string(), kind)
            })
            .collect()
    }

    fn field(name: &str, ty: Type, kind: FieldKind) -> AnnotatedField {
        AnnotatedField {
            ident: format_ident!("{}", name),
            ty,
            kind,
        }
    }

    #[test]
    fn lambda_expands_to_the_oid_and_the_lambda_impls() {
        let input: DeriveInput = parse_quote! {
            #[oid("@parse")]
            pub struct Parse;
        };
        let out = lambda(&input).to_string();
        assert!(out.contains("\"@parse\""), "{out}");
        assert!(out.contains("prismqueer :: Addressable for Parse"), "{out}");
        assert!(out.contains("prismqueer :: lambda :: Composable"), "{out}");
    }

    #[test]
    #[should_panic(expected = "value must start with '@', got: \"parse\"")]
    fn an_oid_without_its_at_is_refused() {
        let input: DeriveInput = parse_quote! {
            #[oid("parse")]
            pub struct Parse;
        };
        extract_oid_name(&input, "Lambda");
    }

    #[test]
    #[should_panic(expected = "#[derive(Prism)] requires #[oid(\"@name\")] attribute")]
    fn a_missing_oid_is_refused() {
        let input: DeriveInput = parse_quote! {
            pub struct Parse;
        };
        extract_oid_name(&input, "Prism");
    }

    /// An `oid` that isn't `#[oid("…")]` names nothing, so the derive
    /// asks for one; other attributes are passed over.
    #[test]
    fn an_oid_that_is_not_a_string_literal_is_missing() {
        let found: DeriveInput = parse_quote! {
            #[allow(dead_code)]
            #[oid("@found")]
            pub struct Found;
        };
        assert_eq!(extract_oid_name(&found, "Prism"), "@found");
        let malformed: [DeriveInput; 3] = [
            parse_quote! { #[oid(42)] pub struct Number; },
            parse_quote! { #[oid(found)] pub struct Path; },
            parse_quote! { #[oid = "@found"] pub struct NameValue; },
        ];
        for input in malformed {
            let refused = std::panic::catch_unwind(|| extract_oid_name(&input, "Prism"))
                .expect_err("refused");
            let message = refused.downcast_ref::<String>().expect("a message");
            assert_eq!(
                message,
                "#[derive(Prism)] requires #[oid(\"@name\")] attribute"
            );
        }
    }

    #[test]
    #[should_panic(expected = "#[lens] on field `note`: Lens is total, but Option<T> is partial")]
    fn a_lens_on_an_option_is_refused() {
        validate_annotations(&[field("note", parse_quote!(Option<u8>), FieldKind::Lens)]);
    }

    /// Only named fields carry optics, and only the bare annotations name
    /// one: `#[prism(inner)]` and `#[prism = "…"]` don't.
    #[test]
    fn only_named_fields_with_a_bare_annotation_are_optics() {
        let tuple: DeriveInput = parse_quote! { struct T(#[lens] u8); };
        assert!(annotated(&tuple).is_empty());
        let sum: DeriveInput = parse_quote! { enum E { A } };
        assert!(annotated(&sum).is_empty());
        let named: DeriveInput = parse_quote! {
            struct N {
                #[lens] a: u8,
                #[prism] b: Option<u8>,
                #[prism(inner)] c: u8,
                #[prism = "x"] d: u8,
                #[traversal] e: Vec<u8>,
                #[iso] f: u8,
                g: u8,
            }
        };
        assert_eq!(
            annotated(&named),
            [
                ("a".to_string(), "lens"),
                ("b".to_string(), "prism"),
                ("e".to_string(), "traversal"),
                ("f".to_string(), "iso"),
            ]
        );
    }

    #[test]
    fn types_that_are_not_paths_are_neither_option_nor_vec() {
        let reference: Type = parse_quote!(&u8);
        let array: Type = parse_quote!([u8; 4]);
        assert!(!is_option_type(&reference));
        assert!(!is_vec_type(&array));
        assert!(extract_inner_type(&reference).is_none());
        let bare: Type = parse_quote!(u8);
        assert!(extract_inner_type(&bare).is_none());
        let lifetime: Type = parse_quote!(Cow<'static, str>);
        assert!(extract_inner_type(&lifetime).is_none());
    }

    /// A prism on a generic type that isn't Option, a prism on a
    /// non-generic type, and a traversal that isn't over a Vec: each
    /// still gets its accessor, over the field as it is.
    #[test]
    fn accessors_for_fields_that_are_not_option_or_vec() {
        let name = format_ident!("S");
        let out = generate_accessors(
            &name,
            &[
                field("boxed", parse_quote!(Box<u8>), FieldKind::Prism),
                field("plain", parse_quote!(u8), FieldKind::Prism),
                field("one", parse_quote!(u8), FieldKind::Traversal),
            ],
        )
        .to_string();
        assert!(
            out.contains("pub fn extract (source : & S) -> Option < & Box < u8 > >"),
            "{out}"
        );
        assert!(
            out.contains("pub fn extract (source : & S) -> Option < & u8 >"),
            "{out}"
        );
        assert!(
            out.contains("pub fn traverse (source : & S) -> & u8"),
            "{out}"
        );
        assert!(
            out.contains("BoxedPrism") && out.contains("PlainPrism"),
            "{out}"
        );
        assert!(out.contains("OneTraversal"), "{out}");
    }
}
