//! Context-collecting Intermediate Representation (IR) and compiler that
//! translates a live NSH component tree into an [`activitykit::Layout`],
//! deduplicated `styles` table, and lifted `values` map.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use activitykit::contract::{
    Fallback as AkFallback, LayoutRegions, LayoutSnapshot as AkLayoutSnapshot,
    LayoutStartInput as AkLayoutStartInput, Validate as _,
};
use activitykit::layout::{
    Accessibility, Alignment, Bound, ContentMode, Element, ExpandedRegion, HorizontalAlignment,
    ImageSource, IndicatorKind, Island, IslandExpanded, IslandMargins, Node, Padding, Style,
    SymbolRendering, Transition, VerticalAlignment, button, custom, divider, gauge, hstack, image,
    link, path, progress, spacer, symbol, text, timer, toggle, vstack, zstack,
};
use activitykit::{Value, Values};
use nsh_core::prelude::*;

use super::style::{StyleOverrides, parse_bindable_color, translate_style};
use super::types::{
    LiveAlignment, LiveContentMode, LiveHorizontalAlignment, LiveIndicatorKind,
    LiveSymbolRendering, LiveTransition, LiveVerticalAlignment,
};

/// Monotonic node identifier within an [`ActivityScene`].
pub type IrNodeId = u64;

/// Which region slot of a Live Activity a subtree belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RegionSlot {
    LockScreen,
    CompactLeading,
    CompactTrailing,
    Minimal,
    ExpandedLeading,
    ExpandedTrailing,
    ExpandedCenter,
    ExpandedBottom,
    Small,
}

/// Parent attachment target provided via NSH `provide_context` to child
/// Live Activity components.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerTarget {
    Region(RegionSlot),
    Node(IrNodeId),
}

/// Island-level layout options (margins, region priorities, belowIfTooWide).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct IslandConfig {
    pub margins: Option<IslandMargins>,
    pub priorities: Vec<(ExpandedRegion, f64)>,
    pub below_if_too_wide: Vec<ExpandedRegion>,
}

/// Shared accessibility, conditional visibility, privacy, and styling fields on every IR node.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct IrCommon {
    pub class: Option<String>,
    pub style_overrides: StyleOverrides,
    /// Dynamic boolean condition (`when={cond()}`): lifted into a bound bool value + `Node::when`.
    pub when: Option<bool>,
    /// Dynamic negated condition (`unless={cond()}`): lifted into a bound bool value + `Node::unless`.
    pub unless: Option<bool>,
    /// Render only while stale (`Some(true)`) or only while fresh (`Some(false)`).
    pub if_stale: Option<bool>,
    /// Render only in StandBy fullscreen (`Some(true)`) or only outside (`Some(false)`).
    pub if_fullscreen: Option<bool>,
    /// Transition when `when`/`unless` toggles visibility.
    pub transition: Option<LiveTransition>,
    /// Privacy redaction flag.
    pub sensitive: bool,
    /// Accessibility label text.
    pub accessibility_label: Option<String>,
    /// Accessibility value text.
    pub accessibility_value: Option<String>,
    /// Accessibility hint text.
    pub accessibility_hint: Option<String>,
    /// Hides the node and its subtree from assistive technologies.
    pub accessibility_hidden: bool,
}

/// Element-specific IR payload.
#[derive(Debug, Clone, PartialEq)]
pub enum IrKind {
    Row {
        spacing: Option<f64>,
        alignment: Option<LiveVerticalAlignment>,
    },
    Col {
        spacing: Option<f64>,
        alignment: Option<LiveHorizontalAlignment>,
    },
    ZStack {
        alignment: Option<LiveAlignment>,
    },
    Spacer {
        min_length: Option<f64>,
    },
    Divider,
    Text {
        value: String,
        /// When `true` (default), lift `value` into `snapshot.values` so updates use `update_layout`.
        dynamic: bool,
    },
    Symbol {
        name: String,
        rendering: Option<LiveSymbolRendering>,
        variable_value: Option<f64>,
    },
    Image {
        asset: Option<String>,
        file: Option<String>,
        resizable: bool,
        content_mode: Option<LiveContentMode>,
    },
    Path {
        d: String,
        width: f64,
        height: f64,
        stroke: Option<f64>,
    },
    Progress {
        value: f64,
        kind: LiveIndicatorKind,
    },
    Gauge {
        value: f64,
        min: f64,
        max: f64,
        kind: LiveIndicatorKind,
    },
    Timer {
        start: u64,
        end: u64,
        counts_down: bool,
    },
    Button {
        action_id: String,
    },
    Toggle {
        action_id: String,
        checked: bool,
    },
    Link {
        url: String,
    },
    Custom {
        name: String,
        props: BTreeMap<String, Value>,
    },
}

