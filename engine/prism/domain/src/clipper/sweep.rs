//! The scanline sweep, from `ClipperBase` in `Engine.ts`. It moves from the
//! largest `y` to the smallest. "AEL" is the list of active edges from left to
//! right, and "SEL" is a second list used for sorting and for horizontals.

use std::collections::BTreeSet;

use super::math::{Point, closest_on_segment, cross, is_collinear, is_off_line, line_intersection};
use super::output::{EdgeId, OutPtId, OutRecId, Output};
use super::{Failure, Operation, Path, linked};

type VertexId = usize;

const SWEEPS_PER_VERTEX: usize = 8;

#[derive(Clone, Copy, Debug)]
struct Vertex {
    pt: Point,
    next: VertexId,
    prev: VertexId,
    local_max: bool,
    local_min: bool,
}

#[derive(Clone, Copy, Debug)]
struct LocalMinimum {
    vertex: VertexId,
    is_clip: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum JoinWith {
    None,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug)]
struct Active {
    bot: Point,
    top: Point,
    cur_x: i64,
    /// Change in `x` per `y`. Infinite when horizontal: negative heading right.
    dx: f64,
    wind_dx: i32,
    wind_count: i32,
    /// Winding count of the other input.
    wind_count2: i32,
    outrec: Option<OutRecId>,
    prev_in_ael: Option<EdgeId>,
    next_in_ael: Option<EdgeId>,
    prev_in_sel: Option<EdgeId>,
    next_in_sel: Option<EdgeId>,
    jump: Option<EdgeId>,
    vertex_top: VertexId,
    local_min: LocalMinimum,
    is_left_bound: bool,
    join_with: JoinWith,
}

impl Active {
    fn is_horizontal(&self) -> bool {
        self.dx.is_infinite()
    }

    fn is_joined(&self) -> bool {
        self.join_with != JoinWith::None
    }

