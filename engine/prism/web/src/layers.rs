//! What the map shows on top of the city.

use prism_game::numbers::fixed;
use prism_game::overlays::{Layer, Overlay, Place, TrafficView, View};
use prism_game::scene::camera::{Lay, Point};
use prism_game::scene::charts::{badness, home_look};
use prism_game::scene::drawing::Paint;
use prism_game::scene::palette::{Colors, STRIPES, stripe};
use prism_view::camera::Camera;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, Element, HtmlCanvasElement, HtmlSelectElement};

use crate::app::App;
use crate::page;

const TILE_WIDTH: f64 = 64.0;
/// Below this width of a tile, there are no labels.
const LEAST_WIDTH: f64 = 40.0;
/// The share of a tile that a mark covers.
const INSET: f64 = 0.92;
const LEGEND: &str = "#overlay-legend";
const CLEAR: &str = ".clear-layer";
const FABRIC: &str = "#urban-fabric-overlay";

const LISTS: [(&str, Option<Layer>); 6] = [
    ("#overlay", Some(Layer::Traffic)),
    ("#service-overlay", Some(Layer::Service)),
    ("#transit-overlay", Some(Layer::Transit)),
    ("#economy-overlay", Some(Layer::Economy)),
    (FABRIC, None),
    (
        r#"[data-testid="land-housing-overlay"]"#,
        Some(Layer::Housing),
    ),
];

/// How the map shows the division of land.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fabric {
    Cadastre,
    Envelope,
    Redevelopment,
}

impl Fabric {
    fn named(name: &str) -> Option<Self> {
        match name {
            "cadastre" => Some(Self::Cadastre),
            "zoning-envelope" => Some(Self::Envelope),
            "redevelopment" => Some(Self::Redevelopment),
            _ => None,
        }
    }

    fn legend(self) -> &'static str {
        match self {
            Self::Cadastre => {
                "Cadastre: canonical parcel boundaries, frontage, access, and block geometry."
            }
            Self::Envelope => {
                "Zoning envelope: selected parcel buildable footprint, setback exclusions, and legal height."
            }
            Self::Redevelopment => {
                "Redevelopment: canonical parcel redevelopment pressure and constraints."
            }
        }
    }
}

/// Longer than the legend that comes with the marks.
fn traffic_legend(view: TrafficView) -> &'static str {
    match view {
        TrafficView::Congestion => "Congestion: numeric road delay, 0% free-flow → 100% severe.",
        TrafficView::Speed => "Speed: actual cells/second; lower is slower.",
        TrafficView::Volume => "Volume: weighted vehicles currently on each edge.",
        TrafficView::Bottlenecks => "Bottlenecks: highest congestion × traffic-volume edges.",
    }
}

/// What the picture of homes was drawn from.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    view: Option<View>,
    colors: Colors,
    tick: u64,
    edits: u64,
    size: (f64, f64),
    density: f64,
    zoom: f64,
    pan: Point,
    turn: usize,
    /// The camera in 3D.
    solid: Option<Camera>,
}

impl App {
    /// When the player chose in one of the lists of layers. Only one can show something.
    pub fn layer_change(&mut self, list: &HtmlSelectElement) -> bool {
        let own = |it: &&(&str, _)| list.matches(it.0) == Ok(true);
        let Some(&(chosen, layer)) = LISTS.iter().find(own) else {
            return false;
        };
        let name = list.value();
        if name != "none" {
            for (other, _) in LISTS.iter().filter(|it| it.0 != chosen) {
                page::set_value(other, "none");
            }
        }
        let had_fabric = self.fabric.take().is_some();
        self.view = None;
        self.parcel = None;
        match layer {
            Some(layer) => self.view = View::named(layer, &name),
            None => {
                self.fabric = Fabric::named(&name);
                let cell = self.selected.map(|it| self.index(it));
                let cell = cell.filter(|_| self.fabric.is_some());
                let parcel = cell.and_then(|it| self.city.parcel_at(it));
                self.parcel = parcel.map(|it| it.id.clone());
            }
        }
        if had_fabric || self.fabric.is_some() {
            self.show_parcel();
        }
        self.show_legend();
        if name == "none" && layer.is_none() {
            page::write(LEGEND, "Overlay off.");
        } else if name == "none" && layer == Some(Layer::Housing) {
            page::write(LEGEND, "Land & housing overlay off.");
        }
        self.show_clear_layer();
        true
    }

