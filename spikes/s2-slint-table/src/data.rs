//! Synthetic rows and the two view models (custom index model, builtin Filter/Sort models for comparison).
use slint::{Model, ModelNotify, ModelRc, ModelTracker, SharedString, StandardListViewItem, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

use crate::Row;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Mismatch,
    Unchanged,
    NoMatch,
    Done,
}

impl Status {
    pub fn text(self) -> &'static str {
        match self {
            Status::Mismatch => "Mismatch",
            Status::Unchanged => "Unchanged",
            Status::NoMatch => "NoMatch",
            Status::Done => "Done",
        }
    }
}

pub struct RowData {
    pub name: SharedString,
    pub name_lc: Box<str>,
    pub pattern: SharedString,
    pub name_date: SharedString,
    pub meta_date: SharedString,
    pub name_ts: i64,
    pub meta_ts: i64,
    pub delta: SharedString,
    pub delta_secs: i64,
    pub status: Status,
    pub selected: bool,
}

pub struct Core {
    pub data: Vec<RowData>,
    /// Data indices in display order (after filter and sort).
    pub view: Vec<u32>,
    /// Data index -> position in `view`, or u32::MAX when filtered out.
    pub pos: Vec<u32>,
}

impl Core {
    pub fn new() -> Self {
        Core { data: Vec::new(), view: Vec::new(), pos: Vec::new() }
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn civil(ts: i64) -> (i64, u32, u32, u32, u32, u32) {
    // days since 1970-01-01 to civil date (Howard Hinnant)
    let days = ts.div_euclid(86400);
    let secs = ts.rem_euclid(86400);
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d, (secs / 3600) as u32, ((secs / 60) % 60) as u32, (secs % 60) as u32)
}

pub fn generate(n: usize) -> Vec<RowData> {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let base = 1_420_070_400i64; // 2015-01-01
    let prefixes = [
        ("prefixed-underscore", "IMG_", "%Y%m%d_%H%M%S", ".jpg"),
        ("prefixed-underscore", "VID_", "%Y%m%d_%H%M%S", ".mp4"),
        ("screenshot", "Screenshot_", "%Y-%m-%d-%H-%M-%S", ".png"),
        ("whatsapp-image", "IMG-", "%Y%m%d-WA", ".jpg"),
        ("pixel", "PXL_", "%Y%m%d_%H%M%S000", ".mp4"),
        ("epoch-ms", "", "%ms", ".jpg"),
    ];
    let mut v = Vec::with_capacity(n);
    for i in 0..n {
        let name_ts = base + rng.below(11 * 365 * 86400) as i64;
        let (y, mo, d, h, mi, s) = civil(name_ts);
        let (pid, pre, shape, ext) = prefixes[rng.below(prefixes.len() as u64) as usize];
        let stamp = match shape {
            "%Y%m%d_%H%M%S" => format!("{y:04}{mo:02}{d:02}_{h:02}{mi:02}{s:02}"),
            "%Y-%m-%d-%H-%M-%S" => format!("{y:04}-{mo:02}-{d:02}-{h:02}-{mi:02}-{s:02}"),
            "%Y%m%d-WA" => format!("{y:04}{mo:02}{d:02}-WA{:04}", rng.below(10000)),
            "%Y%m%d_%H%M%S000" => format!("{y:04}{mo:02}{d:02}_{h:02}{mi:02}{s:02}{:03}", rng.below(1000)),
            _ => format!("{}", name_ts * 1000 + rng.below(1000) as i64),
        };
        let name = format!("{pre}{stamp}_{i:05}{ext}");
        let roll = rng.below(100);
        let (meta_ts, status) = if roll < 45 {
            (name_ts, Status::Unchanged)
        } else if roll < 95 {
            (name_ts + (rng.below(400 * 86400) as i64 - 200 * 86400), Status::Mismatch)
        } else {
            (name_ts + 5, Status::NoMatch)
        };
        let delta_secs = meta_ts - name_ts;
        let fmt = |ts: i64| {
            let (y, mo, d, h, mi, s) = civil(ts);
            format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}")
        };
        let ad = delta_secs.abs();
        let delta = if delta_secs == 0 {
            "0".to_string()
        } else {
            format!("{}{}d {:02}:{:02}:{:02}", if delta_secs < 0 { "-" } else { "+" }, ad / 86400, (ad / 3600) % 24, (ad / 60) % 60, ad % 60)
        };
        v.push(RowData {
            name_lc: name.to_ascii_lowercase().into_boxed_str(),
            name: name.into(),
            pattern: pid.into(),
            name_date: fmt(name_ts).into(),
            meta_date: fmt(meta_ts).into(),
            name_ts,
            meta_ts,
            delta: delta.into(),
            delta_secs,
            status,
            selected: false,
        });
    }
    v
}

