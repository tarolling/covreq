//! Static source scanner: walks each cargo target's module tree and collects `#[req]` items
//! and test functions.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use cargo_metadata::{Metadata, TargetKind as CargoKind};
use covreq_core::{ReqId, Settings, TargetKind};
use globset::{Glob, GlobSet, GlobSetBuilder};
use quote::ToTokens;
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::{Attribute, ImplItem, LitStr, Token, TraitItem};

use crate::model::{Item, ItemKind, Ref, Role};

/// The root source file of a cargo target.
#[derive(Debug, Clone)]
pub struct TargetRoot {
    /// Crate name as used in paths (`-` replaced by `_`).
    pub krate: String,
    pub kind: TargetKind,
    pub root: PathBuf,
}

/// A `#[req]` attribute the scanner could not read.
#[derive(Debug, Clone)]
pub struct ScanIssue {
    /// Index of the annotated item in [`ScanOutput::items`].
    pub item: usize,
    pub file: String,
    pub line: usize,
    pub message: String,
}

#[derive(Debug, Default)]
pub struct ScanOutput {
    pub items: Vec<Item>,
    pub issues: Vec<ScanIssue>,
    /// Files that could not be read or parsed, and unresolved `mod` declarations.
    pub warnings: Vec<String>,
    pub files_scanned: usize,
}

/// Selects target roots from cargo metadata.
#[covreq::req("CR-4.1")]
pub fn targets(
    meta: &Metadata,
    packages: &[String],
    kinds: &[TargetKind],
) -> Result<Vec<TargetRoot>> {
    let members = meta.workspace_packages();
    for name in packages {
        if !members.iter().any(|p| p.name.as_str() == name) {
            bail!("package `{name}` is not a member of this workspace");
        }
    }
    let mut roots = Vec::new();
    for pkg in members {
        if !packages.is_empty() && !packages.iter().any(|n| n == pkg.name.as_str()) {
            continue;
        }
        for target in &pkg.targets {
            let Some(kind) = target.kind.iter().find_map(map_kind) else {
                continue;
            };
            if kinds.contains(&kind) {
                roots.push(TargetRoot {
                    krate: target.name.replace('-', "_"),
                    kind,
                    root: target.src_path.clone().into_std_path_buf(),
                });
            }
        }
    }
    // Libraries first so shared files are attributed to the library crate.
    roots.sort_by_key(|t| t.kind != TargetKind::Lib);
    Ok(roots)
}

fn map_kind(kind: &CargoKind) -> Option<TargetKind> {
    match kind {
        CargoKind::Lib
        | CargoKind::RLib
        | CargoKind::DyLib
        | CargoKind::CDyLib
        | CargoKind::StaticLib
        | CargoKind::ProcMacro => Some(TargetKind::Lib),
        CargoKind::Bin => Some(TargetKind::Bin),
        CargoKind::Test => Some(TargetKind::Test),
        CargoKind::Bench => Some(TargetKind::Bench),
        CargoKind::Example => Some(TargetKind::Example),
        _ => None,
    }
}

/// Builds the exclude matcher from settings.
#[covreq::req("CR-4.6")]
pub fn exclude_set(patterns: &[String]) -> Result<GlobSet> {
    let mut b = GlobSetBuilder::new();
    for p in patterns {
        b.add(Glob::new(p).with_context(|| format!("invalid covreq.exclude pattern `{p}`"))?);
    }
    Ok(b.build()?)
}

/// Scans all targets.
pub fn scan(
    workspace_root: &Path,
    targets: &[TargetRoot],
    settings: &Settings,
    exclude: &GlobSet,
) -> ScanOutput {
    let mut s = Scanner {
        workspace_root,
        settings,
        exclude,
        visited: HashSet::new(),
        out: ScanOutput::default(),
    };
    for t in targets {
        let dir = t.root.parent().map(Path::to_path_buf).unwrap_or_default();
        s.scan_file(t, &t.root, &[], &dir);
    }
    s.out
}

struct Scanner<'a> {
    workspace_root: &'a Path,
    settings: &'a Settings,
    exclude: &'a GlobSet,
    visited: HashSet<PathBuf>,
    out: ScanOutput,
}

/// Where items being visited live.
struct Ctx<'a> {
    target: &'a TargetRoot,
    file: &'a str,
    mods: &'a [String],
    /// Directory for child `mod foo;` declarations.
    mod_dir: &'a Path,
    /// Directory of the current source file, for `#[path]` at file level.
    file_dir: &'a Path,
    inline_depth: usize,
}