    /// Shows a layer as if the player had chosen it in its list.
    pub fn choose_layer(&mut self, layer: Layer, name: &str) {
        let own = LISTS.iter().find(|it| it.1 == Some(layer));
        if let Some(list) = own.and_then(|it| page::find::<HtmlSelectElement>(it.0)) {
            list.set_value(name);
            self.layer_change(&list);
        }
    }

    fn active_list() -> Option<HtmlSelectElement> {
        let lists = LISTS.iter().filter_map(|it| page::find(it.0));
        lists
            .into_iter()
            .find(|it: &HtmlSelectElement| it.value() != "none")
    }

    fn show_clear_layer(&self) {
        let active = Self::active_list();
        page::set_hidden(CLEAR, active.is_none());
        let label = active.and_then(|it| it.selected_options().item(0)?.text_content());
        let label = label.unwrap_or_default();
        page::write(CLEAR, &format!("Clear layer: {label}"));
    }

    pub fn clear_layer(&mut self) {
        if let Some(list) = Self::active_list() {
            list.set_value("none");
            self.layer_change(&list);
            page::focus(".layers .disclosure");
        }
    }

    pub fn show_legend(&mut self) {
        self.legend_key = (self.city.tick / 10, self.edits);
        let legend = match (self.view, self.fabric) {
            (Some(shown), _) => {
                let legend = match shown {
                    View::Traffic(view) => traffic_legend(view).to_owned(),
                    _ => Overlay::of(&self.city, shown).legend,
                };
                self.colors.legend(shown, legend)
            }
            (None, Some(fabric)) => fabric.legend().to_owned(),
            (None, None) => "Overlay off.".to_owned(),
        };
        page::write(LEGEND, &legend);
    }

    /// The list of landfills that can close is all in the legend, and so are how many
    /// residents have a park and how many approve of the city.
    pub fn refresh_legend(&mut self) {
        let mut changes = [
            View::named(Layer::Service, "landfill-readiness"),
            View::named(Layer::Service, "parks"),
            View::named(Layer::Service, "heat"),
            View::named(Layer::Service, "flu"),
            View::named(Layer::Housing, "approval"),
        ]
        .into_iter();
        if self.view.is_some()
            && changes.any(|it| it == self.view)
            && self.legend_key != (self.city.tick / 10, self.edits)
        {
            self.show_legend();
        }
    }

    /// When the player presses the button on the map.
    pub fn pick_parcel(&mut self, cell: Option<(usize, usize)>) {
        if self.fabric.is_some() {
            let parcel = cell.and_then(|it| self.city.parcel_at(self.index(it)));
            self.parcel = parcel.map(|it| it.id.clone());
        }
    }

