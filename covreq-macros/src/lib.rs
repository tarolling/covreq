//! The `#[req]` attribute for [covreq](https://github.com/tarolling/covreq).
//!
//! Depend on the `covreq` crate instead of this one; it re-exports [`macro@req`] and controls
//! the `validate` feature.

// `#[cfg_attr(any(), covreq::req(...))]` links items to covreq's own requirements. The
// predicate is always false, so it never expands (covreq depends on this crate), but
// `cargo covreq` still reads it.

use std::collections::HashSet;
use std::path::PathBuf;

use covreq_core::ReqId;
use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::{ToTokens, quote};
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::{Item, LitStr, Token};

/// Links an item to one or more requirements: `#[req("SW-1.2")]`.
///
/// Supported on functions, methods, test functions, structs, enums, traits, and impl blocks.
/// The item is returned unchanged. IDs are always checked against the grammar in `SPEC.md`;
/// with the `validate` feature they must also be declared (and not retired) in
/// `requirements.toml`.
#[cfg_attr(any(), covreq::req("CR-3.1"))]
#[proc_macro_attribute]
pub fn req(attr: TokenStream, item: TokenStream) -> TokenStream {
    let item: TokenStream2 = item.into();
    match expand(attr.into(), item.clone()) {
        Ok(tokens) => tokens.into(),
        Err(err) => {
            let err = err.to_compile_error();
            quote!(#err #item).into()
        }
    }
}

#[derive(Default)]
struct Errors(Option<syn::Error>);

impl Errors {
    fn push(&mut self, e: syn::Error) {
        match &mut self.0 {
            Some(all) => all.combine(e),
            None => self.0 = Some(e),
        }
    }

    fn finish(self) -> syn::Result<()> {
        self.0.map_or(Ok(()), Err)
    }

    /// Adds a final error and returns everything collected.
    fn fail(self, e: syn::Error) -> syn::Error {
        match self.0 {
            Some(mut all) => {
                all.combine(e);
                all
            }
            None => e,
        }
    }
}

#[cfg_attr(any(), covreq::req("CR-3.1", "CR-3.2"))]
fn expand(attr: TokenStream2, item: TokenStream2) -> syn::Result<TokenStream2> {
    let lits = Punctuated::<LitStr, Token![,]>::parse_terminated
        .parse2(attr)
        .map_err(|e| {
            syn::Error::new(
                e.span(),
                "expected requirement IDs as string literals, e.g. #[req(\"SW-1\")]",
            )
        })?;
    if lits.is_empty() {
        return Err(syn::Error::new(
            Span::call_site(),
            "expected at least one requirement ID, e.g. #[req(\"SW-1\")]",
        ));
    }

    let mut errors = Errors::default();
    let mut ids = Vec::new();
    let mut seen = HashSet::new();
    for lit in &lits {
        match ReqId::parse(&lit.value()) {
            Ok(id) if !seen.insert(id.clone()) => {
                errors.push(syn::Error::new(
                    lit.span(),
                    format!("duplicate requirement ID `{id}`"),
                ));
            }
            Ok(id) => ids.push((id, lit.clone())),
            Err(e) => errors.push(syn::Error::new(lit.span(), e.to_string())),
        }
    }

    let parsed = syn::parse2::<Item>(item).ok().filter(|i| {
        matches!(
            i,
            Item::Fn(_) | Item::Struct(_) | Item::Enum(_) | Item::Trait(_) | Item::Impl(_)
        )
    });
    let Some(mut parsed) = parsed else {
        return Err(errors.fail(syn::Error::new(
            Span::call_site(),
            "#[req] supports functions, methods, structs, enums, traits, and impl blocks",
        )));
    };
    errors.finish()?;

    let Some(path) = validate(&ids)? else {
        return Ok(parsed.into_token_stream());
    };
    let tracking = tracking_tokens(&path);
    Ok(match &mut parsed {
        // Fns may be methods, where a sibling item is not allowed, so inject into the body.
        Item::Fn(f) => {
            f.block
                .stmts
                .insert(0, syn::Stmt::Item(syn::parse2(tracking)?));
            parsed.into_token_stream()
        }
        _ => quote!(#parsed #tracking),
    })
}

/// Makes rustc rebuild the crate when the requirements file or `COVREQ_FILE` changes.
#[cfg_attr(any(), covreq::req("CR-3.4"))]
fn tracking_tokens(path: &std::path::Path) -> TokenStream2 {
    let path = path.to_string_lossy();
    let env = covreq_core::discover::ENV_VAR;
    quote! {
        const _: () = {
            let _ = ::core::include_bytes!(#path);
            let _ = ::core::option_env!(#env);
        };
    }
}

#[cfg(not(feature = "validate"))]
fn validate(_ids: &[(ReqId, LitStr)]) -> syn::Result<Option<PathBuf>> {
    Ok(None)
}

/// Checks IDs against `requirements.toml`. Returns the file path when validation ran.
#[cfg_attr(any(), covreq::req("CR-3.3", "CR-3.5"))]
#[cfg(feature = "validate")]
fn validate(ids: &[(ReqId, LitStr)]) -> syn::Result<Option<PathBuf>> {
    use covreq_core::Status;
    use covreq_core::discover::{ENV_VAR, FILE_NAME};

    let Some(manifest_dir) = std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from) else {
        return Ok(None);
    };
    // Packaged sources (registry deps, `cargo install`, `cargo publish` verification) do not
    // ship the workspace's requirements file, so only local sources are validated.
    if manifest_dir.join("Cargo.toml.orig").exists() {
        return Ok(None);
    }
    let Some(path) = covreq_core::discover::locate(&manifest_dir) else {
        return Err(syn::Error::new(
            Span::call_site(),
            format!(
                "covreq: no {FILE_NAME} found in {} or any parent directory; run `cargo covreq init` or set {ENV_VAR}",
                manifest_dir.display(),
            ),
        ));
    };
    let path = std::path::absolute(&path).unwrap_or(path);
    let registry = cache::load(&path)
        .map_err(|msg| syn::Error::new(Span::call_site(), format!("covreq: {msg}")))?;

    let mut errors = Errors::default();
    for (id, lit) in ids {
        let message = if registry.get(id).is_none() {
            let hint = registry
                .suggest(id.as_str())
                .map(|s| format!("; did you mean `{s}`?"))
                .unwrap_or_default();
            format!("unknown requirement `{id}`: not declared in {FILE_NAME}{hint}")
        } else if registry.effective_status(id) == Status::Retired {
            format!("requirement `{id}` is retired and must not be referenced (SPEC rule 12)")
        } else {
            continue;
        };
        errors.push(syn::Error::new(lit.span(), message));
    }
    errors.finish()?;
    Ok(Some(path))
}

/// Parsed registries, reused across expansions in one compiler or rust-analyzer process and
/// refreshed when the file's modification time or length changes.
#[cfg(feature = "validate")]
mod cache {
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};
    use std::time::SystemTime;

    use covreq_core::Registry;

    type Stamp = (Option<SystemTime>, u64);
    type Entry = (Stamp, Result<Arc<Registry>, String>);

    static CACHE: Mutex<Option<HashMap<PathBuf, Entry>>> = Mutex::new(None);

    pub fn load(path: &Path) -> Result<Arc<Registry>, String> {
        let stamp = std::fs::metadata(path)
            .map(|m| (m.modified().ok(), m.len()))
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        let map = guard.get_or_insert_with(HashMap::new);
        if let Some((cached, result)) = map.get(path)
            && *cached == stamp
        {
            return result.clone();
        }
        let result = Registry::load(path)
            .map(Arc::new)
            .map_err(|e| e.to_string());
        map.insert(path.to_owned(), (stamp, result.clone()));
        result
    }
}
