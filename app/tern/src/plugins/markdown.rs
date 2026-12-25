//! What the plugins' items in a Markdown file's context menu
//! (`tern.markdown.item`) are about, and when they show.
//!
//! The menu opens on some text, on one block or on several
//! ([`MarkdownAim`]). [`MarkdownSelection::of`] reads that against the
//! document's source, so the rendered and the source view describe the same
//! thing alike: exact source, byte offsets, block types and fence languages.
//! [`MarkdownWhen`] then says which items apply.

use std::ops::Range;

use serde::{Deserialize, Serialize};
use stencil_markdown::{
	BlockKind, SourceMap,
	edit::source::{FrontMatter, OPTIONS, front_matter},
	parse_mapped,
};

use super::PaneButton;

/// A plugin's item in a Markdown file's context menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkdownItem {
	/// Its plugin, id, label and icon.
	pub button: PaneButton,
	/// When it shows.
	pub when:   MarkdownWhen,
}

/// What a menu must be about for an item to show (`when`). An empty list
/// asks for nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MarkdownWhen {
	/// What is selected.
	pub selection: Vec<SelectionKind>,
	/// Every block's type is one of these.
	pub types:     Vec<BlockType>,
	/// Every block is a fence in one of these languages (any case).
	pub languages: Vec<String>,
	/// The view the menu opened in.
	pub mode:      Vec<MarkdownMode>,
	/// The document takes edits.
	pub editable:  bool,
}

impl MarkdownWhen {
	/// Whether an item with these requirements shows in a menu about `input`.
	pub fn admits(&self, input: &MarkdownInput) -> bool {
		let MarkdownSelection { kind, blocks, .. } = &input.selection;
		let speaks = |language: &str| {
			self
				.languages
				.iter()
				.any(|l| l.eq_ignore_ascii_case(language))
		};
		(self.selection.is_empty() || self.selection.contains(kind))
			&& (self.mode.is_empty() || self.mode.contains(&input.mode))
			&& !(self.editable && input.read_only)
			&& (self.types.is_empty()
				|| !blocks.is_empty() && blocks.iter().all(|b| self.types.contains(&b.kind)))
			&& (self.languages.is_empty()
				|| !blocks.is_empty()
					&& blocks
						.iter()
						.all(|b| b.language.as_deref().is_some_and(speaks)))
	}
}

/// What a Markdown menu is about, as an item's handler sees it
/// (`MarkdownSelection` in `tern.d.luau`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MarkdownInput {
	/// The file block; absent for a read-only preview.
	#[serde(skip)]
	pub pane:      Option<u64>,
	/// The file's host (its name).
	pub host:      String,
	/// The file's path, absolute on its host.
	pub path:      String,
	/// The text version the offsets count in.
	pub revision:  u64,
	/// The view the menu opened in.
	pub mode:      MarkdownMode,
	/// The document takes no edits.
	pub read_only: bool,
	/// What is selected.
	#[serde(flatten)]
	pub selection: MarkdownSelection,
}

/// The view a Markdown file shows in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkdownMode {
	/// The rendered document.
	Rendered,
	/// Its source.
	Source,
}

/// How much is selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectionKind {
	/// Text that is not whole blocks.
	Text,
	/// One whole block.
	Block,
	/// Several whole sibling blocks.
	Blocks,
}

/// A Markdown block's type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs, reason = "each names the `BlockKind` it stands for")]
pub enum BlockType {
	Heading,
	Paragraph,
	List,
	ListItem,
	Quote,
	Callout,
	Details,
	Tabs,
	Columns,
	Cards,
	Steps,
	Stats,
	Tree,
	Pane,
	Title,
	Code,
	Table,
	Math,
	Mermaid,
	Html,
	Rule,
	FrontMatter,
}

