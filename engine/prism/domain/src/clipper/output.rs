//! Result rings while they are built, and the cleanup that turns them into
//! paths. From the output half of `Engine.ts`.

use super::math::{
    Point, area_step, boxes_overlap, dot, is_collinear, line_intersection, segments_cross,
};
use super::{Failure, Path, linked};

pub type EdgeId = usize;
pub type OutPtId = usize;
pub type OutRecId = usize;

/// A corner of a result ring, linked both ways.
#[derive(Clone, Copy, Debug)]
pub struct OutPt {
    pub pt: Point,
    pub next: OutPtId,
    pub prev: OutPtId,
    pub outrec: OutRecId,
    /// Already the start of a horizontal segment.
    pub horz: bool,
}

/// A result ring. It has no points once it is joined into another.
#[derive(Clone, Copy, Debug, Default)]
pub struct OutRec {
    pub owner: Option<OutRecId>,
    pub front_edge: Option<EdgeId>,
    pub back_edge: Option<EdgeId>,
    pub pts: Option<OutPtId>,
}

#[derive(Debug, Default)]
pub struct Output {
    pub points: Vec<OutPt>,
    pub records: Vec<OutRec>,
}

impl Output {
    pub fn new_record(&mut self) -> OutRecId {
        self.records.push(OutRec::default());
        self.records.len() - 1
    }

    /// A ring of one point.
    pub fn new_point(&mut self, pt: Point, outrec: OutRecId) -> OutPtId {
        let id = self.points.len();
        self.points.push(OutPt {
            pt,
            next: id,
            prev: id,
            outrec,
            horz: false,
        });
        id
    }

    pub fn insert_after(&mut self, op: OutPtId, pt: Point, outrec: OutRecId) -> OutPtId {
        let id = self.new_point(pt, outrec);
        let next = self.points[op].next;
        self.link(id, next);
        self.link(op, id);
        id
    }

    pub fn link(&mut self, first: OutPtId, second: OutPtId) {
        self.points[first].next = second;
        self.points[second].prev = first;
    }

    pub fn next(&self, op: OutPtId) -> OutPtId {
        self.points[op].next
    }

    pub fn prev(&self, op: OutPtId) -> OutPtId {
        self.points[op].prev
    }

    pub fn pt(&self, op: OutPtId) -> Point {
        self.points[op].pt
    }

    /// Follows joins to the record that holds the points now.
    pub fn real_record(&self, outrec: OutRecId) -> Option<OutRecId> {
        let mut current = Some(outrec);
        while let Some(id) = current
            && self.records[id].pts.is_none()
        {
            current = self.records[id].owner;
        }
        current
    }

    pub fn set_owner(&mut self, outrec: OutRecId, new_owner: OutRecId) {
        while let Some(owner) = self.records[new_owner].owner
            && self.records[owner].pts.is_none()
        {
            self.records[new_owner].owner = self.records[owner].owner;
        }
        let mut current = Some(new_owner);
        while let Some(id) = current
            && id != outrec
        {
            current = self.records[id].owner;
        }
        if current.is_some() {
            self.records[new_owner].owner = self.records[outrec].owner;
        }
        self.records[outrec].owner = Some(new_owner);
    }

    /// Points every corner at the record that now holds it.
    pub fn claim_points(&mut self, outrec: OutRecId) -> Result<(), Failure> {
        let start = linked(self.records[outrec].pts)?;
        let mut op = start;
        loop {
            self.points[op].outrec = outrec;
            op = self.next(op);
            if op == start {
                return Ok(());
            }
        }
    }

    pub fn into_paths(mut self) -> Vec<Path> {
        let mut paths = Vec::new();
        let mut index = 0;
        // Cleaning a ring can split it, which adds records to visit.
        while index < self.records.len() {
            if self.records[index].pts.is_some() {
                if self.clean_collinear(index).is_err() {
                    return paths;
                }
                paths.extend(self.records[index].pts.and_then(|op| self.build_path(op)));
            }
            index += 1;
        }
        paths
    }

    fn build_path(&self, op: OutPtId) -> Option<Path> {
        let start = self.next(op);
        if start == op || start == self.prev(op) {
            return None;
        }
        let mut path = vec![self.pt(start)];
        let mut op = self.next(start);
        while op != start {
            if path.last() != Some(&self.pt(op)) {
                path.push(self.pt(op));
            }
            op = self.next(op);
        }
        (path.len() != 3 || !self.is_very_small_triangle(start)).then_some(path)
    }