/// One collected node inside an [`ActivityScene`].
#[derive(Debug, Clone)]
pub struct IrNode {
    pub id: IrNodeId,
    pub parent: ContainerTarget,
    pub kind: IrKind,
    pub common: IrCommon,
    pub children: Vec<IrNodeId>,
}

/// Action callback registered by a `Button` (`onPress`) or `Toggle` (`onChange`).
pub type ActionCallback = Rc<dyn Fn(Option<bool>)>;

#[derive(Default)]
struct SceneInner {
    next_id: IrNodeId,
    next_action_handle: u64,
    regions: HashMap<RegionSlot, Vec<IrNodeId>>,
    nodes: HashMap<IrNodeId, IrNode>,
    actions: HashMap<String, Vec<(u64, ActionCallback)>>,
    island_config: IslandConfig,
    background: Option<String>,
    keyline: Option<String>,
    url: Option<String>,
}

/// Reactive scene collector shared via `provide_context` inside one Live Activity.
pub struct ActivityScene {
    inner: RefCell<SceneInner>,
    /// Cleared automatically when the owning Live Activity's reactive owner disposes,
    /// so late JS child cleanups never write to a disposed `Signal`.
    alive: Cell<bool>,
    /// Monotonic revision bumped whenever nodes, props, or regions change.
    pub version: Signal<u64>,
}

impl ActivityScene {
    pub fn new() -> Rc<Self> {
        let scene = Rc::new(Self {
            inner: RefCell::new(SceneInner::default()),
            alive: Cell::new(true),
            version: signal(0),
        });
        let scene_drop = scene.clone();
        cleanup(move || {
            scene_drop.alive.set(false);
        });
        scene
    }

    pub fn mark_dirty(&self) {
        if self.alive.get() {
            self.version.update(|v| *v = v.wrapping_add(1));
        }
    }

    pub fn set_root_options(
        &self,
        background: Option<String>,
        keyline: Option<String>,
        url: Option<String>,
    ) {
        let mut inner = self.inner.borrow_mut();
        if inner.background != background || inner.keyline != keyline || inner.url != url {
            inner.background = background;
            inner.keyline = keyline;
            inner.url = url;
            drop(inner);
            self.mark_dirty();
        }
    }

    pub fn set_island_config(&self, config: IslandConfig) {
        let mut inner = self.inner.borrow_mut();
        if inner.island_config != config {
            inner.island_config = config;
            drop(inner);
            self.mark_dirty();
        }
    }

    pub fn insert_node(&self, parent: ContainerTarget, kind: IrKind, common: IrCommon) -> IrNodeId {
        let mut inner = self.inner.borrow_mut();
        inner.next_id += 1;
        let id = inner.next_id;
        inner.nodes.insert(
            id,
            IrNode {
                id,
                parent,
                kind,
                common,
                children: Vec::new(),
            },
        );
        match parent {
            ContainerTarget::Region(slot) => {
                inner.regions.entry(slot).or_default().push(id);
            }
            ContainerTarget::Node(parent_id) => {
                if let Some(p) = inner.nodes.get_mut(&parent_id) {
                    p.children.push(id);
                }
            }
        }
        drop(inner);
        self.mark_dirty();
        id
    }

