//! Tab order is independent of dense shell slots. Commit a slot only after spawn.
pub const LIMIT: usize = 10;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Columns,
    Rows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tab {
    pub first: usize,
    pub second: Option<usize>,
    pub focus: usize,
    pub axis: Axis,
    pub maximized: bool,
    ratio: usize,
}

impl Tab {
    const fn single(slot: usize) -> Self {
        Self {
            first: slot,
            second: None,
            focus: slot,
            axis: Axis::Columns,
            maximized: false,
            ratio: 500,
        }
    }
    pub fn other(self) -> Option<usize> {
        self.second
            .map(|s| if self.focus == s { self.first } else { s })
    }
    pub fn span(self, (cols, rows): (usize, usize)) -> usize {
        match self.axis {
            Axis::Columns => cols,
            Axis::Rows => rows,
        }
    }
    pub fn divider(self, size: (usize, usize)) -> Option<usize> {
        let min = match self.axis {
            Axis::Columns => 16,
            Axis::Rows => 3,
        };
        let available = self.span(size).checked_sub(1)?;
        if size.0 < 16 || size.1 < 3 || available < min * 2 {
            return None;
        }
        Some(((available * self.ratio + 500) / 1000).clamp(min, available - min))
    }
    pub fn resize(&mut self, size: (usize, usize), pos: usize) {
        let span = self.span(size).saturating_sub(1);
        if span > 0 {
            self.ratio = (pos.min(span) * 1000 + span / 2) / span;
            if let Some(actual) = self.divider(size) {
                self.ratio = (actual * 1000 + span / 2) / span;
            }
        }
    }
    /// Slot, cell origin and dimensions. Hidden panels retain their last size.
    pub fn views(self, size: (usize, usize)) -> [Option<(usize, usize, usize, usize, usize)>; 2] {
        let (w, h) = size;
        if let (Some(s), Some(d), false) = (self.second, self.divider(size), self.maximized) {
            return match self.axis {
                Axis::Columns => [
                    Some((self.first, 0, 0, d, h)),
                    Some((s, d + 1, 0, w - d - 1, h)),
                ],
                Axis::Rows => [
                    Some((self.first, 0, 0, w, d)),
                    Some((s, 0, d + 1, w, h - d - 1)),
                ],
            };
        }
        [Some((self.focus, 0, 0, w, h)), None]
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Panels {
    tabs: [Tab; LIMIT],
    count: usize,
}
impl Default for Panels {
    fn default() -> Self {
        Self {
            tabs: [Tab::single(0); LIMIT],
            count: 0,
        }
    }
}
impl Panels {
    pub fn tabs(&self) -> &[Tab] {
        &self.tabs[..self.count]
    }
    pub fn index(&self, slot: usize) -> usize {
        self.tabs()
            .iter()
            .position(|t| t.first == slot || t.second == Some(slot))
            .expect("live shell slot")
    }
    pub fn tab(&self, slot: usize) -> Tab {
        self.tabs[self.index(slot)]
    }
    pub fn edit(&mut self, slot: usize) -> &mut Tab {
        let i = self.index(slot);
        &mut self.tabs[i]
    }
    pub fn add(&mut self, slot: usize) {
        self.tabs[self.count] = Tab::single(slot);
        self.count += 1;
    }
    /// Merge the just-created last tab into a previously single tab.
    pub fn join(&mut self, parent: usize, axis: Axis) {
        let slot = self.tabs[self.count - 1].first;
        self.count -= 1;
        let t = self.edit(parent);
        t.second = Some(slot);
        t.focus = slot;
        t.axis = axis;
    }
    pub fn remove(&mut self, slot: usize, active: usize) -> usize {
        let i = self.index(slot);
        let t = self.tabs[i];
        if let Some(second) = t.second {
            self.tabs[i] = Tab::single(if t.first == slot { second } else { t.first });
        } else {
            self.tabs.copy_within(i + 1..self.count, i);
            self.count -= 1;
        }
        if self.count == 0 {
            return 0;
        }
        let shift = |id: usize| id.saturating_sub(usize::from(id > slot));
        for t in &mut self.tabs[..self.count] {
            t.first = shift(t.first);
            t.second = t.second.map(shift);
            t.focus = shift(t.focus);
        }
        if active == slot {
            self.tabs[i.min(self.count - 1)].focus
        } else {
            shift(active)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_and_odd() {
        let mut t = Tab::single(0);
        t.second = Some(1);
        for axis in [Axis::Columns, Axis::Rows] {
            t.axis = axis;
            for size in [
                (0, 0),
                (32, 2),
                (15, 99),
                (16, 7),
                (33, 3),
                (101, 31),
                (100, 32),
            ] {
                for p in [0, 1, 50, usize::MAX] {
                    t.resize(size, p);
                    let views = t.views(size);
                    for (_, x, y, w, h) in views.into_iter().flatten() {
                        assert!(x + w <= size.0 && y + h <= size.1);
                    }
                    assert_eq!(
                        views[1].is_some(),
                        match axis {
                            Axis::Columns => size.0 >= 33 && size.1 >= 3,
                            Axis::Rows => size.1 >= 7 && size.0 >= 16,
                        }
                    );
                }
            }
        }
    }
    #[test]
    fn retain_peer_and_unrelated_tab() {
        let mut p = Panels::default();
        p.add(0);
        p.add(1);
        for _ in 0..200 {
            p.add(2);
            p.join(0, Axis::Columns);
            let t = p.edit(2);
            t.resize((121, 41), 41);
            let original = t.views((121, 41));
            t.maximized = true;
            assert_eq!(t.views((121, 41))[0], Some((2, 0, 0, 121, 41)));
            t.focus = t.other().unwrap();
            t.maximized = false;
            assert_eq!(original, t.views((121, 41)));
            assert_eq!(p.remove(2, 0), 0);
            assert_eq!(p.tabs(), &[Tab::single(0), Tab::single(1)]);
        }
        p.add(2);
        p.join(0, Axis::Rows);
        assert_eq!(p.remove(0, 0), 1);
        assert_eq!(p.tabs(), &[Tab::single(1), Tab::single(0)]);
        assert_eq!(p.remove(0, 1), 0);
        assert_eq!(p.remove(0, 0), 0);
        assert!(p.tabs().is_empty());
    }
}

/// Low IDs are dedicated to the framebuffer console. Never alias a PTY ring.
pub fn can_spawn(count: usize, next: u64) -> bool {
    count < LIMIT && next < u64::from(sunlight_ipc::PTY_TTY_TAB_BASE)
}

#[cfg(test)]
mod qualification {
    extern crate std;
    use super::*;
    use crate::TerminalGrid;

    #[test]
    fn admission_does_not_replace_existing_shells() {
        let mut p = Panels::default();
        for id in 0..LIMIT {
            assert!(can_spawn(id, id as u64));
            p.add(id);
        }
        let original = p.clone();
        for _ in 0..100 {
            assert!(!can_spawn(LIMIT, 11));
            assert!(!can_spawn(1, 128));
            assert_eq!(p, original);
        }
        let active = p.remove(4, 8);
        assert_eq!(active, 7);
        assert_eq!(p.index(active), 7);
    }

    #[test]
    fn terminal_storage_and_reflow() {
        let mut a = TerminalGrid::new(138, 37);
        let mut b = TerminalGrid::new(68, 37);
        let measure = |label: &str, grids: &[&TerminalGrid]| {
            let mut bytes = 0;
            let mut history = 0;
            for g in grids {
                bytes += g.allocated_bytes();
                history += g.scrollback_bytes();
                assert_eq!(
                    g.allocated_bytes(),
                    TerminalGrid::storage_required(g.cols as u16, g.rows as u16)
                );
            }
            std::println!("{label}: buffers={bytes} history={history}");
        };
        measure("single", &[&a]);
        a.feed(&[b'a'; 120]);
        b.feed("سلام".as_bytes());
        assert!(a.resize_console(69, 37));
        assert_eq!(a.cell(1, 50).ch, 'a');
        assert_eq!(b.cell(0, 0).ch, 'س');
        measure("columns", &[&a, &b]);
        for _ in 0..100 {
            assert!(a.resize_console(138, 18));
            assert!(b.resize_console(138, 18));
            assert!(a.resize_console(69, 37));
            assert!(b.resize_console(68, 37));
        }
        measure("columns after cycles", &[&a, &b]);
        assert!(a.resize_console(138, 18));
        assert!(b.resize_console(138, 18));
        measure("rows", &[&a, &b]);
    }
}