    /// Drops repeated corners and spikes, then untangles the ring.
    fn clean_collinear(&mut self, outrec: OutRecId) -> Result<(), Failure> {
        let Some(outrec) = self.real_record(outrec) else {
            return Ok(());
        };
        let mut start = linked(self.records[outrec].pts)?;
        if !self.is_valid_ring(start) {
            self.records[outrec].pts = None;
            return Ok(());
        }
        let mut op = start;
        loop {
            let (before, here, after) = self.corner(op);
            if is_collinear(before, here, after)
                && (here == before || here == after || dot(before, here, after) < 0)
            {
                if self.records[outrec].pts == Some(op) {
                    self.records[outrec].pts = Some(self.prev(op));
                }
                let next = self.next(op);
                self.link(self.prev(op), next);
                if next == op || !self.is_valid_ring(next) {
                    self.records[outrec].pts = None;
                    return Ok(());
                }
                op = next;
                start = next;
                continue;
            }
            op = self.next(op);
            if op == start {
                break;
            }
        }
        self.fix_self_intersects(outrec)
    }

    fn corner(&self, op: OutPtId) -> (Point, Point, Point) {
        (self.pt(self.prev(op)), self.pt(op), self.pt(self.next(op)))
    }

    fn is_valid_ring(&self, op: OutPtId) -> bool {
        self.next(op) != op && (self.next(op) != self.prev(op) || !self.is_very_small_triangle(op))
    }

    fn is_triangle(&self, op: OutPtId) -> bool {
        self.next(self.next(op)) == self.prev(op)
    }

    fn is_very_small_triangle(&self, op: OutPtId) -> bool {
        let close = |a: Point, b: Point| (a.x - b.x).abs() < 2 && (a.y - b.y).abs() < 2;
        let (before, here, after) = self.corner(op);
        self.is_triangle(op) && (close(before, after) || close(here, after) || close(here, before))
    }

    fn fix_self_intersects(&mut self, outrec: OutRecId) -> Result<(), Failure> {
        let mut op = linked(self.records[outrec].pts)?;
        if self.is_triangle(op) {
            return Ok(());
        }
        loop {
            let next = self.next(op);
            let (a1, b1) = (self.pt(self.prev(op)), self.pt(op));
            let (a2, b2) = (self.pt(next), self.pt(self.next(next)));
            if boxes_overlap(a1, b1, a2, b2) && segments_cross(a1, b1, a2, b2) {
                let pts = linked(self.records[outrec].pts)?;
                if op == pts || next == pts {
                    self.records[outrec].pts = Some(self.prev(pts));
                }
                self.split_at_crossing(outrec, op)?;
                let Some(pts) = self.records[outrec].pts else {
                    return Ok(());
                };
                op = pts;
                if self.is_triangle(op) {
                    return Ok(());
                }
                continue;
            }
            op = next;
            if Some(op) == self.records[outrec].pts {
                return Ok(());
            }
        }
    }

    /// `doSplitOp`: cuts off the loop between two crossing edges. The loop
    /// becomes a ring of its own if it is large enough.
    fn split_at_crossing(&mut self, outrec: OutRecId, split: OutPtId) -> Result<(), Failure> {
        let before = self.prev(split);
        let split_next = self.next(split);
        let after = self.next(split_next);
        self.records[outrec].pts = Some(before);
        let crossing = line_intersection(
            self.pt(before),
            self.pt(split),
            self.pt(split_next),
            self.pt(after),
        );
        let ring_area = self.double_area(before);
        if ring_area.abs() < 4 {
            self.records[outrec].pts = None;
            return Ok(());
        }
        let crossing = linked(crossing)?;
        let loop_area = area_step(self.pt(split_next), crossing)
            + area_step(crossing, self.pt(split))
            + area_step(self.pt(split), self.pt(split_next));

        self.link(before, after);
        if crossing != self.pt(before) && crossing != self.pt(after) {
            self.insert_after(before, crossing, outrec);
        }
        if loop_area.abs() <= 2
            || (loop_area.abs() <= ring_area.abs() && (loop_area > 0) != (ring_area > 0))
        {
            return Ok(());
        }
        let new_record = self.new_record();
        self.records[new_record].owner = self.records[outrec].owner;
        self.points[split].outrec = new_record;
        self.points[split_next].outrec = new_record;
        let corner = self.new_point(crossing, new_record);
        self.link(split_next, corner);
        self.link(corner, split);
        self.records[new_record].pts = Some(corner);
        Ok(())
    }

    fn double_area(&self, start: OutPtId) -> i128 {
        let mut area = 0;
        let mut op = start;
        loop {
            area += area_step(self.pt(self.prev(op)), self.pt(op));
            op = self.next(op);
            if op == start {
                return area;
            }
        }
    }
}