impl From<&BlockKind> for BlockType {
	fn from(kind: &BlockKind) -> Self {
		match kind {
			BlockKind::Heading { .. } => Self::Heading,
			BlockKind::Paragraph => Self::Paragraph,
			BlockKind::ListItem { .. } => Self::ListItem,
			BlockKind::Quote => Self::Quote,
			BlockKind::Callout => Self::Callout,
			BlockKind::Details => Self::Details,
			BlockKind::Tabs => Self::Tabs,
			BlockKind::Columns => Self::Columns,
			BlockKind::Cards => Self::Cards,
			BlockKind::Steps => Self::Steps,
			BlockKind::Stats => Self::Stats,
			BlockKind::Tree => Self::Tree,
			BlockKind::Pane => Self::Pane,
			BlockKind::Title => Self::Title,
			BlockKind::Code { .. } => Self::Code,
			BlockKind::Table { .. } => Self::Table,
			BlockKind::Math => Self::Math,
			BlockKind::Mermaid => Self::Mermaid,
			BlockKind::Html => Self::Html,
			BlockKind::Rule => Self::Rule,
			BlockKind::List { .. } => Self::List,
		}
	}
}

/// Where a Markdown menu opened, in offsets of the source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarkdownAim {
	/// On selected text.
	Text(Range<usize>),
	/// On nothing selected: the block there, a code, math or diagram block,
	/// else the innermost list item, else the top-level block.
	At(usize),
	/// On selected blocks: those under `depth` others, from the one holding
	/// `first` to the one holding `last`.
	Blocks {
		/// An offset in the first block.
		first: usize,
		/// An offset in the last.
		last:  usize,
		/// How many blocks hold them.
		depth: usize,
	},
}

/// The source a Markdown menu is about. Offsets are bytes from 0, the end
/// exclusive.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MarkdownSelection {
	/// How much is selected.
	pub kind:   SelectionKind,
	/// Where it starts.
	pub from:   usize,
	/// Where it ends.
	pub to:     usize,
	/// The source there.
	pub text:   String,
	/// The blocks it is or lies in, in order: siblings, as deep as one block
	/// holds the whole selection.
	pub blocks: Vec<MarkdownBlock>,
}

/// One block of a [`MarkdownSelection`], whole even where only some of its
/// text is selected.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MarkdownBlock {
	/// Its type.
	#[serde(rename = "type")]
	pub kind:     BlockType,
	/// Where it starts.
	pub from:     usize,
	/// Where it ends.
	pub to:       usize,
	/// Its source, fences and markers included.
	pub text:     String,
	/// A heading's level, 1 to 6.
	pub level:    Option<u8>,
	/// A fence's language: its info string's first word (`yaml` for front
	/// matter).
	pub language: Option<String>,
	/// What a code block or front matter holds, without its fences.
	pub code:     Option<String>,
}

impl MarkdownSelection {
	/// What a menu opened at `aim` in the Markdown `src` is about; `None`
	/// when that is no text and no block.
	pub fn of(src: &str, aim: &MarkdownAim) -> Option<Self> {
		let tree = Tree::parse(src);
		let blocks = match aim {
			MarkdownAim::Text(range) => {
				let (whole, blocks) = tree.selected(range.clone());
				if !whole {
					return (!range.is_empty()).then(|| Self {
						kind:   SelectionKind::Text,
						from:   range.start,
						to:     range.end,
						text:   src[range.clone()].to_owned(),
						blocks: blocks.iter().map(|&i| tree.block(i)).collect(),
					});
				}
				blocks
			},
			MarkdownAim::At(at) => tree.at(*at).into_iter().collect(),
			MarkdownAim::Blocks { first, last, depth } => tree.blocks(*first, *last, *depth),
		};
		let (first, last) = (*blocks.first()?, *blocks.last()?);
		let (from, to) = (tree.nodes[first].span.start, tree.nodes[last].span.end);
		Some(Self {
			kind: if blocks.len() == 1 {
				SelectionKind::Block
			} else {
				SelectionKind::Blocks
			},
			from,
			to,
			text: src[from..to].to_owned(),
			blocks: blocks.iter().map(|&i| tree.block(i)).collect(),
		})
	}
}