    /// Draws the layer for homes, which lies over the map.
    pub fn draw_homes(&mut self, lay: Lay, (width, height): (f64, f64)) {
        let view = self.view.filter(|it| it.layer() == Layer::Housing);
        let camera = &self.show.camera;
        let density = page::window().device_pixel_ratio().max(1.0);
        let next = Drawn {
            view,
            colors: self.colors,
            tick: view.map_or(0, |_| self.city.tick),
            edits: view.map_or(0, |_| self.edits),
            size: (width, height),
            density,
            zoom: camera.zoom(),
            pan: camera.pan(),
            turn: camera.turn(),
            solid: self.solid_camera(),
        };
        let was_empty = self.homes.as_ref().is_none_or(|it| it.view.is_none());
        if self.homes.as_ref() == Some(&next) || (view.is_none() && was_empty) {
            return;
        }
        self.homes = Some(next);
        let canvas: Option<HtmlCanvasElement> =
            page::find(r#"[data-testid="land-housing-overlay-canvas"]"#);
        let Some(canvas) = canvas else { return };
        let context = canvas.get_context("2d").ok().flatten();
        let context = context.and_then(|it| it.dyn_into::<CanvasRenderingContext2d>().ok());
        let Some(context) = context else { return };
        // This also clears it.
        canvas.set_width((width * density).round().max(1.0) as u32);
        canvas.set_height((height * density).round().max(1.0) as u32);
        // Only fails for numbers that are not finite.
        let _ = context.set_transform(density, 0.0, 0.0, density, 0.0, 0.0);
        let Some(View::Housing(kind)) = view else {
            return;
        };
        context.set_text_align("center");
        context.set_text_baseline("middle");
        context.set_line_width(2.0);
        context.set_stroke_style_str("rgba(0,0,0,.72)");
        let labels = self.solid_labels(Point::new(width, height) * 0.5);
        for mark in Overlay::of(&self.city, View::Housing(kind)).marks {
            let Place::Cell(cell) = mark.place else {
                continue;
            };
            let at = (cell % lay.width, cell / lay.width);
            // In 3D, the ground itself has the colors.
            let place = match &labels {
                Some(find) => find(at),
                None => {
                    let look = home_look(kind, mark.value, self.colors);
                    let bad = badness(View::Housing(kind), mark.value);
                    let is_striped = bad.is_some_and(|it| self.colors.is_striped(it));
                    let look = (look, is_striped);
                    self.paint_home(&context, at, lay, look, Point::new(width, height))
                }
            };
            let Some((at, tile)) = place else { continue };
            let is_near = |at: f64, size: f64| at > -tile && at < size + tile;
            if tile < LEAST_WIDTH || !is_near(at.x, width) || !is_near(at.y, height) {
                continue;
            }
            context.set_font(&format!("700 {}px system-ui", (tile * 0.14).max(8.0)));
            context.set_fill_style_str("#ffffff");
            // Only fail for places that are not finite.
            let _ = context.stroke_text(&mark.label, at.x, at.y);
            let _ = context.fill_text(&mark.label, at.x, at.y);
        }
    }

    /// Paints a cell of the flat map. Returns its middle and how wide it is, unless it is not on
    /// the screen.
    fn paint_home(
        &self,
        context: &CanvasRenderingContext2d,
        (x, y): (usize, usize),
        lay: Lay,
        (paint, is_striped): (Paint, bool),
        end: Point,
    ) -> Option<(Point, f64)> {
        let camera = &self.show.camera;
        let tile = TILE_WIDTH * camera.zoom();
        let at = camera.on_screen(Point::new(x as f64, y as f64), lay);
        let is_near = |at: f64, size: f64| at > -tile && at < size + tile;
        if !is_near(at.x, end.x) || !is_near(at.y, end.y) {
            return None;
        }
        context.set_fill_style_str(&style(paint));
        context.begin_path();
        for (at_, corner) in camera.cell_corners(x, y, lay).into_iter().enumerate() {
            let corner = at + (corner - at) * INSET;
            if at_ == 0 {
                context.move_to(corner.x, corner.y);
            } else {
                context.line_to(corner.x, corner.y);
            }
        }
        context.close_path();
        context.fill();
        if is_striped {
            context.begin_path();
            for [from, to] in STRIPES {
                let place = |(right, down)| {
                    camera.on_screen(Point::new(x as f64 + right, y as f64 + down), lay)
                };
                let (from, to) = (place(from), place(to));
                context.move_to(from.x, from.y);
                context.line_to(to.x, to.y);
            }
            let stripe = stripe(1.5 * camera.zoom());
            context.save();
            context.set_line_width(stripe.width);
            context.set_stroke_style_str(&style(stripe.paint));
            context.stroke();
            context.restore();
        }
        Some((at, tile))
    }
}

fn style(paint: Paint) -> String {
    let [_, red, green, blue] = paint.color.to_be_bytes();
    format!("rgba({red}, {green}, {blue}, {})", fixed(paint.opacity, 4))
}

/// Opens or closes the part below a heading.
pub fn toggle(button: &Element) {
    let id = button.get_attribute("aria-controls").unwrap_or_default();
    let is_open = button.get_attribute("aria-expanded").as_deref() == Some("true");
    disclose(&id, !is_open);
}

pub fn disclose(id: &str, is_open: bool) {
    page::set_hidden(&format!("#{id}"), !is_open);
    let button = page::find::<Element>(&format!(r#".disclosure[aria-controls="{id}"]"#));
    if let Some(button) = button {
        page::set_attribute(&button, "aria-expanded", &is_open.to_string());
    }
}