    fn update_dx(&mut self) {
        let dy = self.top.y - self.bot.y;
        self.dx = if dy != 0 {
            (self.top.x - self.bot.x) as f64 / dy as f64
        } else if self.top.x > self.bot.x {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }

    fn x_at(&self, y: i64) -> i64 {
        if y == self.top.y || self.top.x == self.bot.x {
            self.top.x
        } else if y == self.bot.y {
            self.bot.x
        } else {
            let x = self.bot.x as f64 + self.dx * (y - self.bot.y) as f64;
            x.round_ties_even() as i64
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Crossing {
    pt: Point,
    edge1: EdgeId,
    edge2: EdgeId,
}

#[derive(Clone, Copy, Debug)]
struct HorzSegment {
    left: OutPtId,
    right: OutPtId,
    left_to_right: bool,
}

#[derive(Clone, Copy, Debug)]
struct HorzDirection {
    left_to_right: bool,
    left: i64,
    right: i64,
}

#[derive(Debug)]
pub struct Sweep {
    pub output: Output,
    operation: Operation,
    vertices: Vec<Vertex>,
    minima: Vec<LocalMinimum>,
    next_minimum: usize,
    edges: Vec<Active>,
    actives: Option<EdgeId>,
    sel: Option<EdgeId>,
    scanlines: BTreeSet<i64>,
    crossings: Vec<Crossing>,
    horz_segments: Vec<OutPtId>,
    horz_joins: Vec<(OutPtId, OutPtId)>,
    bottom_y: i64,
    cur_x_valid_at_top: bool,
    succeeded: bool,
}

impl Sweep {
    pub fn new(operation: Operation) -> Self {
        Self {
            output: Output::default(),
            operation,
            vertices: Vec::new(),
            minima: Vec::new(),
            next_minimum: 0,
            edges: Vec::new(),
            actives: None,
            sel: None,
            scanlines: BTreeSet::new(),
            crossings: Vec::new(),
            horz_segments: Vec::new(),
            horz_joins: Vec::new(),
            bottom_y: 0,
            cur_x_valid_at_top: false,
            succeeded: true,
        }
    }

    pub fn add_paths(&mut self, paths: &[Path], is_clip: bool) {
        for path in paths {
            self.add_path(path, is_clip);
        }
    }

    fn add_path(&mut self, path: &[Point], is_clip: bool) {
        let first = self.vertices.len();
        for &pt in path {
            if self.vertices.len() > first && self.vertices.last().is_some_and(|v| v.pt == pt) {
                continue;
            }
            let id = self.vertices.len();
            self.vertices.push(Vertex {
                pt,
                next: id + 1,
                prev: id.saturating_sub(1),
                local_max: false,
                local_min: false,
            });
        }
        let mut last = self.vertices.len().saturating_sub(1);
        if last <= first {
            return;
        }
        if self.vertices[last].pt == self.vertices[first].pt {
            last -= 1;
        }
        self.vertices[last].next = first;
        self.vertices[first].prev = last;
        if last == first {
            return;
        }

        let level = self.vertices[first].pt.y;
        let mut previous = last;
        while previous != first && self.vertices[previous].pt.y == level {
            previous = self.vertices[previous].prev;
        }
        if previous == first {
            return; // A flat path encloses nothing.
        }
        let started_up = self.vertices[previous].pt.y > level;
        let mut going_up = started_up;
        previous = first;
        let mut current = self.vertices[first].next;
        while current != first {
            let (y, previous_y) = (self.vertices[current].pt.y, self.vertices[previous].pt.y);
            if y > previous_y && going_up {
                self.vertices[previous].local_max = true;
                going_up = false;
            } else if y < previous_y && !going_up {
                going_up = true;
                self.add_minimum(previous, is_clip);
            }
            previous = current;
            current = self.vertices[current].next;
        }
        if going_up != started_up {
            if started_up {
                self.add_minimum(previous, is_clip);
            } else {
                self.vertices[previous].local_max = true;
            }
        }
    }

    fn add_minimum(&mut self, vertex: VertexId, is_clip: bool) {
        if !self.vertices[vertex].local_min {
            self.vertices[vertex].local_min = true;
            self.minima.push(LocalMinimum { vertex, is_clip });
        }
    }

    pub fn run(&mut self) -> Result<(), Failure> {
        let vertices = &self.vertices;
        self.minima
            .sort_by_key(|minimum| std::cmp::Reverse(vertices[minimum.vertex].pt.y));
        self.scanlines = self
            .minima
            .iter()
            .map(|m| vertices[m.vertex].pt.y)
            .collect();
        let Some(mut y) = self.scanlines.pop_last() else {
            return Ok(());
        };
        // Each height is swept once, unless an edge has lost its partner and
        // keeps going around its path.
        let mut sweeps_left = SWEEPS_PER_VERTEX * self.vertices.len();
        while self.succeeded {
            if sweeps_left == 0 {
                return Err(Failure::Endless);
            }
            sweeps_left -= 1;
            self.insert_local_minima(y)?;
            self.do_horizontals()?;
            self.convert_horz_segments_to_joins()?;
            self.bottom_y = y;
            let Some(next_y) = self.scanlines.pop_last() else {
                break;
            };
            y = next_y;
            if self.build_crossings(y)? {
                self.process_crossings()?;
            }
            self.do_top_of_scanbeam(y)?;
            self.do_horizontals()?;
        }
        if self.succeeded {
            self.process_horz_joins()?;
        }
        Ok(())
    }

    // Vertices and edges.

    fn next_vertex(&self, edge: EdgeId) -> VertexId {
        let edge = &self.edges[edge];
        let top = &self.vertices[edge.vertex_top];
        if edge.wind_dx > 0 { top.next } else { top.prev }
    }

    fn next_pt(&self, edge: EdgeId) -> Point {
        self.vertices[self.next_vertex(edge)].pt
    }

    fn prev_prev_pt(&self, edge: EdgeId) -> Point {
        let edge = &self.edges[edge];
        let top = &self.vertices[edge.vertex_top];
        let vertex = if edge.wind_dx > 0 {
            self.vertices[top.prev].prev
        } else {
            self.vertices[top.next].next
        };
        self.vertices[vertex].pt
    }

    fn is_maxima(&self, edge: EdgeId) -> bool {
        self.vertices[self.edges[edge].vertex_top].local_max
    }

    fn is_hot(&self, edge: EdgeId) -> bool {
        self.edges[edge].outrec.is_some()
    }

    fn is_front(&self, edge: EdgeId) -> Result<bool, Failure> {
        let outrec = linked(self.edges[edge].outrec)?;
        Ok(self.output.records[outrec].front_edge == Some(edge))
    }

    fn same_input(&self, edge1: EdgeId, edge2: EdgeId) -> bool {
        self.edges[edge1].local_min.is_clip == self.edges[edge2].local_min.is_clip
    }

    fn new_edge(&mut self, minimum: LocalMinimum, wind_dx: i32) -> EdgeId {
        let vertex = self.vertices[minimum.vertex];
        let vertex_top = if wind_dx > 0 {
            vertex.next
        } else {
            vertex.prev
        };
        let mut edge = Active {
            bot: vertex.pt,
            top: self.vertices[vertex_top].pt,
            cur_x: vertex.pt.x,
            dx: 0.0,
            wind_dx,
            wind_count: 0,
            wind_count2: 0,
            outrec: None,
            prev_in_ael: None,
            next_in_ael: None,
            prev_in_sel: None,
            next_in_sel: None,
            jump: None,
            vertex_top,
            local_min: minimum,
            is_left_bound: false,
            join_with: JoinWith::None,
        };
        edge.update_dx();
        self.edges.push(edge);
        self.edges.len() - 1
    }

    // The active edge list.

    fn insert_local_minima(&mut self, y: i64) -> Result<(), Failure> {
        while let Some(&minimum) = self.minima.get(self.next_minimum)
            && self.vertices[minimum.vertex].pt.y == y
        {
            self.next_minimum += 1;
            let mut left = self.new_edge(minimum, -1);
            let mut right = self.new_edge(minimum, 1);
            let (left_dx, right_dx) = (self.edges[left].dx, self.edges[right].dx);
            let swapped = if left_dx.is_infinite() {
                left_dx == f64::NEG_INFINITY
            } else if right_dx.is_infinite() {
                right_dx == f64::INFINITY
            } else {
                left_dx < right_dx
            };
            if swapped {
                std::mem::swap(&mut left, &mut right);
            }

            self.edges[left].is_left_bound = true;
            self.insert_left_edge(left)?;
            self.set_wind_count(left)?;
            let contributing = self.is_contributing(left);
            self.edges[right].wind_count = self.edges[left].wind_count;
            self.edges[right].wind_count2 = self.edges[left].wind_count2;
            self.insert_right_edge(left, right);
            if contributing {
                let bot = self.edges[left].bot;
                self.add_local_min_poly(left, right, bot, true)?;
                if !self.edges[left].is_horizontal() {
                    self.check_join_left(left, bot, false)?;
                }
            }
            while let Some(next) = self.edges[right].next_in_ael
                && self.is_valid_ael_order(next, right)
            {
                self.intersect_edges(right, next, self.edges[right].bot)?;
                self.swap_in_ael(right, next);
            }
            if self.edges[right].is_horizontal() {
                self.push_horz(right);
            } else {
                self.check_join_right(right, self.edges[right].bot, false)?;
                self.scanlines.insert(self.edges[right].top.y);
            }
            if self.edges[left].is_horizontal() {
                self.push_horz(left);
            } else {
                self.scanlines.insert(self.edges[left].top.y);
            }
        }
        Ok(())
    }

    fn insert_left_edge(&mut self, edge: EdgeId) -> Result<(), Failure> {
        let Some(first) = self.actives else {
            self.actives = Some(edge);
            return Ok(());
        };
        if !self.is_valid_ael_order(first, edge) {
            self.edges[edge].next_in_ael = Some(first);
            self.edges[first].prev_in_ael = Some(edge);
            self.actives = Some(edge);
            return Ok(());
        }
        let mut before = first;
        while let Some(next) = self.edges[before].next_in_ael
            && self.is_valid_ael_order(next, edge)
        {
            before = next;
        }
        if self.edges[before].join_with == JoinWith::Right {
            before = linked(self.edges[before].next_in_ael)?;
        }
        self.insert_right_edge(before, edge);
        Ok(())
    }

    fn insert_right_edge(&mut self, before: EdgeId, edge: EdgeId) {
        let next = self.edges[before].next_in_ael;
        self.edges[edge].next_in_ael = next;
        if let Some(next) = next {
            self.edges[next].prev_in_ael = Some(edge);
        }
        self.edges[edge].prev_in_ael = Some(before);
        self.edges[before].next_in_ael = Some(edge);
    }

    fn is_valid_ael_order(&self, resident_id: EdgeId, newcomer_id: EdgeId) -> bool {
        let (resident, newcomer) = (&self.edges[resident_id], &self.edges[newcomer_id]);
        if newcomer.cur_x != resident.cur_x {
            return newcomer.cur_x > resident.cur_x;
        }
        let turn = cross(resident.top, newcomer.bot, newcomer.top);
        if turn != 0 {
            return turn < 0;
        }
        if !self.is_maxima(resident_id) && resident.top.y > newcomer.top.y {
            return cross(newcomer.bot, resident.top, self.next_pt(resident_id)) <= 0;
        }
        if !self.is_maxima(newcomer_id) && newcomer.top.y > resident.top.y {
            return cross(newcomer.bot, newcomer.top, self.next_pt(newcomer_id)) >= 0;
        }
        let y = newcomer.bot.y;
        if resident.bot.y != y
            || self.vertices[resident.local_min.vertex].pt.y != y
            || resident.is_left_bound != newcomer.is_left_bound
        {
            return newcomer.is_left_bound;
        }
        let resident_before = self.prev_prev_pt(resident_id);
        if is_collinear(resident_before, resident.bot, resident.top) {
            return true;
        }
        let turn = cross(
            resident_before,
            newcomer.bot,
            self.prev_prev_pt(newcomer_id),
        );
        (turn > 0) == newcomer.is_left_bound
    }

    fn delete_from_ael(&mut self, edge: EdgeId) {
        let Active {
            prev_in_ael: prev,
            next_in_ael: next,
            ..
        } = self.edges[edge];
        if prev.is_none() && next.is_none() && self.actives != Some(edge) {
            return;
        }
        match prev {
            Some(prev) => self.edges[prev].next_in_ael = next,
            None => self.actives = next,
        }
        if let Some(next) = next {
            self.edges[next].prev_in_ael = prev;
        }
    }

    /// `edge1` must be directly left of `edge2`.
    fn swap_in_ael(&mut self, edge1: EdgeId, edge2: EdgeId) {
        let next = self.edges[edge2].next_in_ael;
        if let Some(next) = next {
            self.edges[next].prev_in_ael = Some(edge1);
        }
        let prev = self.edges[edge1].prev_in_ael;
        if let Some(prev) = prev {
            self.edges[prev].next_in_ael = Some(edge2);
        }
        self.edges[edge2].prev_in_ael = prev;
        self.edges[edge2].next_in_ael = Some(edge1);
        self.edges[edge1].prev_in_ael = Some(edge2);
        self.edges[edge1].next_in_ael = next;
        if prev.is_none() {
            self.actives = Some(edge2);
        }
    }

    // Winding counts.

    fn set_wind_count(&mut self, edge: EdgeId) -> Result<(), Failure> {
        let wind_dx = self.edges[edge].wind_dx;
        let mut other = self.edges[edge].prev_in_ael;
        while let Some(id) = other
            && !self.same_input(id, edge)
        {
            other = self.edges[id].prev_in_ael;
        }
        match other {
            None => {
                self.edges[edge].wind_count = wind_dx;
                other = self.actives;
            }
            Some(id) => {
                let left = self.edges[id];
                let reverses = left.wind_dx * wind_dx < 0;
                self.edges[edge].wind_count =
                    if left.wind_count * left.wind_dx < 0 && left.wind_count.abs() <= 1 {
                        wind_dx
                    } else if reverses {
                        left.wind_count
                    } else {
                        left.wind_count + wind_dx
                    };
                self.edges[edge].wind_count2 = left.wind_count2;
                other = left.next_in_ael;
            }
        }
        while other != Some(edge) {
            let id = linked(other)?;
            if !self.same_input(id, edge) {
                self.edges[edge].wind_count2 += self.edges[id].wind_dx;
            }
            other = self.edges[id].next_in_ael;
        }
        Ok(())
    }

    fn is_contributing(&self, edge: EdgeId) -> bool {
        let edge = &self.edges[edge];
        let inside_other = edge.wind_count2 != 0;
        edge.wind_count.abs() == 1
            && match self.operation {
                Operation::Intersection => inside_other,
                Operation::Union => !inside_other,
                Operation::Difference => inside_other == edge.local_min.is_clip,
            }
    }

    // Result rings.

    fn set_sides(&mut self, outrec: OutRecId, front: EdgeId, back: EdgeId) {
        self.output.records[outrec].front_edge = Some(front);
        self.output.records[outrec].back_edge = Some(back);
    }

    fn add_local_min_poly(
        &mut self,
        edge1: EdgeId,
        edge2: EdgeId,
        pt: Point,
        is_new: bool,
    ) -> Result<(), Failure> {
        let outrec = self.output.new_record();
        self.edges[edge1].outrec = Some(outrec);
        self.edges[edge2].outrec = Some(outrec);
        let mut hot = self.edges[edge1].prev_in_ael;
        while let Some(id) = hot
            && !self.is_hot(id)
        {
            hot = self.edges[id].prev_in_ael;
        }
        let first_in_front = match hot {
            Some(hot) => {
                self.output.records[outrec].owner = self.edges[hot].outrec;
                self.is_front(hot)? != is_new
            }
            None => is_new,
        };
        if first_in_front {
            self.set_sides(outrec, edge1, edge2);
        } else {
            self.set_sides(outrec, edge2, edge1);
        }
        self.output.records[outrec].pts = Some(self.output.new_point(pt, outrec));
        Ok(())
    }

    fn add_out_pt(&mut self, edge: EdgeId, pt: Point) -> Result<OutPtId, Failure> {
        let outrec = linked(self.edges[edge].outrec)?;
        let to_front = self.is_front(edge)?;
        let front = linked(self.output.records[outrec].pts)?;
        let back = self.output.next(front);
        if to_front && pt == self.output.pt(front) {
            return Ok(front);
        }
        if !to_front && pt == self.output.pt(back) {
            return Ok(back);
        }
        let op = self.output.insert_after(front, pt, outrec);
        if to_front {
            self.output.records[outrec].pts = Some(op);
        }
        Ok(op)
    }

    fn add_local_max_poly(
        &mut self,
        edge1: EdgeId,
        edge2: EdgeId,
        pt: Point,
    ) -> Result<(), Failure> {
        for edge in [edge1, edge2] {
            if self.edges[edge].is_joined() {
                self.split(edge, pt)?;
            }
        }
        if self.is_front(edge1)? == self.is_front(edge2)? {
            self.succeeded = false;
            return Ok(());
        }
        let op = self.add_out_pt(edge1, pt)?;
        let outrec1 = linked(self.edges[edge1].outrec)?;
        let outrec2 = linked(self.edges[edge2].outrec)?;
        if outrec1 == outrec2 {
            let record = &mut self.output.records[outrec1];
            record.pts = Some(op);
            let sides = [record.front_edge.take(), record.back_edge.take()];
            for side in sides {
                self.edges[linked(side)?].outrec = None;
            }
            Ok(())
        } else if outrec1 < outrec2 {
            self.join_outrec_paths(edge1, edge2)
        } else {
            self.join_outrec_paths(edge2, edge1)
        }
    }

    fn join_outrec_paths(&mut self, edge1: EdgeId, edge2: EdgeId) -> Result<(), Failure> {
        let outrec1 = linked(self.edges[edge1].outrec)?;
        let outrec2 = linked(self.edges[edge2].outrec)?;
        let start1 = linked(self.output.records[outrec1].pts)?;
        let start2 = linked(self.output.records[outrec2].pts)?;
        let (end1, end2) = (self.output.next(start1), self.output.next(start2));
        self.output.link(start1, end2);
        self.output.link(start2, end1);
        let moved = if self.is_front(edge1)? {
            let front = self.output.records[outrec2].front_edge;
            self.output.records[outrec1].pts = Some(start2);
            self.output.records[outrec1].front_edge = front;
            front
        } else {
            let back = self.output.records[outrec2].back_edge;
            self.output.records[outrec1].back_edge = back;
            back
        };
        if let Some(moved) = moved {
            self.edges[moved].outrec = Some(outrec1);
        }
        let joined = &mut self.output.records[outrec2];
        joined.front_edge = None;
        joined.back_edge = None;
        joined.pts = None;
        self.output.set_owner(outrec2, outrec1);
        self.edges[edge1].outrec = None;
        self.edges[edge2].outrec = None;
        Ok(())
    }

    fn swap_outrecs(&mut self, edge1: EdgeId, edge2: EdgeId) {
        let (outrec1, outrec2) = (self.edges[edge1].outrec, self.edges[edge2].outrec);
        if outrec1 == outrec2 {
            if let Some(outrec) = outrec1 {
                let record = &mut self.output.records[outrec];
                std::mem::swap(&mut record.front_edge, &mut record.back_edge);
            }
            return;
        }
        for (outrec, from, to) in [(outrec1, edge1, edge2), (outrec2, edge2, edge1)] {
            if let Some(outrec) = outrec {
                let record = &mut self.output.records[outrec];
                if record.front_edge == Some(from) {
                    record.front_edge = Some(to);
                } else {
                    record.back_edge = Some(to);
                }
            }
        }
        self.edges[edge1].outrec = outrec2;
        self.edges[edge2].outrec = outrec1;
    }

    // Edges that touch along their length are joined until they part.

    fn split(&mut self, edge: EdgeId, pt: Point) -> Result<(), Failure> {
        let (left, right) = if self.edges[edge].join_with == JoinWith::Right {
            (edge, linked(self.edges[edge].next_in_ael)?)
        } else {
            (linked(self.edges[edge].prev_in_ael)?, edge)
        };
        self.edges[left].join_with = JoinWith::None;
        self.edges[right].join_with = JoinWith::None;
        self.add_local_min_poly(left, right, pt, true)
    }

    fn check_join_left(
        &mut self,
        edge: EdgeId,
        pt: Point,
        check_cur_x: bool,
    ) -> Result<(), Failure> {
        match self.edges[edge].prev_in_ael {
            Some(prev) => self.check_join(prev, edge, edge, prev, pt, check_cur_x),
            None => Ok(()),
        }
    }

    fn check_join_right(
        &mut self,
        edge: EdgeId,
        pt: Point,
        check_cur_x: bool,
    ) -> Result<(), Failure> {
        match self.edges[edge].next_in_ael {
            Some(next) => self.check_join(edge, next, edge, next, pt, check_cur_x),
            None => Ok(()),
        }
    }

    /// Joins `left` and `right`, which are `edge` and its `neighbor`.
    fn check_join(
        &mut self,
        left: EdgeId,
        right: EdgeId,
        edge: EdgeId,
        neighbor: EdgeId,
        pt: Point,
        check_cur_x: bool,
    ) -> Result<(), Failure> {
        let (this, other) = (&self.edges[edge], &self.edges[neighbor]);
        if !check_cur_x && this.cur_x != other.cur_x {
            return Ok(());
        }
        let (Some(outrec), Some(other_outrec)) = (this.outrec, other.outrec) else {
            return Ok(());
        };
        let near_top = pt.y < this.top.y + 2 || pt.y < other.top.y + 2;
        if this.is_horizontal()
            || other.is_horizontal()
            || (near_top && (this.bot.y > pt.y || other.bot.y > pt.y))
            || (check_cur_x && is_off_line(pt, other.bot, other.top))
            || !is_collinear(this.top, pt, other.top)
        {
            return Ok(());
        }
        if outrec == other_outrec {
            self.add_local_max_poly(left, right, pt)?;
        } else if outrec < other_outrec {
            self.join_outrec_paths(edge, neighbor)?;
        } else {
            self.join_outrec_paths(neighbor, edge)?;
        }
        self.edges[left].join_with = JoinWith::Right;
        self.edges[right].join_with = JoinWith::Left;
        Ok(())
    }

    // Crossings.

    fn intersect_edges(&mut self, edge1: EdgeId, edge2: EdgeId, pt: Point) -> Result<(), Failure> {
        for edge in [edge1, edge2] {
            if self.edges[edge].is_joined() {
                self.split(edge, pt)?;
            }
        }
        let same_input = self.same_input(edge1, edge2);
        let (dx1, dx2) = (self.edges[edge1].wind_dx, self.edges[edge2].wind_dx);
        if same_input {
            let turn = |count: i32, change: i32| {
                if count + change == 0 {
                    -count
                } else {
                    count + change
                }
            };
            self.edges[edge1].wind_count = turn(self.edges[edge1].wind_count, dx2);
            self.edges[edge2].wind_count = turn(self.edges[edge2].wind_count, -dx1);
        } else {
            self.edges[edge1].wind_count2 += dx2;
            self.edges[edge2].wind_count2 -= dx1;
        }

        let count1 = self.edges[edge1].wind_count.abs();
        let count2 = self.edges[edge2].wind_count.abs();
        let (hot1, hot2) = (self.is_hot(edge1), self.is_hot(edge2));
        if (!hot1 && count1 > 1) || (!hot2 && count2 > 1) {
            return Ok(());
        }
        match (hot1, hot2) {
            (true, true) => {
                if count1 > 1 || count2 > 1 || !same_input {
                    self.add_local_max_poly(edge1, edge2, pt)
                } else if self.is_front(edge1)?
                    || self.edges[edge1].outrec == self.edges[edge2].outrec
                {
                    self.add_local_max_poly(edge1, edge2, pt)?;
                    self.add_local_min_poly(edge1, edge2, pt, false)
                } else {
                    self.add_out_pt(edge1, pt)?;
                    self.add_out_pt(edge2, pt)?;
                    self.swap_outrecs(edge1, edge2);
                    Ok(())
                }
            }
            (true, false) => {
                self.add_out_pt(edge1, pt)?;
                self.swap_outrecs(edge1, edge2);
                Ok(())
            }
            (false, true) => {
                self.add_out_pt(edge2, pt)?;
                self.swap_outrecs(edge1, edge2);
                Ok(())
            }
            (false, false) => {
                if !same_input || (count1 == 1 && count2 == 1 && self.starts_ring(edge1, edge2)) {
                    self.add_local_min_poly(edge1, edge2, pt, false)?;
                }
                Ok(())
            }
        }
    }

    /// Whether two crossing edges of one input bound the result here.
    fn starts_ring(&self, edge1: EdgeId, edge2: EdgeId) -> bool {
        let inside1 = self.edges[edge1].wind_count2 != 0;
        let inside2 = self.edges[edge2].wind_count2 != 0;
        match self.operation {
            Operation::Union => !(inside1 && inside2),
            Operation::Intersection => inside1 && inside2,
            Operation::Difference => {
                if self.edges[edge1].local_min.is_clip {
                    inside1 && inside2
                } else {
                    !inside1 && !inside2
                }
            }
        }
    }

    /// Finds every crossing below `top_y` by merge-sorting the edges on their
    /// position there.
    fn build_crossings(&mut self, top_y: i64) -> Result<bool, Failure> {
        if let Some(first) = self.actives
            && self.edges[first].next_in_ael.is_none()
        {
            return Ok(false);
        }
        if !self.copy_ael_to_sel(top_y) {
            self.cur_x_valid_at_top = true;
            return Ok(false);
        }
        let mut left = self.sel;
        while left.is_some_and(|left| self.edges[left].jump.is_some()) {
            let mut prev_base: Option<EdgeId> = None;
            while let Some(base) = left
                && let Some(jump) = self.edges[base].jump
            {
                let mut curr_base = base;
                let mut right = Some(jump);
                let mut left_end = right;
                let right_end = self.edges[jump].jump;
                self.edges[base].jump = right_end;
                while left != left_end && right != right_end {
                    let (left_id, right_id) = (linked(left)?, linked(right)?);
                    if self.edges[right_id].cur_x >= self.edges[left_id].cur_x {
                        left = self.edges[left_id].next_in_sel;
                        continue;
                    }
                    let mut crossed = linked(self.edges[right_id].prev_in_sel)?;
                    loop {
                        self.add_crossing(crossed, right_id, top_y);
                        if crossed == left_id {
                            break;
                        }
                        crossed = linked(self.edges[crossed].prev_in_sel)?;
                    }
                    right = self.extract_from_sel(right_id)?;
                    left_end = right;
                    self.insert_before_in_sel(right_id, left_id);
                    if left_id != curr_base {
                        continue;
                    }
                    curr_base = right_id;
                    self.edges[curr_base].jump = right_end;
                    match prev_base {
                        None => self.sel = Some(curr_base),
                        Some(prev) => self.edges[prev].jump = Some(curr_base),
                    }
                }
                prev_base = Some(curr_base);
                left = right_end;
            }
            left = self.sel;
        }
        Ok(!self.crossings.is_empty())
    }

    /// Returns whether any edges change order.
    fn copy_ael_to_sel(&mut self, top_y: i64) -> bool {
        self.sel = self.actives;
        let mut inverted = false;
        let mut prev_x = i64::MIN;
        let mut current = self.actives;
        while let Some(id) = current {
            let edge = &mut self.edges[id];
            edge.prev_in_sel = edge.prev_in_ael;
            edge.next_in_sel = edge.next_in_ael;
            edge.jump = edge.next_in_sel;
            edge.cur_x = edge.x_at(top_y);
            inverted |= edge.cur_x < prev_x;
            prev_x = edge.cur_x;
            current = edge.next_in_ael;
        }
        inverted
    }

    fn extract_from_sel(&mut self, edge: EdgeId) -> Result<Option<EdgeId>, Failure> {
        let Active {
            prev_in_sel: prev,
            next_in_sel: next,
            ..
        } = self.edges[edge];
        if let Some(next) = next {
            self.edges[next].prev_in_sel = prev;
        }
        self.edges[linked(prev)?].next_in_sel = next;
        Ok(next)
    }

    fn insert_before_in_sel(&mut self, edge: EdgeId, before: EdgeId) {
        let prev = self.edges[before].prev_in_sel;
        self.edges[edge].prev_in_sel = prev;
        if let Some(prev) = prev {
            self.edges[prev].next_in_sel = Some(edge);
        }
        self.edges[edge].next_in_sel = Some(before);
        self.edges[before].prev_in_sel = Some(edge);
    }

    fn add_crossing(&mut self, edge1: EdgeId, edge2: EdgeId, top_y: i64) {
        const NEARLY_FLAT: f64 = 100.0;
        let (first, second) = (&self.edges[edge1], &self.edges[edge2]);
        let mut pt =
            line_intersection(first.bot, first.top, second.bot, second.top).unwrap_or(Point {
                x: first.cur_x,
                y: top_y,
            });
        if pt.y > self.bottom_y || pt.y < top_y {
            let (slant1, slant2) = (first.dx.abs(), second.dx.abs());
            if slant1 > NEARLY_FLAT && (slant2 <= NEARLY_FLAT || slant1 > slant2) {
                pt = closest_on_segment(pt, first.bot, first.top);
            } else if slant2 > NEARLY_FLAT {
                pt = closest_on_segment(pt, second.bot, second.top);
            } else {
                pt.y = if pt.y < top_y { top_y } else { self.bottom_y };
                let steeper = if slant1 < slant2 { first } else { second };
                pt.x = steeper.x_at(pt.y);
            }
        }
        self.crossings.push(Crossing { pt, edge1, edge2 });
    }

    fn process_crossings(&mut self) -> Result<(), Failure> {
        let mut crossings = std::mem::take(&mut self.crossings);
        crossings.sort_by_key(|crossing| {
            (
                std::cmp::Reverse(crossing.pt.y),
                crossing.pt.x,
                self.edges[crossing.edge1].cur_x,
                self.edges[crossing.edge2].cur_x,
            )
        });
        for index in 0..crossings.len() {
            let ready = (index..crossings.len()).find(|&at| self.are_adjacent(crossings[at]));
            crossings.swap(index, linked(ready)?);
            let Crossing { pt, edge1, edge2 } = crossings[index];
            self.intersect_edges(edge1, edge2, pt)?;
            self.swap_in_ael(edge1, edge2);
            self.edges[edge1].cur_x = pt.x;
            self.edges[edge2].cur_x = pt.x;
            self.check_join_left(edge2, pt, true)?;
            self.check_join_right(edge1, pt, true)?;
        }
        Ok(())
    }

    fn are_adjacent(&self, crossing: Crossing) -> bool {
        let edge1 = &self.edges[crossing.edge1];
        edge1.next_in_ael == Some(crossing.edge2) || edge1.prev_in_ael == Some(crossing.edge2)
    }

    // Tops of edges.

    fn do_top_of_scanbeam(&mut self, y: i64) -> Result<(), Failure> {
        let cur_x_valid = std::mem::take(&mut self.cur_x_valid_at_top);
        self.sel = None;
        let mut current = self.actives;
        while let Some(edge) = current {
            let top = self.edges[edge].top;
            if top.y == y {
                self.edges[edge].cur_x = top.x;
                if self.is_maxima(edge) {
                    current = self.do_maxima(edge)?;
                    continue;
                }
                if self.is_hot(edge) {
                    self.add_out_pt(edge, top)?;
                }
                self.advance_edge(edge)?;
                if self.edges[edge].is_horizontal() {
                    self.push_horz(edge);
                }
            } else if !cur_x_valid {
                self.edges[edge].cur_x = self.edges[edge].x_at(y);
            }
            current = self.edges[edge].next_in_ael;
        }
        Ok(())
    }

    /// Returns the next edge to visit.
    fn do_maxima(&mut self, edge: EdgeId) -> Result<Option<EdgeId>, Failure> {
        let prev = self.edges[edge].prev_in_ael;
        let next = self.edges[edge].next_in_ael;
        let vertex_top = self.edges[edge].vertex_top;
        let mut pair = next;
        while let Some(id) = pair
            && self.edges[id].vertex_top != vertex_top
        {
            pair = self.edges[id].next_in_ael;
        }
        let Some(pair) = pair else {
            return Ok(next); // The other side is horizontal.
        };
        for side in [edge, pair] {
            if self.edges[side].is_joined() {
                self.split(side, self.edges[side].top)?;
            }
        }
        let top = self.edges[edge].top;
        let mut between = next;
        while between != Some(pair) {
            let id = linked(between)?;
            self.intersect_edges(edge, id, top)?;
            self.swap_in_ael(edge, id);
            between = self.edges[edge].next_in_ael;
        }
        if self.is_hot(edge) {
            self.add_local_max_poly(edge, pair, top)?;
        }
        self.delete_from_ael(edge);
        self.delete_from_ael(pair);
        Ok(match prev {
            Some(prev) => self.edges[prev].next_in_ael,
            None => self.actives,
        })
    }

    /// `updateEdgeIntoAEL`: moves an edge on to its next segment.
    fn advance_edge(&mut self, edge: EdgeId) -> Result<(), Failure> {
        let vertex_top = self.next_vertex(edge);
        let top = self.vertices[vertex_top].pt;
        let active = &mut self.edges[edge];
        active.bot = active.top;
        active.vertex_top = vertex_top;
        active.top = top;
        active.cur_x = active.bot.x;
        active.update_dx();
        let bot = active.bot;
        if active.is_joined() {
            self.split(edge, bot)?;
        }
        if self.edges[edge].is_horizontal() {
            self.trim_horz(edge);
            return Ok(());
        }
        self.scanlines.insert(top.y);
        self.check_join_left(edge, bot, false)?;
        self.check_join_right(edge, bot, true)
    }

    /// Extends a horizontal over following ones that go the same way.
    fn trim_horz(&mut self, edge: EdgeId) {
        loop {
            let pt = self.next_pt(edge);
            let Active { bot, top, .. } = self.edges[edge];
            if pt.y != top.y || (pt.x < top.x) != (bot.x < top.x) {
                break;
            }
            self.edges[edge].vertex_top = self.next_vertex(edge);
            self.edges[edge].top = pt;
            self.edges[edge].update_dx();
            if self.is_maxima(edge) {
                break;
            }
        }
    }

    // Horizontals.

    fn push_horz(&mut self, edge: EdgeId) {
        self.edges[edge].next_in_sel = self.sel;
        self.sel = Some(edge);
    }

    fn do_horizontals(&mut self) -> Result<(), Failure> {
        while let Some(edge) = self.sel {
            self.sel = self.edges[edge].next_in_sel;
            self.do_horizontal(edge)?;
        }
        Ok(())
    }

    fn do_horizontal(&mut self, horz: EdgeId) -> Result<(), Failure> {
        let y = self.edges[horz].bot.y;
        let vertex_max = self.horizontal_maximum(horz);
        let mut direction = self.horizontal_direction(horz, vertex_max);
        let left_to_right = direction.left_to_right;
        let neighbor = |sweep: &Self| {
            if left_to_right {
                sweep.edges[horz].next_in_ael
            } else {
                sweep.edges[horz].prev_in_ael
            }
        };
        if self.is_hot(horz) {
            let x = self.edges[horz].cur_x;
            let op = self.add_out_pt(horz, Point { x, y })?;
            self.horz_segments.push(op);
        }
        loop {
            let mut current = neighbor(self);
            while let Some(edge) = current {
                if Some(self.edges[edge].vertex_top) == vertex_max {
                    return self.finish_horizontal(horz, edge, left_to_right);
                }
                if vertex_max != Some(self.edges[horz].vertex_top)
                    && self.is_past_horizontal(horz, edge, direction, left_to_right)
                {
                    break;
                }
                let x = self.edges[edge].cur_x;
                let pt = Point { x, y };
                if left_to_right {
                    self.intersect_edges(horz, edge, pt)?;
                    self.swap_in_ael(horz, edge);
                    self.check_join_left(edge, pt, false)?;
                } else {
                    self.intersect_edges(edge, horz, pt)?;
                    self.swap_in_ael(edge, horz);
                    self.check_join_right(edge, pt, false)?;
                }
                self.edges[horz].cur_x = self.edges[edge].cur_x;
                current = neighbor(self);
                if self.is_hot(horz) {
                    let op = self.last_op(horz)?;
                    self.horz_segments.push(op);
                }
            }
            if self.next_pt(horz).y != self.edges[horz].top.y {
                break;
            }
            // Another horizontal follows, heading back.
            if self.is_hot(horz) {
                self.add_out_pt(horz, self.edges[horz].top)?;
            }
            self.advance_edge(horz)?;
            // The original keeps its first direction and updates only the range.
            direction = self.horizontal_direction(horz, vertex_max);
        }
        if self.is_hot(horz) {
            let op = self.add_out_pt(horz, self.edges[horz].top)?;
            self.horz_segments.push(op);
        }
        self.advance_edge(horz)
    }

    fn finish_horizontal(
        &mut self,
        horz: EdgeId,
        pair: EdgeId,
        left_to_right: bool,
    ) -> Result<(), Failure> {
        if self.is_hot(horz) && self.edges[pair].is_joined() {
            self.split(pair, self.edges[pair].top)?;
        }
        if self.is_hot(horz) {
            while self.edges[horz].vertex_top != self.edges[pair].vertex_top {
                self.add_out_pt(horz, self.edges[horz].top)?;
                self.advance_edge(horz)?;
            }
            let top = self.edges[horz].top;
            if left_to_right {
                self.add_local_max_poly(horz, pair, top)?;
            } else {
                self.add_local_max_poly(pair, horz, top)?;
            }
        }
        self.delete_from_ael(pair);
        self.delete_from_ael(horz);
        Ok(())
    }

    fn is_past_horizontal(
        &self,
        horz: EdgeId,
        edge: EdgeId,
        range: HorzDirection,
        left_to_right: bool,
    ) -> bool {
        let active = &self.edges[edge];
        if (left_to_right && active.cur_x > range.right)
            || (!left_to_right && active.cur_x < range.left)
        {
            return true;
        }
        if active.cur_x != self.edges[horz].top.x || active.is_horizontal() {
            return false;
        }
        let next = self.next_pt(horz);
        let x = active.x_at(next.y);
        if left_to_right {
            x >= next.x
        } else {
            x <= next.x
        }
    }

    fn horizontal_maximum(&self, horz: EdgeId) -> Option<VertexId> {
        let edge = &self.edges[horz];
        let mut vertex = edge.vertex_top;
        loop {
            let next = if edge.wind_dx > 0 {
                self.vertices[vertex].next
            } else {
                self.vertices[vertex].prev
            };
            if self.vertices[next].pt.y != self.vertices[vertex].pt.y {
                break;
            }
            vertex = next;
        }
        self.vertices[vertex].local_max.then_some(vertex)
    }

    fn horizontal_direction(&self, horz: EdgeId, vertex_max: Option<VertexId>) -> HorzDirection {
        let edge = &self.edges[horz];
        if edge.bot.x == edge.top.x {
            let mut current = edge.next_in_ael;
            while let Some(id) = current
                && Some(self.edges[id].vertex_top) != vertex_max
            {
                current = self.edges[id].next_in_ael;
            }
            return HorzDirection {
                left_to_right: current.is_some(),
                left: edge.cur_x,
                right: edge.cur_x,
            };
        }
        HorzDirection {
            left_to_right: edge.cur_x < edge.top.x,
            left: edge.cur_x.min(edge.top.x),
            right: edge.cur_x.max(edge.top.x),
        }
    }

    fn last_op(&self, edge: EdgeId) -> Result<OutPtId, Failure> {
        let outrec = linked(self.edges[edge].outrec)?;
        let pts = linked(self.output.records[outrec].pts)?;
        Ok(if self.is_front(edge)? {
            pts
        } else {
            self.output.next(pts)
        })
    }

    // Rings that share part of a horizontal are joined at the end.

    fn convert_horz_segments_to_joins(&mut self) -> Result<(), Failure> {
        let mut segments = Vec::new();
        for op in std::mem::take(&mut self.horz_segments) {
            segments.extend(self.horz_segment(op)?);
        }
        segments.sort_by_key(|segment| self.output.pt(segment.left).x);
        for first in 0..segments.len() {
            for second in first + 1..segments.len() {
                let (mut one, mut two) = (segments[first], segments[second]);
                let output = &self.output;
                let x = |op: OutPtId| output.pt(op).x;
                if x(two.left) >= x(one.right)
                    || two.left_to_right == one.left_to_right
                    || x(two.right) <= x(one.left)
                {
                    continue;
                }
                let y = output.pt(one.left).y;
                // Moves a segment's start along while it is left of the other's.
                let advance = |op: OutPtId, forward: bool, limit: OutPtId| {
                    let mut op = op;
                    loop {
                        let step = if forward {
                            output.next(op)
                        } else {
                            output.prev(op)
                        };
                        if output.pt(step).y != y || x(step) > x(limit) {
                            return op;
                        }
                        op = step;
                    }
                };
                one.left = advance(one.left, one.left_to_right, two.left);
                two.left = advance(two.left, !one.left_to_right, one.left);
                segments[first] = one;
                segments[second] = two;
                let (from, to) = if one.left_to_right {
                    (one.left, two.left)
                } else {
                    (two.left, one.left)
                };
                let from = self.duplicate(from, true);
                let to = self.duplicate(to, false);
                self.horz_joins.push((from, to));
            }
        }
        Ok(())
    }

    /// The whole run of horizontal corners around a point, unless it has no
    /// length or was found already.
    fn horz_segment(&mut self, op: OutPtId) -> Result<Option<HorzSegment>, Failure> {
        let output = &self.output;
        let outrec = linked(output.real_record(output.points[op].outrec))?;
        let y = output.pt(op).y;
        let level = |op: OutPtId| output.pt(op).y == y;
        let (mut before, mut after) = (op, op);
        if output.records[outrec].front_edge.is_some() {
            let front = linked(output.records[outrec].pts)?;
            let back = output.next(front);
            while before != back && level(output.prev(before)) {
                before = output.prev(before);
            }
            while after != front && level(output.next(after)) {
                after = output.next(after);
            }
        } else {
            while output.prev(before) != after && level(output.prev(before)) {
                before = output.prev(before);
            }
            while output.next(after) != before && level(output.next(after)) {
                after = output.next(after);
            }
        }
        let (before_x, after_x) = (output.pt(before).x, output.pt(after).x);
        if before_x == after_x {
            return Ok(None);
        }
        let left_to_right = before_x < after_x;
        let (left, right) = if left_to_right {
            (before, after)
        } else {
            (after, before)
        };
        let already_found = std::mem::replace(&mut self.output.points[left].horz, true);
        Ok((!already_found).then_some(HorzSegment {
            left,
            right,
            left_to_right,
        }))
    }

    fn duplicate(&mut self, op: OutPtId, insert_after: bool) -> OutPtId {
        let point = self.output.points[op];
        let before = if insert_after { op } else { point.prev };
        self.output.insert_after(before, point.pt, point.outrec)
    }

    fn process_horz_joins(&mut self) -> Result<(), Failure> {
        for (from, to) in std::mem::take(&mut self.horz_joins) {
            let output = &mut self.output;
            let outrec1 = linked(output.real_record(output.points[from].outrec))?;
            let outrec2 = linked(output.real_record(output.points[to].outrec))?;
            let (after, before) = (output.next(from), output.prev(to));
            output.link(from, to);
            output.link(before, after);
            if outrec1 != outrec2 {
                output.records[outrec2].pts = None;
                output.records[outrec2].owner = Some(outrec1);
                continue;
            }
            let split = output.new_record();
            output.records[split].pts = Some(after);
            output.claim_points(split)?;
            let pts = linked(output.records[outrec1].pts)?;
            if output.points[pts].outrec == split {
                output.records[outrec1].pts = Some(from);
                output.points[from].outrec = outrec1;
            }
            output.records[split].owner = Some(outrec1);
        }
        Ok(())
    }
}