/// A document's blocks in pre-order.
struct Tree<'s> {
	src:   &'s str,
	/// The front matter, then the blocks after it.
	front: Option<FrontMatter>,
	/// The rest of the document's parse, offsets from [`Self::base`].
	map:   SourceMap,
	/// Where the document after the front matter starts.
	base:  usize,
	nodes: Vec<Node>,
}

/// A block's place in the source and the tree.
struct Node {
	span:   Range<usize>,
	/// The block holding it, by index.
	parent: Option<usize>,
}

impl<'s> Tree<'s> {
	fn parse(src: &'s str) -> Self {
		let front = front_matter(src);
		let base = front.as_ref().map_or(0, |f| f.rest);
		let (_, map) = parse_mapped(&src[base..], &OPTIONS, &Default::default());
		let mut nodes = Vec::with_capacity(map.blocks.len() + 1);
		nodes.extend(
			front
				.as_ref()
				.map(|f| Node { span: 0..f.end, parent: None }),
		);
		let skip = nodes.len();
		nodes.extend(map.blocks.iter().map(|b| Node {
			span:   base + b.span.start as usize..base + b.span.end as usize,
			parent: (b.parent != stencil_markdown::BlockSpan::ROOT).then(|| skip + b.parent as usize),
		}));
		Self { src, front, map, base, nodes }
	}

	/// The kind of block `i`; `None` for the front matter.
	fn kind(&self, i: usize) -> Option<&BlockKind> {
		let i = i.checked_sub(usize::from(self.front.is_some()))?;
		Some(&self.map.blocks[i].kind)
	}

	/// The blocks right under `parent` whose span `meets`.
	fn under(&self, parent: Option<usize>, meets: impl Fn(&Range<usize>) -> bool) -> Vec<usize> {
		self
			.nodes
			.iter()
			.enumerate()
			.filter(|(_, n)| n.parent == parent && meets(&n.span))
			.map(|(i, _)| i)
			.collect()
	}

	/// The block a menu on offset `at` acts on ([`MarkdownAim::At`]).
	fn at(&self, at: usize) -> Option<usize> {
		let holds = |span: &Range<usize>| span.start <= at && at <= span.end;
		let mut chain = Vec::new();
		while let Some(&i) = self.under(chain.last().copied(), holds).last() {
			chain.push(i);
		}
		let is = |test: fn(&BlockKind) -> bool| move |&&i: &&usize| self.kind(i).is_some_and(test);
		chain
			.last()
			.filter(is(|k| matches!(k, BlockKind::Code { .. } | BlockKind::Math | BlockKind::Mermaid)))
			.or_else(|| {
				chain
					.iter()
					.rev()
					.find(is(|k| matches!(k, BlockKind::ListItem { .. })))
			})
			.or_else(|| chain.first())
			.copied()
	}

	/// The sibling blocks from `first` to `last`, under `depth` others.
	fn blocks(&self, first: usize, last: usize, depth: usize) -> Vec<usize> {
		let mut parent = None;
		for _ in 0..depth {
			let Some(&holder) = self
				.under(parent, |s| s.start <= first && first <= s.end)
				.last()
				.filter(|&&i| self.nodes.iter().any(|n| n.parent == Some(i)))
			else {
				break;
			};
			parent = Some(holder);
		}
		self.under(parent, |s| s.start <= last && first <= s.end)
	}

	/// The blocks selected text `range` is or lies in, and whether it is
	/// exactly those blocks (but for blanks around them).
	fn selected(&self, range: Range<usize>) -> (bool, Vec<usize>) {
		let trimmed = trim(self.src, range);
		let meets = |s: &Range<usize>| s.start < trimmed.end && trimmed.start < s.end;
		let mut blocks = self.under(None, meets);
		loop {
			let (Some(&first), Some(&last)) = (blocks.first(), blocks.last()) else {
				return (false, blocks);
			};
			let span = |i: usize| self.nodes[i].span.clone();
			if trim(self.src, span(first).start..span(last).end) == trimmed {
				return (true, blocks);
			}
			if first != last {
				return (false, blocks);
			}
			// One block holds it all: its own blocks do when the selection
			// reaches none of its markers.
			let inner = self.under(Some(first), meets);
			match (inner.first(), inner.last()) {
				(Some(&a), Some(&b))
					if span(a).start <= trimmed.start && trimmed.end <= span(b).end =>
				{
					blocks = inner;
				},
				_ => return (false, blocks),
			}
		}
	}

