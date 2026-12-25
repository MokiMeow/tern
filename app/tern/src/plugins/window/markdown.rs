//! Window plugin callbacks for native Markdown figures. The document queues
//! work, and the window spends one formatter turn on it per editor frame.

use stencil_markdown_view::FenceRenderers;

use super::*;

/// The renderer for one exact fence identifier.
pub(super) struct Renderer {
	/// A new allocation identifies a new registration, even for the same name.
	pub(super) language: Rc<str>,
	/// Budget and pause state are scoped to this identifier.
	hook:                Rc<str>,
	function:            Function,
}

/// Installs the window-only `tern.markdown.fence` registration.
pub(super) fn install(vm: &Vm, handlers: &Rc<RefCell<Handlers>>) -> mlua::Result<()> {
	let lua = vm.lua();
	let markdown = lua.create_table()?;
	let handlers = Rc::clone(handlers);
	markdown.set(
		"fence",
		lua.create_function(move |_, (language, function): (String, Function)| {
			if language.is_empty()
				|| language.len() > 128
				|| !language.split('/').all(|part| {
					part
						.as_bytes()
						.first()
						.is_some_and(u8::is_ascii_alphanumeric)
						&& part
							.bytes()
							.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
				}) {
				return Err(mlua::Error::runtime("tern.markdown.fence: invalid fence identifier"));
			}
			let mut handlers = handlers.borrow_mut();
			let renderers = &mut handlers.markdown;
			let at = renderers
				.iter()
				.position(|renderer| &*renderer.language == language);
			let hook = Rc::from(format!("markdown.fence:{language}"));
			let renderer = Renderer { language: Rc::from(language), hook, function };
			if let Some(at) = at {
				renderers[at] = renderer;
			} else if renderers.len() < 64 {
				renderers.push(renderer);
			} else {
				return Err(mlua::Error::runtime(
					"tern.markdown.fence: at most 64 identifiers per plugin",
				));
			}
			handlers.changed = true;
			Ok(())
		})?,
	)?;
	vm.api().set("markdown", markdown)
}

/// Advances one pending Markdown fence outside the editor's renderer.
pub(crate) fn render(app: &mut Tern) -> bool {
	let Some(job) = app
		.ui
		.state::<FenceRenderers>(app.ui.root())
		.and_then(FenceRenderers::take)
	else {
		return false;
	};
	with(app, true, |window, app| {
		for plugin in &window.registry.plugins {
			let callback = plugin
				.handlers
				.borrow()
				.markdown
				.iter()
				.find(|item| Rc::ptr_eq(&item.language, &job.language))
				.map(|item| (Rc::clone(&item.hook), item.function.clone()));
			let Some((hook, callback)) = callback else {
				continue;
			};
			let svg = plugin.vm.call(&hook, FORMATTER, |lua| {
				let payload = lua.create_string(&*job.source)?;
				let svg: Option<mlua::LuaString> = callback.call(payload)?;
				let Some(svg) = svg else { return Ok(None) };
				if svg.as_bytes().len() > 128 * 1024 {
					return Ok(None);
				}
				Ok(Some(Box::<str>::from(svg.to_str()?.as_ref())))
			});
			let svg = match svg {
				Ok(svg) => svg,
				Err(err) => {
					tracing::debug!(plugin = plugin.vm.id(), lang = %job.language, error = err.message, "Markdown fence renderer failed");
					None
				},
			};
			if let Some(renderers) = app.ui.state::<FenceRenderers>(app.ui.root()) {
				renderers.finish(&job, svg);
			}
			break;
		}
	});
	true
}
