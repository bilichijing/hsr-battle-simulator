use serde::{Deserialize, Serialize};

pub const AV_PER_ACTION: f64 = 10000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnitKind {
    Avatar,
    Memosprite,
    Summon,    // BattleEvent like 鲨牙布
    Countdown, // Fever countdown
    Enemy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionEntry {
    pub unit_id: String,
    pub name: String,
    pub kind: UnitKind,
    pub speed: f64,
    pub current_av: f64,
    pub paused: bool,
    /// Self-advance accumulated during the unit's own active turn (applied upon turn reset)
    pub pending_self_advance: f64,
}

impl ActionEntry {
    pub fn new(unit_id: String, name: String, kind: UnitKind, speed: f64) -> Self {
        let spd = speed.max(1.0);
        Self {
            unit_id,
            name,
            kind,
            speed: spd,
            current_av: AV_PER_ACTION / spd,
            paused: false,
            pending_self_advance: 0.0,
        }
    }

    pub fn base_av(&self) -> f64 {
        AV_PER_ACTION / self.speed.max(1.0)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActionQueue {
    pub entries: Vec<ActionEntry>,
}

impl ActionQueue {
    pub fn add(&mut self, entry: ActionEntry) {
        if let Some(e) = self.entries.iter_mut().find(|x| x.unit_id == entry.unit_id) {
            *e = entry;
        } else {
            self.entries.push(entry);
        }
    }

    pub fn remove(&mut self, unit_id: &str) {
        self.entries.retain(|e| e.unit_id != unit_id);
    }

    pub fn get(&self, unit_id: &str) -> Option<&ActionEntry> {
        self.entries.iter().find(|e| e.unit_id == unit_id)
    }

    pub fn get_mut(&mut self, unit_id: &str) -> Option<&mut ActionEntry> {
        self.entries.iter_mut().find(|e| e.unit_id == unit_id)
    }

    pub fn set_paused(&mut self, unit_id: &str, paused: bool) {
        if let Some(e) = self.get_mut(unit_id) {
            e.paused = paused;
        }
    }

    /// Official HSR speed change formula:
    /// new_av = old_av * (old_speed / new_speed)
    pub fn update_speed(&mut self, unit_id: &str, new_speed: f64) {
        if new_speed <= 0.0 {
            return;
        }
        if let Some(e) = self.get_mut(unit_id) {
            if (e.speed - new_speed).abs() < 1e-9 {
                return;
            }
            let old_speed = e.speed.max(1.0);
            if !e.paused {
                e.current_av = (e.current_av * (old_speed / new_speed)).max(0.0);
            }
            e.speed = new_speed;
        }
    }

    /// Official HSR Action Advance:
    /// Reduces AV by `rate * base_av` (= `rate * 10000 / speed`), clamped at 0.
    /// If `is_active_turn_owner` is true, buffers advance for when the unit's AV resets after its turn.
    pub fn apply_advance(&mut self, unit_id: &str, rate: f64, is_active_turn_owner: bool) {
        if rate <= 0.0 {
            return;
        }
        if let Some(e) = self.get_mut(unit_id) {
            if e.paused {
                return;
            }
            if is_active_turn_owner {
                e.pending_self_advance += rate;
            } else {
                let delta = e.base_av() * rate;
                e.current_av = (e.current_av - delta).max(0.0);
            }
        }
    }

    /// Official HSR Action Delay:
    /// Increases AV by `rate * base_av`.
    pub fn apply_delay(&mut self, unit_id: &str, rate: f64) {
        if rate <= 0.0 {
            return;
        }
        if let Some(e) = self.get_mut(unit_id) {
            if e.paused {
                return;
            }
            e.current_av += e.base_av() * rate;
        }
    }

    /// Peek next active unit (lowest current_av; stable tiebreak by insertion order).
    pub fn peek_next(&self) -> Option<&ActionEntry> {
        self.entries
            .iter()
            .filter(|e| !e.paused)
            .min_by(|a, b| {
                a.current_av
                    .partial_cmp(&b.current_av)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    }

    /// Advance time to the next active unit WITHOUT resetting that unit's AV yet.
    /// Returns `(unit_id, delta_av)`. Call `finish_turn(unit_id)` after the turn ends.
    pub fn advance_time_to_next(&mut self) -> Option<(String, UnitKind, f64)> {
        let next = self.peek_next()?;
        let uid = next.unit_id.clone();
        let kind = next.kind;
        let dt = next.current_av.max(0.0);
        for e in &mut self.entries {
            if !e.paused {
                e.current_av = (e.current_av - dt).max(0.0);
            }
        }
        Some((uid, kind, dt))
    }

    /// Reset the unit's AV at the end of its turn using its current speed,
    /// then immediately apply any self-advance accumulated during its turn.
    pub fn finish_turn(&mut self, unit_id: &str) {
        if let Some(e) = self.get_mut(unit_id) {
            if e.paused {
                e.pending_self_advance = 0.0;
                return;
            }
            let base = e.base_av();
            let adv = e.pending_self_advance;
            e.pending_self_advance = 0.0;
            e.current_av = (base * (1.0 - adv)).max(0.0);
        }
    }

    pub fn sorted_snapshot(&self) -> Vec<ActionEntry> {
        let mut v: Vec<ActionEntry> = self.entries.iter().filter(|e| !e.paused).cloned().collect();
        v.sort_by(|a, b| {
            a.current_av
                .partial_cmp(&b.current_av)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        v
    }
}