	/// Block `i` as a handler sees it.
	fn block(&self, i: usize) -> MarkdownBlock {
		let Range { start: from, end: to } = self.nodes[i].span;
		let text = &self.src[from..to];
		let rest = &self.src[self.base..];
		let (kind, level, language, code) = match self.kind(i) {
			None => {
				let body = self
					.front
					.as_ref()
					.map(|f| self.src[f.body.clone()].to_owned());
				(BlockType::FrontMatter, None, Some("yaml"), body)
			},
			Some(kind) => {
				let level = match kind {
					BlockKind::Heading { level, .. } => Some(*level),
					_ => None,
				};
				let (info, code) = match kind {
					BlockKind::Code { info, .. } => {
						let runs = &self.map.blocks[i - usize::from(self.front.is_some())].runs;
						let code = self.map.runs[runs.start as usize..runs.end as usize]
							.iter()
							.map(|run| run.visible(rest))
							.collect();
						(&rest[info.start as usize..info.end as usize], Some(code))
					},
					BlockKind::Mermaid | BlockKind::Math if text.starts_with(['`', '~']) => (
						text
							.lines()
							.next()
							.unwrap_or_default()
							.trim_start_matches(['`', '~']),
						None,
					),
					_ => ("", None),
				};
				(kind.into(), level, info.split_whitespace().next(), code)
			},
		};
		MarkdownBlock {
			kind,
			from,
			to,
			text: text.to_owned(),
			level,
			language: language.map(str::to_owned),
			code,
		}
	}
}

/// `range` of `src` without the blanks around it.
fn trim(src: &str, range: Range<usize>) -> Range<usize> {
	let text = &src[range.clone()];
	let start = range.start + (text.len() - text.trim_start().len());
	start..start + text.trim().len()
}

#[cfg(test)]
mod tests {
	use super::*;

	const DOC: &str = "---\ntitle: x\n---\n# Trip\n\nSome *text* here.\n\n```map/v2 wide\nlat: \
	                   1\nlong: 2\n```\n\n- one\n- two\n\n  ```json\n  {}\n  ```\n\n> quoted\n";

	/// The range of `DOC` holding `part`.
	fn at(part: &str) -> Range<usize> {
		let from = DOC.find(part).expect(part);
		from..from + part.len()
	}

	fn of(aim: &MarkdownAim) -> MarkdownSelection {
		let sel = MarkdownSelection::of(DOC, aim).expect("something selected");
		assert_eq!(sel.text, DOC[sel.from..sel.to]);
		for b in &sel.blocks {
			assert_eq!(b.text, DOC[b.from..b.to]);
		}
		sel
	}

	fn types(sel: &MarkdownSelection) -> Vec<BlockType> {
		sel.blocks.iter().map(|b| b.kind).collect()
	}

	#[test]
	fn part_of_a_block_is_text_with_the_blocks_it_touches() {
		let sel = of(&MarkdownAim::Text(at("text* he")));
		assert_eq!((sel.kind, sel.text.as_str()), (SelectionKind::Text, "text* he"));
		assert_eq!(types(&sel), [BlockType::Paragraph]);
		assert_eq!(sel.blocks[0].text, "Some *text* here.");
		let sel = of(&MarkdownAim::Text(at("rip\n\nSome")));
		assert_eq!(sel.kind, SelectionKind::Text);
		assert_eq!(types(&sel), [BlockType::Heading, BlockType::Paragraph]);
		assert_eq!(sel.blocks[0].level, Some(1));
	}