    pub fn update_node(&self, id: IrNodeId, kind: IrKind, common: IrCommon) {
        let mut inner = self.inner.borrow_mut();
        let changed = if let Some(node) = inner.nodes.get_mut(&id) {
            if node.kind != kind || node.common != common {
                node.kind = kind;
                node.common = common;
                true
            } else {
                false
            }
        } else {
            false
        };
        drop(inner);
        if changed {
            self.mark_dirty();
        }
    }

    pub fn remove_node(&self, id: IrNodeId) {
        let mut inner = self.inner.borrow_mut();
        let Some(removed) = inner.nodes.remove(&id) else {
            return;
        };
        match removed.parent {
            ContainerTarget::Region(slot) => {
                if let Some(list) = inner.regions.get_mut(&slot) {
                    list.retain(|&cid| cid != id);
                }
            }
            ContainerTarget::Node(parent_id) => {
                if let Some(p) = inner.nodes.get_mut(&parent_id) {
                    p.children.retain(|&cid| cid != id);
                }
            }
        }
        drop(inner);
        self.mark_dirty();
    }

    pub fn register_action(&self, action_id: String, cb: ActionCallback) -> u64 {
        if action_id.is_empty() {
            return 0;
        }
        let mut inner = self.inner.borrow_mut();
        inner.next_action_handle += 1;
        let handle = inner.next_action_handle;
        inner
            .actions
            .entry(action_id)
            .or_default()
            .push((handle, cb));
        handle
    }

    pub fn unregister_action(&self, action_id: &str, handle: u64) {
        if handle == 0 {
            return;
        }
        let mut inner = self.inner.borrow_mut();
        if let Some(list) = inner.actions.get_mut(action_id) {
            list.retain(|(h, _)| *h != handle);
            if list.is_empty() {
                inner.actions.remove(action_id);
            }
        }
    }

    pub fn dispatch_action(&self, action_id: &str, on: Option<bool>) -> bool {
        let cb = self
            .inner
            .borrow()
            .actions
            .get(action_id)
            .and_then(|list| list.first())
            .map(|(_, cb)| cb.clone());
        if let Some(cb) = cb {
            cb(on);
            true
        } else {
            false
        }
    }

    pub fn has_lock_screen(&self) -> bool {
        self.inner
            .borrow()
            .regions
            .get(&RegionSlot::LockScreen)
            .is_some_and(|ids| !ids.is_empty())
    }
}

/// Context handle provided to every child component inside a Live Activity.
#[derive(Clone)]
pub struct ActivitySceneHandle(pub Rc<ActivityScene>);

/// Structural fingerprint used to decide between `update_layout` (values only)
/// and `replace_layout` (structure or value schema changed).
#[derive(Debug, Clone, PartialEq)]
pub struct StructuralKey {
    pub layout: LayoutRegions,
    pub styles: BTreeMap<String, Style>,
    pub value_kinds: BTreeMap<String, u8>,
}

fn value_kind_tag(v: &Value) -> u8 {
    match v {
        Value::Text(_) => 1,
        Value::Number(_) => 2,
        Value::Bool(_) => 3,
        _ => 0,
    }
}

/// Output of compiling an [`ActivityScene`] into validated `activitykit` contract types.
#[derive(Debug, Clone)]
pub struct CompiledActivity {
    pub layout: LayoutRegions,
    pub styles: BTreeMap<String, Style>,
    pub values: BTreeMap<String, Value>,
    pub structure: StructuralKey,
    pub warnings: Vec<String>,
}

/// Compilation error with a clear diagnostic message before hitting native backends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileError {
    pub code: &'static str,
    pub message: String,
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

struct Compiler<'a> {
    inner: &'a SceneInner,
    styles: Vec<(String, Style)>,
    values: BTreeMap<String, Value>,
    warnings: Vec<String>,
}

impl<'a> Compiler<'a> {
    fn new(inner: &'a SceneInner) -> Self {
        Self {
            inner,
            styles: Vec::new(),
            values: BTreeMap::new(),
            warnings: Vec::new(),
        }
    }