pub fn to_row(r: &RowData) -> Row {
    Row {
        name: r.name.clone(),
        pattern: r.pattern.clone(),
        name_date: r.name_date.clone(),
        meta_date: r.meta_date.clone(),
        delta: r.delta.clone(),
        status: r.status.text().into(),
        selected: r.selected,
    }
}

/// Recompute `view` and `pos` from the filter and sort state.
pub fn rebuild_view(core: &mut Core, needle_lc: &str, mismatched_only: bool, sort_col: i32, asc: bool) {
    let Core { data, view, pos } = core;
    view.clear();
    for (i, r) in data.iter().enumerate() {
        if mismatched_only && r.status != Status::Mismatch {
            continue;
        }
        if !needle_lc.is_empty() && !r.name_lc.contains(needle_lc) {
            continue;
        }
        view.push(i as u32);
    }
    if sort_col >= 0 {
        let cmp = |a: &u32, b: &u32| {
            let (x, y) = (&data[*a as usize], &data[*b as usize]);
            let o = match sort_col {
                0 => x.selected.cmp(&y.selected),
                1 => x.name.as_str().cmp(y.name.as_str()),
                2 => x.pattern.as_str().cmp(y.pattern.as_str()),
                3 => x.name_ts.cmp(&y.name_ts),
                4 => x.meta_ts.cmp(&y.meta_ts),
                5 => x.delta_secs.cmp(&y.delta_secs),
                _ => x.status.text().cmp(y.status.text()),
            };
            let o = if asc { o } else { o.reverse() };
            o.then(a.cmp(b))
        };
        view.sort_by(cmp);
    }
    pos.clear();
    pos.resize(data.len(), u32::MAX);
    for (p, &i) in view.iter().enumerate() {
        pos[i as usize] = p as u32;
    }
}

/// Custom model for the `ListView` row component: builds a `Row` on demand from the shared core.
pub struct TableModel {
    pub core: Rc<RefCell<Core>>,
    pub notify: ModelNotify,
}

impl Model for TableModel {
    type Data = Row;
    fn row_count(&self) -> usize {
        self.core.borrow().view.len()
    }
    fn row_data(&self, row: usize) -> Option<Row> {
        let c = self.core.borrow();
        c.view.get(row).map(|&i| to_row(&c.data[i as usize]))
    }
    fn set_row_data(&self, row: usize, data: Row) {
        {
            let mut c = self.core.borrow_mut();
            if let Some(&i) = c.view.get(row) {
                c.data[i as usize].selected = data.selected;
            }
        }
        self.notify.row_changed(row);
    }
    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.notify
    }
}

/// Custom model for `StandardTableView`: a row is a nested model of cells, built on demand.
pub struct StdModel {
    pub core: Rc<RefCell<Core>>,
    pub notify: ModelNotify,
}

fn item(s: SharedString) -> StandardListViewItem {
    let mut it = StandardListViewItem::default();
    it.text = s;
    it
}

impl Model for StdModel {
    type Data = ModelRc<StandardListViewItem>;
    fn row_count(&self) -> usize {
        self.core.borrow().view.len()
    }
    fn row_data(&self, row: usize) -> Option<Self::Data> {
        let c = self.core.borrow();
        c.view.get(row).map(|&i| {
            let r = &c.data[i as usize];
            let cells = vec![
                item(if r.selected { "\u{2611}" } else { "\u{2610}" }.into()),
                item(r.name.clone()),
                item(r.pattern.clone()),
                item(r.name_date.clone()),
                item(r.meta_date.clone()),
                item(r.delta.clone()),
                item(r.status.text().into()),
            ];
            ModelRc::new(VecModel::from(cells))
        })
    }
    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.notify
    }
}

pub fn make_vec_rows(data: &[RowData]) -> Rc<VecModel<Row>> {
    Rc::new(VecModel::from(data.iter().map(to_row).collect::<Vec<_>>()))
}
