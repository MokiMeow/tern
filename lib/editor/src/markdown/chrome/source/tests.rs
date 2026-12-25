//! Atom source popovers in a mounted editor: live edits, one undo step on
//! ⌘⏎, Esc restoring the original, opening on a click.

use stencil_markdown::edit::{Attrs, NodeType};
use stencil_ui::{InputEvent, Key, Modifiers};

use super::{changed, open_at};
use crate::markdown::tests::{App, app, frame};

const DOC: &str = "Euler:\n\n$$\nx^2\n$$\n\nAfter.\n";

/// The position before the document's math block.
fn math_pos(app: &mut App) -> usize {
	let doc = app.md().editor.state().doc.clone();
	let mut at = None;
	doc.descendants(&mut |n, pos, _, _| {
		if n.kind() == NodeType::MathBlock {
			at = Some(pos);
		}
		at.is_none()
	});
	at.expect("a math block")
}

/// The math block's TeX.
fn tex(app: &mut App, pos: usize) -> String {
	match app
		.md()
		.editor
		.state()
		.doc
		.node_at(pos)
		.expect("node")
		.attrs()
	{
		Attrs::Tex(t) => t.to_string(),
		a => panic!("not math: {a:?}"),
	}
}

/// Types `text` as the popover's whole source.
fn set_source(app: &mut App, text: &str) {
	let input = app.md().chrome.source.as_ref().expect("open").input;
	app.ui.set_input_value(input, text);
	changed(&mut app.ui, app.md.root());
}

/// Presses `key` with `mods`.
fn press(app: &mut App, key: Key, mods: Modifiers) {
	app.send(InputEvent::KeyDown { key, mods, repeat: false, physical: Default::default() });
	app.send(InputEvent::KeyUp { key, mods, physical: Default::default() });
}

/// Opens the math block's popover.
fn open_math(app: &mut App) -> usize {
	let pos = math_pos(app);
	assert!(app.with(|md, ui, _| open_at(md, ui, pos)));
	frame(app, 50.0);
	pos
}

#[test]
fn math_source_updates_the_atom_live_and_commits_one_edit() {
	let mut app = app(DOC);
	let pos = open_math(&mut app);
	let before = app.md().editor.view().node_dom(pos).expect("drawn");
	set_source(&mut app, "y");
	frame(&mut app, 2000.0);
	set_source(&mut app, "y^3");
	frame(&mut app, 4000.0);
	assert_eq!(tex(&mut app, pos), "y^3");
	assert_eq!(app.text(), "Euler:\n\n$$\ny^3\n$$\n\nAfter.\n");
	let after = app.md().editor.view().node_dom(pos).expect("drawn");
	assert_ne!(before, after, "the formula was typeset again");
	press(&mut app, Key::Enter, Modifiers { primary: true, ..Modifiers::default() });
	assert!(app.md().chrome.source.is_none(), "⌘⏎ closes it");
	assert_eq!(app.text(), "Euler:\n\n$$\ny^3\n$$\n\nAfter.\n");
	// One undo step takes both keystrokes back.
	app.with(|md, ui, doc| {
		let _ = md.history(ui, doc, false);
	});
	assert_eq!(app.text(), DOC);
}

#[test]
fn escape_restores_the_original() {
	let mut app = app(DOC);
	let pos = open_math(&mut app);
	set_source(&mut app, "\\frac{a}{b}");
	assert_eq!(tex(&mut app, pos), "\\frac{a}{b}");
	press(&mut app, Key::Escape, Modifiers::default());
	assert!(app.md().chrome.source.is_none());
	assert_eq!(app.text(), DOC);
	assert_eq!(tex(&mut app, pos), "x^2");
}

#[test]
fn bad_math_shows_its_error_inline() {
	let mut app = app(DOC);
	open_math(&mut app);
	set_source(&mut app, "\\frac{a");
	app.with(|md, ui, _| {
		let s = md.chrome.source.as_ref().expect("open");
		assert!(ui.has_class(s.pop, "bad"));
		assert!(!ui.text_content(s.error).is_empty());
	});
}