    /// Deduplicates identical styles into tokens `s0`, `s1`, ... (max 24 in ActivityKit).
    fn intern_style(&mut self, style: Style) -> Result<String, CompileError> {
        for (token, existing) in &self.styles {
            if *existing == style {
                return Ok(token.clone());
            }
        }
        if self.styles.len() >= 24 {
            return Err(CompileError {
                code: "STYLE_LIMIT",
                message: "Live Activity exceeds ActivityKit's limit of 24 distinct styles."
                    .to_owned(),
            });
        }
        let token = format!("s{}", self.styles.len());
        self.styles.push((token.clone(), style));
        Ok(token)
    }

    fn bind_value(&mut self, key: String, value: Value) -> Result<String, CompileError> {
        if !self.values.contains_key(&key) && self.values.len() >= 32 {
            return Err(CompileError {
                code: "VALUE_LIMIT",
                message: "Live Activity exceeds ActivityKit's limit of 32 bound values.".to_owned(),
            });
        }
        self.values.insert(key.clone(), value);
        Ok(key)
    }

    fn compile_region(&mut self, slot: RegionSlot) -> Result<Option<Node>, CompileError> {
        let Some(ids) = self.inner.regions.get(&slot) else {
            return Ok(None);
        };
        if ids.is_empty() {
            return Ok(None);
        }
        let mut compiled = Vec::with_capacity(ids.len());
        for &id in ids {
            if let Some(node) = self.compile_node(id)? {
                compiled.push(node);
            }
        }
        if compiled.is_empty() {
            Ok(None)
        } else if compiled.len() == 1 {
            Ok(compiled.pop())
        } else {
            Ok(Some(vstack(compiled)))
        }
    }

    fn compile_children(&mut self, ids: &[IrNodeId]) -> Result<Vec<Node>, CompileError> {
        let mut out = Vec::with_capacity(ids.len());
        for &cid in ids {
            if let Some(child) = self.compile_node(cid)? {
                out.push(child);
            }
        }
        Ok(out)
    }

    fn compile_single_child(
        &mut self,
        owner_name: &str,
        ids: &[IrNodeId],
    ) -> Result<Node, CompileError> {
        let mut kids = self.compile_children(ids)?;
        if kids.is_empty() {
            return Err(CompileError {
                code: "EMPTY_CHILD",
                message: format!("{owner_name} requires a child node (e.g. <Text /> or <Row />)."),
            });
        }
        if kids.len() == 1 {
            Ok(kids.remove(0))
        } else {
            Ok(hstack(kids))
        }
    }