	#[test]
	fn text_over_whole_blocks_is_those_blocks_without_the_blanks_around() {
		let sel = of(&MarkdownAim::Text(at("Some *text* here.\n\n")));
		assert_eq!((sel.kind, sel.text.as_str()), (SelectionKind::Block, "Some *text* here."));
		let sel = of(&MarkdownAim::Text(at("# Trip\n\nSome *text* here.\n")));
		assert_eq!(sel.kind, SelectionKind::Blocks);
		assert_eq!(sel.text, "# Trip\n\nSome *text* here.");
		let sel = of(&MarkdownAim::Text(0..DOC.len()));
		assert_eq!(types(&sel), [
			BlockType::FrontMatter,
			BlockType::Heading,
			BlockType::Paragraph,
			BlockType::Code,
			BlockType::List,
			BlockType::Quote,
		]);
	}

	#[test]
	fn a_point_is_its_fence_then_its_item_then_its_top_level_block() {
		let fence = of(&MarkdownAim::At(at("long").start));
		assert_eq!((fence.kind, types(&fence)), (SelectionKind::Block, vec![BlockType::Code]));
		assert_eq!(fence.blocks[0].language.as_deref(), Some("map/v2"));
		assert_eq!(fence.blocks[0].code.as_deref().map(str::trim_end), Some("lat: 1\nlong: 2"));
		let nested = of(&MarkdownAim::At(at("{}").start));
		assert_eq!(nested.blocks[0].language.as_deref(), Some("json"));
		assert_eq!(nested.blocks[0].code.as_deref().map(str::trim_end), Some("{}"));
		assert_eq!(of(&MarkdownAim::At(at("one").start)).text, "- one");
		assert_eq!(types(&of(&MarkdownAim::At(at("quoted").start))), [BlockType::Quote]);
		let front = of(&MarkdownAim::At(at("title").start));
		assert_eq!(front.blocks[0].code.as_deref(), Some("title: x"));
		let blank = at("\n\nSome").start + 1;
		assert_eq!(MarkdownSelection::of(DOC, &MarkdownAim::At(blank)), None);
		assert_eq!(MarkdownSelection::of("", &MarkdownAim::At(0)), None);
	}

	#[test]
	fn picked_blocks_are_siblings_at_their_depth() {
		let (one, two) = (at("one").start, at("two").start);
		let items = of(&MarkdownAim::Blocks { first: one, last: two, depth: 1 });
		assert_eq!(types(&items), [BlockType::ListItem; 2]);
		let list = of(&MarkdownAim::Blocks { first: one, last: one, depth: 0 });
		assert_eq!((list.kind, types(&list)), (SelectionKind::Block, vec![BlockType::List]));
	}

	#[test]
	fn an_item_shows_only_when_every_requirement_holds() {
		let input = |aim: &MarkdownAim, read_only| MarkdownInput {
			pane: Some(1),
			host: String::new(),
			path: String::new(),
			revision: 0,
			mode: MarkdownMode::Rendered,
			read_only,
			selection: of(aim),
		};
		let fence = input(&MarkdownAim::At(at("long").start), true);
		let mixed = input(&MarkdownAim::Text(at("here.\n\n```map/v2 wide\nlat")), false);
		let when = |json: &str| serde_json::from_str::<MarkdownWhen>(json).expect(json);
		for (json, on_fence, on_mixed) in [
			("{}", true, true),
			(r#"{"selection":["block","blocks"]}"#, true, false),
			(r#"{"selection":["text"]}"#, false, true),
			(r#"{"types":["code"]}"#, true, false),
			(r#"{"types":["code","paragraph"]}"#, true, true),
			(r#"{"languages":["MAP/v2"]}"#, true, false),
			(r#"{"languages":["map"]}"#, false, false),
			(r#"{"mode":["source"]}"#, false, false),
			(r#"{"editable":true}"#, false, true),
			(r#"{"types":["code"],"editable":true}"#, false, false),
		] {
			assert_eq!(when(json).admits(&fence), on_fence, "{json} on a read-only fence");
			assert_eq!(when(json).admits(&mixed), on_mixed, "{json} on text over two blocks");
		}
		for typo in [r#"{"types":["fence"]}"#, r#"{"language":["json"]}"#] {
			assert!(serde_json::from_str::<MarkdownWhen>(typo).is_err(), "{typo}");
		}
	}
}