impl Scanner<'_> {
    fn rel(&self, path: &Path) -> String {
        let rel = path.strip_prefix(self.workspace_root).unwrap_or(path);
        rel.to_string_lossy().replace('\\', "/")
    }

    #[covreq::req("CR-4.2", "CR-4.6")]
    fn scan_file(&mut self, target: &TargetRoot, path: &Path, mods: &[String], mod_dir: &Path) {
        let key = path.canonicalize().unwrap_or_else(|_| path.to_owned());
        if !self.visited.insert(key) {
            return;
        }
        let rel = self.rel(path);
        if self.exclude.is_match(&rel) {
            return;
        }
        let src = match std::fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) => {
                self.out.warnings.push(format!("{rel}: cannot read: {e}"));
                return;
            }
        };
        let file = match syn::parse_file(&src) {
            Ok(f) => f,
            Err(e) => {
                let line = e.span().start().line;
                self.out
                    .warnings
                    .push(format!("{rel}:{line}: cannot parse: {e}"));
                return;
            }
        };
        self.out.files_scanned += 1;
        let file_dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let ctx = Ctx {
            target,
            file: &rel,
            mods,
            mod_dir,
            file_dir: &file_dir,
            inline_depth: 0,
        };
        self.visit_items(&ctx, &file.items);
    }

    #[covreq::req("CR-4.3")]
    fn visit_items(&mut self, ctx: &Ctx<'_>, items: &[syn::Item]) {
        for item in items {
            match item {
                syn::Item::Fn(f) => {
                    let name = f.sig.ident.to_string();
                    self.record(
                        ctx,
                        &f.attrs,
                        ItemKind::Fn,
                        &name,
                        &name,
                        f.sig.ident.span(),
                    );
                }
                syn::Item::Struct(s) => {
                    let name = s.ident.to_string();
                    self.record(
                        ctx,
                        &s.attrs,
                        ItemKind::Struct,
                        &name,
                        &name,
                        s.ident.span(),
                    );
                }
                syn::Item::Enum(e) => {
                    let name = e.ident.to_string();
                    self.record(ctx, &e.attrs, ItemKind::Enum, &name, &name, e.ident.span());
                }
                syn::Item::Trait(t) => {
                    let owner = t.ident.to_string();
                    self.record(
                        ctx,
                        &t.attrs,
                        ItemKind::Trait,
                        &owner,
                        &owner,
                        t.ident.span(),
                    );
                    for ti in &t.items {
                        if let TraitItem::Fn(m) = ti {
                            let name = format!("{owner}::{}", m.sig.ident);
                            self.record(
                                ctx,
                                &m.attrs,
                                ItemKind::Method,
                                &name,
                                &name,
                                m.sig.ident.span(),
                            );
                        }
                    }
                }
                syn::Item::Impl(i) => {
                    let ty = type_name(&i.self_ty);
                    let display = match &i.trait_ {
                        Some((path, _)) => {
                            let neg = if i.modifiers.polarity.is_some() {
                                "!"
                            } else {
                                ""
                            };
                            format!("impl {neg}{} for {ty}", path_name(path))
                        }
                        None => format!("impl {ty}"),
                    };
                    let segment = format!("<{display}>");
                    self.record(
                        ctx,
                        &i.attrs,
                        ItemKind::Impl,
                        &display,
                        &segment,
                        i.impl_token.span,
                    );
                    for ii in &i.items {
                        if let ImplItem::Fn(m) = ii {
                            let name = format!("{ty}::{}", m.sig.ident);
                            self.record(
                                ctx,
                                &m.attrs,
                                ItemKind::Method,
                                &name,
                                &name,
                                m.sig.ident.span(),
                            );
                        }
                    }
                }
                syn::Item::Mod(m) => self.visit_mod(ctx, m),
                _ => {}
            }
        }
    }

    #[covreq::req("CR-4.2")]
    fn visit_mod(&mut self, ctx: &Ctx<'_>, m: &syn::ItemMod) {
        let name = m.ident.to_string();
        let name = name.strip_prefix("r#").unwrap_or(&name).to_owned();
        let mut mods = ctx.mods.to_vec();
        mods.push(name.clone());
        let path_attr = path_attr(&m.attrs);

        if let Some((_, items)) = &m.content {
            let mod_dir = match &path_attr {
                Some(p) => ctx.mod_dir.join(p),
                None => ctx.mod_dir.join(&name),
            };
            let inner = Ctx {
                mods: &mods,
                mod_dir: &mod_dir,
                inline_depth: ctx.inline_depth + 1,
                ..*ctx
            };
            self.visit_items(&inner, items);
            return;
        }

        let (file, child_dir) = if let Some(p) = path_attr {
            let base = if ctx.inline_depth == 0 {
                ctx.file_dir
            } else {
                ctx.mod_dir
            };
            let file = base.join(p);
            let dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
            (Some(file), dir)
        } else {
            let flat = ctx.mod_dir.join(format!("{name}.rs"));
            let nested = ctx.mod_dir.join(&name).join("mod.rs");
            let file = [flat, nested].into_iter().find(|p| p.is_file());
            (file, ctx.mod_dir.join(&name))
        };
        match file {
            Some(f) if f.is_file() => self.scan_file(ctx.target, &f, &mods, &child_dir),
            _ => self.out.warnings.push(format!(
                "{}:{}: cannot find source file for `mod {name};`",
                ctx.file,
                m.ident.span().start().line
            )),
        }
    }

    #[covreq::req("CR-4.3")]
    fn record(
        &mut self,
        ctx: &Ctx<'_>,
        attrs: &[Attribute],
        kind: ItemKind,
        name: &str,
        last_segment: &str,
        span: proc_macro2::Span,
    ) {
        let is_test = matches!(kind, ItemKind::Fn | ItemKind::Method)
            && is_test_fn(attrs, &self.settings.test_attributes);
        let mut refs = Vec::new();
        let mut metas = Vec::new();
        for attr in attrs {
            req_metas(&attr.meta, &mut metas);
        }
        let annotated = !metas.is_empty();
        for meta in &metas {
            match parse_req_args(meta) {
                Ok(lits) if lits.is_empty() => {
                    self.issue(ctx, meta.span(), "#[req] needs at least one requirement ID")
                }
                Ok(lits) => refs.extend(lits.into_iter().map(|lit| {
                    let raw = lit.value();
                    Ref {
                        parsed: ReqId::parse(&raw),
                        raw,
                        line: lit.span().start().line,
                    }
                })),
                Err(_) => self.issue(
                    ctx,
                    meta.span(),
                    "cannot read #[req] arguments: expected string literals such as #[req(\"SW-1\")]",
                ),
            }
        }
        if !annotated && !is_test {
            return;
        }
        let mut path: Vec<&str> = vec![&ctx.target.krate];
        path.extend(ctx.mods.iter().map(String::as_str));
        path.push(last_segment);
        self.out.items.push(Item {
            index: self.out.items.len(),
            kind,
            role: if is_test { Role::Test } else { Role::Impl },
            krate: ctx.target.krate.clone(),
            target: ctx.target.kind,
            path: path.join("::"),
            name: name.to_owned(),
            file: ctx.file.to_owned(),
            line: span.start().line,
            refs,
        });
    }

    /// Records a problem with the item about to be pushed.
    fn issue(&mut self, ctx: &Ctx<'_>, span: proc_macro2::Span, message: &str) {
        self.out.issues.push(ScanIssue {
            item: self.out.items.len(),
            file: ctx.file.to_owned(),
            line: span.start().line,
            message: message.to_owned(),
        });
    }
}