    fn compile_node(&mut self, id: IrNodeId) -> Result<Option<Node>, CompileError> {
        let Some(ir) = self.inner.nodes.get(&id) else {
            return Ok(None);
        };
        let translated = translate_style(ir.common.class.as_deref(), &ir.common.style_overrides);
        self.warnings.extend(translated.warnings);

        let mut node = match &ir.kind {
            IrKind::Row { spacing, alignment } => {
                let kids = self.compile_children(&ir.children)?;
                if kids.is_empty() {
                    return Ok(None);
                }
                let mut n = hstack(kids);
                if let Some(sp) = spacing.or(translated.stack.spacing) {
                    n = n.spacing(sp.clamp(0.0, 64.0));
                }
                if let Some(al) = alignment
                    .map(VerticalAlignment::from)
                    .or(translated.stack.vertical_alignment)
                {
                    n = n.alignment(al);
                }
                n
            }
            IrKind::Col { spacing, alignment } => {
                let kids = self.compile_children(&ir.children)?;
                if kids.is_empty() {
                    return Ok(None);
                }
                let mut n = vstack(kids);
                if let Some(sp) = spacing.or(translated.stack.spacing) {
                    n = n.spacing(sp.clamp(0.0, 64.0));
                }
                if let Some(al) = alignment
                    .map(HorizontalAlignment::from)
                    .or(translated.stack.horizontal_alignment)
                {
                    n = n.alignment(al);
                }
                n
            }
            IrKind::ZStack { alignment } => {
                let kids = self.compile_children(&ir.children)?;
                if kids.is_empty() {
                    return Ok(None);
                }
                let mut n = zstack(kids);
                if let Some(al) = alignment
                    .map(Alignment::from)
                    .or(translated.stack.z_alignment)
                {
                    n = n.alignment(al);
                }
                n
            }
            IrKind::Spacer { min_length } => {
                let mut n = spacer();
                if let Some(ml) = *min_length {
                    n = n.min_length(ml.clamp(0.0, 256.0));
                }
                n
            }
            IrKind::Divider => divider(),
            IrKind::Text { value, dynamic } => {
                if *dynamic {
                    let key = self.bind_value(format!("t{id}"), Value::from(value.as_str()))?;
                    text(Bound::key(key))
                } else {
                    text(value.as_str())
                }
            }
            IrKind::Symbol {
                name,
                rendering,
                variable_value,
            } => {
                let mut n = symbol(name.as_str());
                if let Some(r) = *rendering {
                    n = n.rendering(SymbolRendering::from(r));
                }
                if let Some(vv) = *variable_value {
                    let key =
                        self.bind_value(format!("sv{id}"), Value::from(vv.clamp(0.0, 1.0)))?;
                    n = n.variable(key);
                }
                n
            }
            IrKind::Image {
                asset,
                file,
                resizable,
                content_mode,
            } => {
                let src = match (asset.as_deref(), file.as_deref()) {
                    (Some(a), None) if !a.is_empty() => ImageSource::asset(a),
                    (None, Some(f)) if !f.is_empty() => ImageSource::file(f),
                    _ => {
                        return Err(CompileError {
                            code: "INVALID_IMAGE",
                            message: "Live Activity <Image /> requires either `asset` or `file`."
                                .to_owned(),
                        });
                    }
                };
                let mut n = image(src);
                if *resizable {
                    n = n.resizable();
                }
                if let Some(mode) = *content_mode {
                    n = n.content_mode(ContentMode::from(mode));
                }
                n
            }
            IrKind::Path {
                d,
                width,
                height,
                stroke,
            } => {
                let mut n = path(
                    d.as_str(),
                    [width.clamp(1.0, 1024.0), height.clamp(1.0, 1024.0)],
                );
                if let Some(sw) = *stroke {
                    n = n.stroke(sw.clamp(0.5, 16.0));
                }
                n
            }
            IrKind::Progress { value, kind } => {
                let key = self.bind_value(format!("p{id}"), Value::from(value.clamp(0.0, 1.0)))?;
                let mut n = progress(key);
                if *kind != LiveIndicatorKind::Linear {
                    n = n.kind(IndicatorKind::from(*kind));
                }
                n
            }
            IrKind::Gauge {
                value,
                min,
                max,
                kind,
            } => {
                let key = self.bind_value(format!("g{id}"), Value::from(*value))?;
                let mut n = gauge(key);
                if (*min - 0.0).abs() > f64::EPSILON || (*max - 1.0).abs() > f64::EPSILON {
                    let hi = if *max > *min { *max } else { *min + 1.0 };
                    n = n.range(*min, hi);
                }
                if *kind != LiveIndicatorKind::Linear {
                    n = n.kind(IndicatorKind::from(*kind));
                }
                n
            }
            IrKind::Timer {
                start,
                end,
                counts_down,
            } => {
                let start_key = self.bind_value(format!("ts{id}"), Value::from(*start))?;
                let end_val = if *end > *start { *end } else { *start + 1000 };
                let end_key = self.bind_value(format!("te{id}"), Value::from(end_val))?;
                let mut n = timer(start_key, end_key);
                if !*counts_down {
                    n = n.counts_up();
                }
                n
            }
            IrKind::Button { action_id } => {
                let child = self.compile_single_child("<Button>", &ir.children)?;
                button(action_id.as_str(), child)
            }
            IrKind::Toggle { action_id, checked } => {
                let child = self.compile_single_child("<Toggle>", &ir.children)?;
                let key = self.bind_value(format!("tg{id}"), Value::from(*checked))?;
                toggle(action_id.as_str(), key, child)
            }
            IrKind::Link { url } => {
                let child = self.compile_single_child("<Link>", &ir.children)?;
                link(url.as_str(), child)
            }
            IrKind::Custom { name, props } => {
                let mut n = custom(name.as_str());
                for (k, v) in props {
                    n = n.prop(k.as_str(), v.clone());
                }
                n
            }
        };

        if let Some(style) = translated.style {
            let token = self.intern_style(style)?;
            node = node.style(token);
        }

        if let Some(cond) = ir.common.when {
            let key = self.bind_value(format!("w{id}"), Value::from(cond))?;
            node = node.when(key);
        } else if let Some(cond) = ir.common.unless {
            let key = self.bind_value(format!("u{id}"), Value::from(cond))?;
            node = node.unless(key);
        }

        if let Some(stale) = ir.common.if_stale {
            node = if stale {
                node.when_stale()
            } else {
                node.unless_stale()
            };
        }

        if let Some(fs) = ir.common.if_fullscreen {
            node = if fs {
                node.when_fullscreen()
            } else {
                node.unless_fullscreen()
            };
        }

        if let Some(tr) = ir.common.transition {
            node = node.transition(Transition::from(tr));
        }

        if ir.common.sensitive {
            node = node.sensitive();
        }

        if ir.common.accessibility_hidden {
            node = node.accessibility(Accessibility::new().hidden());
        } else if ir.common.accessibility_label.is_some()
            || ir.common.accessibility_value.is_some()
            || ir.common.accessibility_hint.is_some()
        {
            let mut acc = Accessibility::new();
            if let Some(ref l) = ir.common.accessibility_label
                && !l.is_empty()
            {
                acc = acc.label(l.as_str());
            }
            if let Some(ref v) = ir.common.accessibility_value
                && !v.is_empty()
            {
                acc = acc.value(v.as_str());
            }
            if let Some(ref h) = ir.common.accessibility_hint
                && !h.is_empty()
            {
                acc = acc.hint(h.as_str());
            }
            node = node.accessibility(acc);
        }

        Ok(Some(node))
    }
}

