// SPDX-License-Identifier: AGPL-3.0-only

use temperline_model::Rational;

use crate::manual::ManualAdjustment;
use crate::plan::ColourPlan;
use crate::table::ColourTable;
use crate::values::ColourValues;

pub struct ColourTableCache {
    plan: ColourPlan,
    manual: ManualAdjustment,
    cached: Option<CachedTable>,
}

struct CachedTable {
    values: ColourValues,
    table: ColourTable,
}

impl ColourTableCache {
    pub fn new(plan: ColourPlan, manual: ManualAdjustment) -> Self {
        Self {
            plan,
            manual,
            cached: None,
        }
    }

    pub fn set_plan(&mut self, plan: ColourPlan) {
        self.plan = plan;
        self.cached = None;
    }

    pub fn set_manual(&mut self, manual: ManualAdjustment) {
        self.manual = manual;
        self.cached = None;
    }

    pub fn table(&mut self, at: Rational) -> &ColourTable {
        let values = self.plan.values_at(at.seconds());
        let entry = match self.cached.take() {
            Some(cached) if cached.values.is_close_to(&values) => cached,
            _ => CachedTable {
                table: ColourTable::bake(values, &self.manual),
                values,
            },
        };
        &self.cached.insert(entry).table
    }
}
