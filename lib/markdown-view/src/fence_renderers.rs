//! Window-local fence render requests. Views own the requests; the host's queue
//! cannot keep a removed block or a retired registration alive.

use std::{
	cell::{Cell, OnceCell, RefCell},
	collections::VecDeque,
	rc::{Rc, Weak},
};

use stencil_ui::Document;

/// The optional host's fence languages and work queue, kept on the document
/// root.
#[derive(Default)]
pub struct FenceRenderers {
	languages: Rc<[Rc<str>]>,
	pending:   RefCell<VecDeque<Weak<FenceRender>>>,
	catalog:   u64,
	completed: Cell<u64>,
}

impl FenceRenderers {
	/// Largest payload passed to a renderer, in UTF-8 bytes.
	pub const MAX_SOURCE: usize = 64 * 1024;

	/// Publishes active registrations in precedence order. A new registration
	/// for the same name must use a new `Rc`, including after a plugin reload.
	pub fn publish(ui: &mut Document, languages: Rc<[Rc<str>]>) {
		let root = ui.root();
		if let Some(renderers) = ui.state_mut::<Self>(root) {
			if Rc::ptr_eq(&renderers.languages, &languages)
				|| (renderers.languages.len() == languages.len()
					&& renderers
						.languages
						.iter()
						.zip(languages.iter())
						.all(|(a, b)| Rc::ptr_eq(a, b)))
			{
				return;
			}
			renderers.languages = languages;
			renderers.catalog += 1;
		} else if !languages.is_empty() {
			ui.set_state(root, Self { languages, catalog: 1, ..Self::default() });
		} else {
			return;
		}
		ui.wake_at(ui.now);
	}

	/// Renderer revisions a retained view compares before revisiting its fences.
	pub fn revision(&self) -> (u64, u64) {
		(self.catalog, self.completed.get())
	}

	/// The active registration for the exact identifier `lang`.
	pub fn language(&self, lang: &str) -> Option<&Rc<str>> {
		self.languages.iter().find(|name| name.as_ref() == lang)
	}

	/// Enqueues a block for an installed renderer. The block owns the request.
	pub fn request(&self, lang: &str, source: &str) -> Option<Rc<FenceRender>> {
		if source.len() > Self::MAX_SOURCE {
			return None;
		}
		let language = Rc::clone(self.language(lang)?);
		let render = Rc::new(FenceRender { language, source: source.into(), svg: OnceCell::new() });
		self.pending.borrow_mut().push_back(Rc::downgrade(&render));
		Some(render)
	}

	/// Takes the next live job for a still-current registration, outside layout.
	pub fn take(&self) -> Option<Rc<FenceRender>> {
		let mut pending = self.pending.borrow_mut();
		while let Some(render) = pending.pop_front() {
			if let Some(render) = render.upgrade()
				&& self
					.language(&render.language)
					.is_some_and(|lang| Rc::ptr_eq(lang, &render.language))
			{
				return Some(render);
			}
		}
		None
	}

	/// Delivers the host's result, invalidating views only when there is art to
	/// show.
	pub fn finish(&self, render: &FenceRender, svg: Option<Box<str>>) {
		if let Some(svg) = svg
			&& render.svg.set(svg).is_ok()
		{
			self.completed.set(self.completed.get() + 1);
		}
	}
}

/// A pending or finished render held by the block that requested it.
pub struct FenceRender {
	/// The exact registered name and the identity of this registration.
	pub language: Rc<str>,
	/// Original fence payload, treated as data by the host.
	pub source:   Box<str>,
	svg:          OnceCell<Box<str>>,
}

impl FenceRender {
	/// The renderer's output, if a render has succeeded.
	pub fn svg(&self) -> Option<&str> {
		self.svg.get().map(Box::as_ref)
	}
}
