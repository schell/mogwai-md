//! # mogwai-md
//!
//! A markdown rendering widget for [mogwai](https://github.com/schell/mogwai).
//!
//! `mogwai-md` parses markdown using [pulldown-cmark](https://github.com/raphlinus/pulldown-cmark)
//! and lowers the event stream directly into a mogwai view tree. Because it
//! builds real DOM elements (not an HTML string), the same widget works in WASM
//! (`mogwai::web::Web`) and server-side rendering (`mogwai::ssr::Ssr`).
//!
//! ## Quickstart
//!
//! ```no_run
//! use mogwai::prelude::*;
//! use mogwai::web::Web;
//! use mogwai_md::Markdown;
//!
//! let md = Markdown::<Web>::new("# Hello, world\n\nThis is **mogwai-md**.");
//! mogwai::web::body().append_child(&md);
//! ```
//!
//! See the `examples/demo` crate for a trunk-servable example.
#![forbid(unsafe_code)]

pub use pulldown_cmark;

mod builder;
mod inline;
mod slug;

pub use builder::{append_children, children, children_with_resolver, default_options};

use mogwai::prelude::*;
use std::sync::Arc;

/// The kind of URL-bearing node the parser is building.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkKind {
    /// An `<a>` element.
    Link,
    /// An `<img>` element.
    Image,
}

/// How the host wants a link to behave.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LinkDisposition {
    /// Apply mogwai-md's normal internal/external detection to the
    /// rewritten URL.
    #[default]
    Auto,
    /// An in-page or same-document link. No external attributes.
    InPage,
    /// An external link. Gets `rel="nofollow noopener"` and
    /// `target="_blank"`.
    External,
    /// A link the host application intercepts itself. No external
    /// attributes are added.
    App,
}

/// One resolved URL plus the attributes the host wants on the node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkRewrite {
    /// The URL to place in `href` or `src`.
    pub url: String,
    /// The link's behavior.
    pub disposition: LinkDisposition,
    /// Extra attributes set on the node after `href`/`src` and `title`.
    pub attributes: Vec<(String, String)>,
}

impl LinkRewrite {
    /// A rewrite with automatic external detection.
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            disposition: LinkDisposition::Auto,
            attributes: Vec::new(),
        }
    }

    /// An application-intercepted link. The host handles clicks.
    pub fn app(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            disposition: LinkDisposition::App,
            attributes: Vec::new(),
        }
    }

    /// An in-page link that must not get external attributes.
    pub fn in_page(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            disposition: LinkDisposition::InPage,
            attributes: Vec::new(),
        }
    }

    /// An external link that always gets external attributes.
    pub fn external(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            disposition: LinkDisposition::External,
            attributes: Vec::new(),
        }
    }

    /// Add one attribute to the rewritten node.
    pub fn with_attribute(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.attributes.push((name.into(), value.into()));
        self
    }
}

/// Host hook for rewriting link and image URLs while building the view
/// tree. Returning `None` leaves mogwai-md's default handling in place.
pub trait LinkResolver {
    fn resolve(&self, kind: LinkKind, url: &str) -> Option<LinkRewrite>;
}

/// A read-only markdown rendering widget.
///
/// Generic over `V: View` so the same widget works in WASM
/// (`mogwai::web::Web`) and SSR (`mogwai::ssr::Ssr`).
///
/// Construct with [`Markdown::new`] and update in place with
/// [`Markdown::set_source`]. The widget is a `<div class="mogwai-md">`
/// containing the rendered markdown as a tree of child elements.
#[derive(ViewChild)]
pub struct Markdown<V: View> {
    #[child]
    root: V::Element,
    /// Top-level block elements appended to `root`. Tracked so
    /// [`Markdown::set_source`] can remove them by identity before rebuilding.
    blocks: Vec<V::Element>,
    /// Optional host URL rewriter, retained so rebuilds use the same
    /// resolution rules as the initial render.
    resolver: Option<Arc<dyn LinkResolver>>,
}

impl<V: View> Markdown<V> {
    /// Render the given markdown source into a new widget.
    ///
    /// Uses [`default_options`] (CommonMark + GFM tables, strikethrough, task
    /// lists). For custom options, use [`Markdown::new_with`].
    pub fn new(src: &str) -> Self {
        Self::new_with(src, default_options())
    }

    /// Render the given markdown source with the given parser options.
    pub fn new_with(src: &str, opts: pulldown_cmark::Options) -> Self {
        Self::new_with_resolver(src, opts, None)
    }

    /// Render with a host link resolver. The resolver is retained and
    /// reused by [`Markdown::set_source`] and [`Markdown::set_source_with`].
    pub fn new_with_resolver(
        src: &str,
        opts: pulldown_cmark::Options,
        resolver: Option<Arc<dyn LinkResolver>>,
    ) -> Self {
        let root = V::Element::new("div");
        root.set_property("class", "mogwai-md");
        let blocks = builder::children_with_resolver::<V>(src, opts, resolver.as_deref());
        for block in &blocks {
            root.append_child(block);
        }
        Self {
            root,
            blocks,
            resolver,
        }
    }

    /// Replace the rendered content with a new markdown source.
    ///
    /// In v0.1 this performs a wholesale rebuild: it removes all existing child
    /// nodes from the root `<div>` and appends a freshly parsed tree. No
    /// diffing is performed.
    pub fn set_source(&mut self, src: &str) {
        self.set_source_with(src, default_options());
    }

    /// Replace the rendered content with a new source and custom options.
    pub fn set_source_with(&mut self, src: &str, opts: pulldown_cmark::Options) {
        for block in &self.blocks {
            self.root.remove_child(block);
        }
        self.blocks = builder::children_with_resolver::<V>(src, opts, self.resolver.as_deref());
        for block in &self.blocks {
            self.root.append_child(block);
        }
    }
}

impl<V: View> Default for Markdown<V> {
    fn default() -> Self {
        Self::new("")
    }
}