/// Compiles an [`ActivityScene`] into validated `activitykit` contract types.
pub fn compile_scene(
    activity_key: &str,
    scene: &ActivityScene,
) -> Result<CompiledActivity, CompileError> {
    let inner = scene.inner.borrow();
    let mut compiler = Compiler::new(&inner);

    let lock_screen = compiler
        .compile_region(RegionSlot::LockScreen)?
        .ok_or_else(|| CompileError {
            code: "MISSING_LOCK_SCREEN",
            message: "Live Activity requires a non-empty <LockScreen> region.".to_owned(),
        })?;

    let compact_leading = compiler.compile_region(RegionSlot::CompactLeading)?;
    let compact_trailing = compiler.compile_region(RegionSlot::CompactTrailing)?;
    let minimal = compiler.compile_region(RegionSlot::Minimal)?;
    let exp_leading = compiler.compile_region(RegionSlot::ExpandedLeading)?;
    let exp_trailing = compiler.compile_region(RegionSlot::ExpandedTrailing)?;
    let exp_center = compiler.compile_region(RegionSlot::ExpandedCenter)?;
    let exp_bottom = compiler.compile_region(RegionSlot::ExpandedBottom)?;
    let small = compiler.compile_region(RegionSlot::Small)?;

    let has_expanded = exp_leading.is_some()
        || exp_trailing.is_some()
        || exp_center.is_some()
        || exp_bottom.is_some();

    let expanded = if has_expanded {
        let mut exp = IslandExpanded::new();
        if let Some(n) = exp_leading {
            exp = exp.leading(n);
        }
        if let Some(n) = exp_trailing {
            exp = exp.trailing(n);
        }
        if let Some(n) = exp_center {
            exp = exp.center(n);
        }
        if let Some(n) = exp_bottom {
            exp = exp.bottom(n);
        }
        for &(region, prio) in &inner.island_config.priorities {
            let present = match region {
                ExpandedRegion::Leading => exp.leading.is_some(),
                ExpandedRegion::Trailing => exp.trailing.is_some(),
                ExpandedRegion::Center => exp.center.is_some(),
                ExpandedRegion::Bottom => exp.bottom.is_some(),
                _ => false,
            };
            if present {
                exp = exp.priority(region, prio.clamp(0.0, 100.0));
            }
        }
        for &region in &inner.island_config.below_if_too_wide {
            let present = match region {
                ExpandedRegion::Leading => exp.leading.is_some(),
                ExpandedRegion::Trailing => exp.trailing.is_some(),
                _ => false,
            };
            if present {
                exp = exp.below_if_too_wide(region);
            }
        }
        Some(exp)
    } else {
        None
    };

    let has_island = expanded.is_some()
        || compact_leading.is_some()
        || compact_trailing.is_some()
        || minimal.is_some();

    let island = if has_island {
        let mut isl = Island::new();
        if let Some(exp) = expanded {
            isl = isl.expanded(exp);
        }
        if let Some(n) = compact_leading {
            isl = isl.compact_leading(n);
        }
        if let Some(n) = compact_trailing {
            isl = isl.compact_trailing(n);
        }
        if let Some(n) = minimal {
            isl = isl.minimal(n);
        }
        if let Some(margins) = inner.island_config.margins.clone() {
            isl = isl.margins(margins);
        }
        Some(isl)
    } else {
        None
    };

    let mut kit_layout = activitykit::Layout::new(lock_screen);
    if let Some(isl) = island {
        kit_layout = kit_layout.island(isl);
    }
    if let Some(bg) = parse_bindable_color(inner.background.as_deref()) {
        kit_layout = kit_layout.background(bg);
    }
    if let Some(kl) = parse_bindable_color(inner.keyline.as_deref()) {
        kit_layout = kit_layout.keyline(kl);
    }
    if let Some(ref u) = inner.url
        && !u.trim().is_empty()
    {
        kit_layout = kit_layout.url(u.trim());
    }
    if let Some(sm) = small {
        kit_layout = kit_layout.small(sm);
    }

    let styles: BTreeMap<String, Style> = compiler.styles.into_iter().collect();
    for (k, v) in &styles {
        kit_layout = kit_layout.style(k.clone(), v.clone());
    }

    // Build `LayoutRegions` via JSON round-trip? No—construct `LayoutRegions` directly via
    // `activitykit::contract::LayoutStartInput` serialization or direct fields (`#[non_exhaustive]`).
    // Actually `activitykit::contract::LayoutStartInput::from_layout` isn't public, so let's build
    // `LayoutRegions` via `serde_json` or `activitykit::Layout`! Let's inspect: `LayoutRegions` is
    // `#[non_exhaustive]`, wait: let's deserialize cleanly or check if `Layout` has `into_wire`?
    // `into_wire` is `pub(crate)`, while `LayoutStartInput` in `liveactivity` takes `LayoutRegions`.
    // Constructing `LayoutRegions` via `serde_json::from_value` from our validated parts is 100% safe
    // and guarantees exact wire schema compatibility with `activitykit`!
    let mut regions_map = serde_json::Map::new();
    regions_map.insert(
        "lockScreen".to_owned(),
        serde_json::to_value(&kit_layout.lock_screen).map_err(|e| CompileError {
            code: "ENCODE_ERROR",
            message: e.to_string(),
        })?,
    );
    if let Some(ref isl) = kit_layout.island {
        regions_map.insert(
            "island".to_owned(),
            serde_json::to_value(isl).map_err(|e| CompileError {
                code: "ENCODE_ERROR",
                message: e.to_string(),
            })?,
        );
    }
    if let Some(ref bg) = kit_layout.background {
        regions_map.insert(
            "background".to_owned(),
            serde_json::to_value(bg).map_err(|e| CompileError {
                code: "ENCODE_ERROR",
                message: e.to_string(),
            })?,
        );
    }
    if let Some(ref kl) = kit_layout.keyline {
        regions_map.insert(
            "keyline".to_owned(),
            serde_json::to_value(kl).map_err(|e| CompileError {
                code: "ENCODE_ERROR",
                message: e.to_string(),
            })?,
        );
    }
    if let Some(ref u) = kit_layout.url {
        regions_map.insert(
            "url".to_owned(),
            serde_json::to_value(u).map_err(|e| CompileError {
                code: "ENCODE_ERROR",
                message: e.to_string(),
            })?,
        );
    }
    if let Some(ref sm) = kit_layout.small {
        regions_map.insert(
            "small".to_owned(),
            serde_json::to_value(sm).map_err(|e| CompileError {
                code: "ENCODE_ERROR",
                message: e.to_string(),
            })?,
        );
    }
    let layout_regions: LayoutRegions =
        serde_json::from_value(serde_json::Value::Object(regions_map)).map_err(|e| {
            CompileError {
                code: "ENCODE_ERROR",
                message: format!("failed to build LayoutRegions: {e}"),
            }
        })?;

    // Validate against activitykit's own strict contract validator before touching any backend!
    let mut start_map = serde_json::Map::new();
    start_map.insert(
        "activityKey".to_owned(),
        serde_json::Value::String(activity_key.to_owned()),
    );
    start_map.insert("schemaVersion".to_owned(), serde_json::json!(2));
    start_map.insert(
        "fallback".to_owned(),
        serde_json::to_value(AkFallback::Notification)
            .unwrap_or_else(|_| serde_json::json!("notification")),
    );
    start_map.insert(
        "layout".to_owned(),
        serde_json::to_value(&layout_regions).map_err(|e| CompileError {
            code: "ENCODE_ERROR",
            message: e.to_string(),
        })?,
    );
    if !styles.is_empty() {
        start_map.insert(
            "styles".to_owned(),
            serde_json::to_value(&styles).map_err(|e| CompileError {
                code: "ENCODE_ERROR",
                message: e.to_string(),
            })?,
        );
    }
    start_map.insert(
        "snapshot".to_owned(),
        serde_json::json!({
            "revision": 0,
            "values": Values::from(compiler.values.clone()),
        }),
    );

    let ak_input: AkLayoutStartInput = serde_json::from_value(serde_json::Value::Object(start_map))
        .map_err(|e| CompileError {
            code: "INVALID_INPUT",
            message: format!("Live Activity contract error: {e}"),
        })?;
    ak_input.validate().map_err(|e| CompileError {
        code: "INVALID_INPUT",
        message: format!("Live Activity failed ActivityKit contract validation: {e}"),
    })?;

    let _ = AkLayoutSnapshot::validate;
    let value_kinds = compiler
        .values
        .iter()
        .map(|(k, v)| (k.clone(), value_kind_tag(v)))
        .collect();
    let structure = StructuralKey {
        layout: layout_regions.clone(),
        styles: styles.clone(),
        value_kinds,
    };

    Ok(CompiledActivity {
        layout: layout_regions,
        styles,
        values: compiler.values,
        structure,
        warnings: compiler.warnings,
    })
}

/// Helper to parse a uniform or 4-edge margin list into `Padding`.
pub fn padding_from_edges(all: Option<f64>, edges: Option<[f64; 4]>) -> Option<Padding> {
    if let Some([t, l, b, r]) = edges {
        Some(Padding::Edges([
            t.clamp(0.0, 64.0),
            l.clamp(0.0, 64.0),
            b.clamp(0.0, 64.0),
            r.clamp(0.0, 64.0),
        ]))
    } else {
        all.map(|v| Padding::All(v.clamp(0.0, 64.0)))
    }
}

/// Checks if a compiled `Node` tree contains any interactive controls (`Button`/`Toggle`/`Link`).
#[allow(dead_code)]
pub fn contains_controls(node: &Node) -> bool {
    match &node.element {
        Element::Button { .. } | Element::Toggle { .. } | Element::Link { .. } => true,
        Element::Vstack { children, .. }
        | Element::Hstack { children, .. }
        | Element::Zstack { children, .. } => children.iter().any(contains_controls),
        _ => false,
    }
}
