//! The Slint model of the table: a thin wrapper over `TableData` that builds a row only when the
//! list view asks for it, so a table of 50 000 rows keeps no second copy (RTM-D28).

use crate::table::{RowText, TableData};
use crate::ui::RowItem;
use slint::{Model, ModelNotify, ModelTracker, SharedString};
use std::cell::RefCell;
use std::rc::Rc;

pub struct TableModel {
    pub data: Rc<RefCell<TableData>>,
    pub notify: ModelNotify,
}

impl TableModel {
    pub fn new(data: Rc<RefCell<TableData>>) -> TableModel {
        TableModel {
            data,
            notify: ModelNotify::default(),
        }
    }
}

fn item(t: RowText) -> RowItem {
    RowItem {
        name: SharedString::from(t.name),
        pattern: SharedString::from(t.pattern),
        name_date: SharedString::from(t.name_date),
        meta_date: SharedString::from(t.meta_date),
        delta: SharedString::from(t.delta),
        precision: SharedString::from(t.precision),
        status: SharedString::from(t.status),
        status_kind: t.status_kind,
        selected: t.selected,
        selectable: t.selectable,
        warn: t.warn,
        hidden: t.hidden,
    }
}

impl Model for TableModel {
    type Data = RowItem;

    fn row_count(&self) -> usize {
        self.data.borrow().view_len()
    }

    fn row_data(&self, row: usize) -> Option<RowItem> {
        self.data.borrow().row_text(row).map(item)
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.notify
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