fn path_segments(path: &syn::Path) -> Vec<String> {
    path.segments.iter().map(|s| s.ident.to_string()).collect()
}

/// Collects `req(...)` and `covreq::req(...)` metas, including those inside `cfg_attr`
/// (whatever its predicate, since the scanner ignores `cfg`).
#[covreq::req("CR-4.5")]
fn req_metas(meta: &syn::Meta, out: &mut Vec<syn::Meta>) {
    let segs = path_segments(meta.path());
    if segs == ["req"] || segs == ["covreq", "req"] {
        out.push(meta.clone());
    } else if segs == ["cfg_attr"]
        && let Ok(list) = meta.require_list()
        && let Ok(nested) =
            list.parse_args_with(Punctuated::<syn::Meta, Token![,]>::parse_terminated)
    {
        for m in nested.iter().skip(1) {
            req_metas(m, out);
        }
    }
}

fn parse_req_args(meta: &syn::Meta) -> syn::Result<Vec<LitStr>> {
    let list = meta.require_list()?;
    let lits = Punctuated::<LitStr, Token![,]>::parse_terminated.parse2(list.tokens.clone())?;
    Ok(lits.into_iter().collect())
}

/// Entries without `::` match the attribute's last segment; entries with `::` match its full path.
#[covreq::req("CR-4.4")]
pub fn is_test_fn(attrs: &[Attribute], test_attributes: &[String]) -> bool {
    attrs.iter().any(|a| {
        let segs = path_segments(a.path());
        test_attributes.iter().any(|t| {
            let t = t.trim_start_matches("::");
            if t.contains("::") {
                segs.join("::") == t
            } else {
                segs.last().is_some_and(|l| l == t)
            }
        })
    })
}

fn path_attr(attrs: &[Attribute]) -> Option<String> {
    attrs.iter().find_map(|a| {
        if !a.path().is_ident("path") {
            return None;
        }
        let nv = a.meta.require_name_value().ok()?;
        match &nv.value {
            syn::Expr::Lit(syn::ExprLit {
                lit: syn::Lit::Str(s),
                ..
            }) => Some(s.value()),
            _ => None,
        }
    })
}

fn path_name(path: &syn::Path) -> String {
    path.segments
        .last()
        .map(|s| s.ident.to_string())
        .unwrap_or_default()
}

/// A short, readable name for an impl's self type.
fn type_name(ty: &syn::Type) -> String {
    match ty {
        syn::Type::Path(p) => path_name(&p.path),
        syn::Type::Reference(r) => format!("&{}", type_name(&r.elem)),
        other => other.to_token_stream().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[covreq::req("CR-4.4")]
    #[test]
    fn test_attribute_matching() {
        let attrs: Vec<Attribute> = vec![syn::parse_quote!(#[tokio::test])];
        let defaults = Settings::default().test_attributes;
        assert!(is_test_fn(&attrs, &defaults));
        assert!(is_test_fn(&attrs, &["tokio::test".into()]));
        assert!(!is_test_fn(&attrs, &["async_std::test".into()]));
        let attrs: Vec<Attribute> = vec![syn::parse_quote!(#[inline])];
        assert!(!is_test_fn(&attrs, &defaults));
    }
}