#[test]
fn host_fence_shows_and_copies_source_then_renders_the_edited_payload() {
	use std::rc::Rc;

	use stencil_markdown_view::{FenceRender, FenceRenderers};
	use stencil_ui::{Document as Ui, NodeId};

	const MARKDOWN: &str = "~~~~example.chart/v2 opts\n  12\n~~~~\n";
	fn find(ui: &Ui, node: NodeId, class: &str) -> Option<NodeId> {
		if ui.has_class(node, class) {
			return Some(node);
		}
		ui.children(node)
			.iter()
			.find_map(|&child| find(ui, child, class))
	}
	fn finish(app: &App, payload: &str, label: &str) -> Rc<FenceRender> {
		let registry = app.ui.state::<FenceRenderers>(app.ui.root()).unwrap();
		let request = registry
			.take()
			.expect("the visible fence requested a render");
		assert_eq!(&*request.source, payload);
		let svg = format!(
			r#"<svg viewBox="0 0 100 32" aria-label="{label}"><rect width="100" height="32"/></svg>"#
		);
		registry.finish(&request, Some(svg.into()));
		request
	}

	let mut app = app(MARKDOWN);
	app.with(|md, ui, _| md.set_editable(ui, false));
	FenceRenderers::publish(&mut app.ui, Rc::from([Rc::from("example.chart/v2")]));
	frame(&mut app, 16.0);
	let old = Rc::downgrade(&finish(&app, "  12", "Initial chart"));
	frame(&mut app, 32.0);
	let figure = find(&app.ui, app.host, "mfig").expect("read-only figure");
	let toggle = find(&app.ui, figure, "mfig-source").unwrap();
	app.ui.click(toggle);
	let payload = find(&app.ui, figure, "mfig-src").unwrap();
	assert_eq!(app.ui.text_content(payload), "  12");
	app.ui.click(find(&app.ui, figure, "mfig-copy").unwrap());
	assert_eq!(app.ui.copied(), Some(MARKDOWN.trim_end_matches('\n')));
	app.ui.click(toggle);
	assert!(!app.ui.has_class(figure, "source"));

	app.with(|md, ui, _| md.set_editable(ui, true));
	let body = find(&app.ui, figure, "mfig-body").unwrap();
	let r = app.ui.rect_now(body).raw();
	app.click(r.x + r.w / 2.0, r.y + r.h / 2.0);
	app.ui.run_callbacks();
	assert!(app.md().chrome.source.is_some(), "figure opens editable source");
	set_source(&mut app, "  85");
	frame(&mut app, 48.0);
	assert!(old.upgrade().is_none(), "replacing a block released its old render");
	finish(&app, "  85", "Edited chart");
	frame(&mut app, 64.0);
	let updated = find(&app.ui, app.host, "mfig-body").unwrap();
	assert_eq!(
		app.ui
			.attr(updated, "aria-label")
			.unwrap()
			.text()
			.as_deref(),
		Some("Edited chart")
	);
	press(&mut app, Key::Enter, Modifiers { primary: true, ..Modifiers::default() });
	assert_eq!(app.text(), "~~~~example.chart/v2 opts\n  85\n~~~~\n");

	FenceRenderers::publish(&mut app.ui, Rc::from([]));
	frame(&mut app, 80.0);
	assert!(find(&app.ui, app.host, "mfig").is_none());
	assert!(app.ui.text_content(app.host).contains("  85"));
}

#[test]
fn an_oversized_host_fence_is_not_passed_to_the_renderer() {
	use std::rc::Rc;

	use stencil_markdown_view::FenceRenderers;

	let payload = "0123456789abcdef\n".repeat(FenceRenderers::MAX_SOURCE / 17 + 1);
	let markdown = format!("```example.chart/v2\n{payload}```\n");
	let mut app = app(&markdown);
	FenceRenderers::publish(&mut app.ui, Rc::from([Rc::from("example.chart/v2")]));
	frame(&mut app, 16.0);
	let registry = app.ui.state::<FenceRenderers>(app.ui.root()).unwrap();
	assert!(registry.take().is_none(), "oversized input must not invoke a plugin");
	assert!(app.ui.text_content(app.host).contains("0123456789abcdef"));
}

#[test]
fn clicking_a_figure_opens_its_source_inside_the_pane() {
	let text = "Top.\n\n```mermaid\ngraph TD\n  A --> B\n```\n";
	let mut app = app(text);
	let pos = {
		let doc = app.md().editor.state().doc.clone();
		doc.child(0).node_size()
	};
	let r = app.with(|md, ui, _| {
		let dom = md.editor.view().node_dom(pos).expect("drawn");
		ui.rect_now(dom).raw()
	});
	app.click(r.x + r.w / 2.0, r.y + r.h / 2.0);
	// The popover opens once the press is done (a timer the host runs).
	app.ui.run_callbacks();
	frame(&mut app, 50.0);
	app.with(|md, ui, _| {
		let s = md.chrome.source.as_ref().expect("the click opened it");
		assert_eq!(ui.input_value(s.input), "graph TD\n  A --> B");
		let pop = ui.rect_now(s.pop).raw();
		let pane = crate::markdown::chrome::place::pane(ui, md.root);
		assert!(pop.y >= pane.y && pop.bottom() <= pane.bottom() + 0.5, "{pop:?} in {pane:?}");
	});
	// Editing the diagram rewrites its fence's text only.
	set_source(&mut app, "graph LR\n  A --> C");
	assert_eq!(app.text(), "Top.\n\n```mermaid\ngraph LR\n  A --> C\n```\n");
	press(&mut app, Key::Escape, Modifiers::default());
	assert_eq!(app.text(), text);
	assert!(app.md().editor.state().selection.empty());
}
